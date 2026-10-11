import { chromium, expect } from '@playwright/test';
import { writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import os from 'node:os';
const repetitions = Number(process.env.CLIPCRAFT_TIMING_REPEATS ?? 6);
const browser = await chromium.launch({
  channel: 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
});
const concurrency = Number(process.env.CLIPCRAFT_TIMING_WORKERS ?? 1);
const report = {
  date: new Date().toISOString(),
  build: process.env.CLIPCRAFT_TIMING_BUILD ?? 'development',
  workers: concurrency,
  browser: browser.version(),
  headed: process.env.CLIPCRAFT_HEADED === '1',
  cpu: os.cpus()[0]?.model,
  memoryGiB: os.totalmem() / 1024 ** 3,
  loadBefore: os.loadavg(),
  runs: [],
};
try {
  async function measure(run) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.addInitScript(() => {
      const audit = {
        frames: [],
        stalls: [],
        ticks: [],
        contexts: [],
        activeTick: null,
        origin: null,
        liveWorkers: 0,
      };
      globalThis.timingAudit = audit;
      const NativeAudio = globalThis.AudioContext;
      globalThis.AudioContext = class extends NativeAudio {
        constructor(...args) {
          super(...args);
          audit.contexts.push(this);
        }
        createBufferSource() {
          const source = super.createBufferSource(),
            start = source.start.bind(source);
          source.start = (when, ...args) => {
            audit.origin ??= when;
            start(when, ...args);
          };
          return source;
        }
      };
      const raf = globalThis.requestAnimationFrame;
      globalThis.requestAnimationFrame = (callback) =>
        raf((timestamp) => {
          const context = audit.contexts[0];
          const tick = {
            at: globalThis.performance.now(),
            rafTimestamp: timestamp,
            audioClock: context?.currentTime,
            end: null,
          };
          audit.activeTick = tick;
          audit.ticks.push(tick);
          callback(timestamp);
          tick.end = globalThis.performance.now();
          audit.activeTick = null;
        });
      const draw = globalThis.CanvasRenderingContext2D.prototype.drawImage;
      globalThis.CanvasRenderingContext2D.prototype.drawImage = function (...args) {
        if (!this.canvas.matches('.preview-frame canvas')) return draw.apply(this, args);
        const context = audit.contexts[0],
          at = globalThis.performance.now(),
          before = context?.currentTime;
        const value = draw.apply(this, args),
          after = context?.currentTime,
          done = globalThis.performance.now();
        const tick = audit.activeTick;
        globalThis.queueMicrotask(() => {
          if (this.canvas.dataset.playing !== 'true') return;
          audit.frames.push({
            frame: Number(this.canvas.dataset.frame),
            timelineSeconds: Number(this.canvas.dataset.timelineSeconds),
            audioClockBefore: before,
            audioClockAfter: after,
            origin: audit.origin,
            at,
            done,
            tick,
          });
        });
        return value;
      };
      const NativeWorker = globalThis.Worker;
      globalThis.Worker = class extends NativeWorker {
        constructor(...args) {
          super(...args);
          audit.liveWorkers++;
          this.closed = false;
        }
        queue = Promise.resolve();
        videoRequests = 0;
        postMessage(message, options) {
          const video = message?.kind === 'video',
            stall = video && ++this.videoRequests === 12;
          this.queue = this.queue.then(async () => {
            const at = globalThis.performance.now();
            if (video)
              await new Promise((resolve) => globalThis.setTimeout(resolve, stall ? 1200 : 80));
            if (stall) audit.stalls.push({ at, done: globalThis.performance.now() });
            super.postMessage(message, options);
          });
        }
        terminate() {
          if (!this.closed) {
            audit.liveWorkers--;
            this.closed = true;
          }
          super.terminate();
        }
      };
    });
    await page.goto(process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4473');
    const name = 'av-h264-aac.mp4';
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    async function seek(frame) {
      await page.getByLabel('Seek frame').fill(String(frame));
      await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
        'data-frame',
        String(frame),
      );
    }
    await seek(90);
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await seek(0);
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
      timeout: 10000,
    });
    const result = await page.evaluate(() => {
      const { frames, stalls, ticks, liveWorkers } = globalThis.timingAudit;
      const offsets = frames
        .map((f) => Math.abs(f.timelineSeconds - f.frame / 30) * 1000)
        .sort((a, b) => a - b);
      return {
        frames,
        stalls,
        ticks,
        liveWorkers,
        maxOffsetMs: offsets.at(-1),
        p95OffsetMs: offsets[Math.ceil(offsets.length * 0.95) - 1],
        diagnostics: JSON.parse(
          globalThis.document.querySelector('[data-testid="preview-diagnostics"]').textContent,
        ),
      };
    });
    report.runs.push({ run, load: os.loadavg(), ...result });
    await page.close();
  }
  for (let start = 0; start < repetitions; start += concurrency)
    await Promise.all(
      Array.from({ length: Math.min(concurrency, repetitions - start) }, (_, i) =>
        measure(start + i),
      ),
    );
} finally {
  await browser.close();
}
await writeFile(
  process.env.CLIPCRAFT_TIMING_REPORT ?? '/tmp/clipcraft-m32-timing.json',
  JSON.stringify(report, null, 2) + '\n',
);
console.log(
  JSON.stringify(
    report.runs.map(({ run, maxOffsetMs, p95OffsetMs, diagnostics, stalls, liveWorkers }) => ({
      run,
      maxOffsetMs,
      p95OffsetMs,
      drops: diagnostics.droppedFrames,
      underruns: diagnostics.underruns,
      heldMs: diagnostics.maxFrameHoldPastIntervalMs,
      stalls,
      liveWorkers,
    })),
    null,
    2,
  ),
);

if (
  report.runs.some(
    ({ diagnostics, liveWorkers, stalls, frames }) =>
      diagnostics.status !== 'ended' ||
      diagnostics.maxAvOffsetMs >= 40 ||
      diagnostics.underruns !== 0 ||
      liveWorkers !== 0 ||
      stalls.length !== 1 ||
      frames.length <= 15,
  )
)
  process.exitCode = 1;
