import { chromium, expect } from '@playwright/test';
import { writeFile, readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
const browser = await chromium.launch({
  channel: process.env.PLAYWRIGHT_CHANNEL ?? 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
});
const baseURL = process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4173';
const compatibility = process.env.CLIPCRAFT_BENCHMARK_COMPATIBILITY === '1';
const report = {
  browser: browser.version(),
  platform: os.platform(),
  cpu: os.cpus()[0]?.model,
  logicalCpus: os.cpus().length,
  memoryGiB: os.totalmem() / 1024 ** 3,
  baseURL,
  viewport: { width: 1440, height: 900 },
  inputs: [],
  initialPreviewMs: null,
  seeksMs: [],
  playback: [],
  audio: [],
  resources: null,
};
try {
  const page = await browser.newPage({ viewport: report.viewport });
  await page.addInitScript(() => {
    const audit = { workersCreated: 0, workersTerminated: 0, workersLive: 0, audioContexts: [] };
    globalThis.clipcraftBenchmarkAudit = audit;
    const NativeWorker = globalThis.Worker;
    globalThis.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        audit.workersCreated++;
        audit.workersLive++;
        this.benchmarkTerminated = false;
      }
      terminate() {
        if (!this.benchmarkTerminated) {
          audit.workersTerminated++;
          audit.workersLive--;
          this.benchmarkTerminated = true;
        }
        super.terminate();
      }
    };
    const NativeAudio = globalThis.AudioContext;
    globalThis.AudioContext = class extends NativeAudio {
      constructor(...args) {
        super(...args);
        audit.audioContexts.push(this);
      }
    };
  });
  const cdp = await page.context().newCDPSession(page);
  const heap = async () => {
    await cdp.send('HeapProfiler.collectGarbage');
    const usage = await cdp.send('Runtime.getHeapUsage');
    return usage.usedSize;
  };
  const diag = async () => JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
  await page.goto(baseURL);
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  for (const name of compatibility
    ? ['colors-avc.mp4', 'av-h264-aac.mp4', 'tone.mp3', 'mono-44100.wav']
    : ['colors-avc.mp4', 'av-vp8-opus.webm', 'mono-44100.wav', 'stereo-48000.wav']) {
    const start = performance.now();
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    const add = page.getByRole('button', { name: `Add ${name} at playhead` });
    await expect(add).toBeVisible();
    const addStart = performance.now();
    await add.click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    if (report.initialPreviewMs === null) report.initialPreviewMs = performance.now() - addStart;
    report.inputs.push({ name, importAndPlacementMs: performance.now() - start });
  }
  await page.getByRole('button', { name: 'Add mono-44100.wav at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  for (const frame of [15, 30, 60, 29, 59, 89, 0, 45, 1, 75, 20, 0]) {
    await page.getByLabel('Seek frame').fill(String(frame));
    await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
      'data-frame',
      String(frame),
    );
    report.seeksMs.push((await diag()).lastSeekMs);
  }
  for (let run = 0; run < 3; run++) {
    await page.evaluate(() => {
      globalThis.clipcraftBenchmarkCuts = [];
      globalThis.clipcraftBenchmarkCutObserver?.disconnect();
      let previousFrame = 0;
      const canvas = globalThis.document.querySelector('.preview-frame canvas');
      globalThis.clipcraftBenchmarkCutObserver = new globalThis.MutationObserver(() => {
        if (canvas.dataset.playing !== 'true') return;
        const frame = Number(canvas.dataset.frame);
        if (frame >= 30 && previousFrame < 30)
          globalThis.clipcraftBenchmarkCuts.push(
            (Number(canvas.dataset.timelineSeconds) - 1) * 1000,
          );
        previousFrame = frame;
      });
      globalThis.clipcraftBenchmarkCutObserver.observe(canvas, {
        attributes: true,
        attributeFilter: ['data-frame'],
      });
    });
    const before = await diag(),
      heapBefore = await heap();
    const start = performance.now();
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    await expect
      .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
      .toBeGreaterThan(55);
    const active = await diag();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended');
    await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '90');
    const ended = await diag();
    report.playback.push({
      run: run + 1,
      wallMs: performance.now() - start,
      renderedFrames: ended.renderedFrames - before.renderedFrames - 1,
      sampledFps: (ended.renderedFrames - before.renderedFrames - 1) / 3,
      droppedFrames: ended.droppedFrames - before.droppedFrames,
      maxPresentationAvOffsetMs: ended.maxAvOffsetMs,
      underruns: ended.underruns - before.underruns,
      actualColorCutLagMs: await page.evaluate(() => globalThis.clipcraftBenchmarkCuts),
      active,
      ended,
      mainRendererHeapBefore: heapBefore,
      mainRendererHeapAfterGc: await heap(),
    });
    await page.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  }
  await page.screenshot({
    path: `docs/implementation/screenshots/${compatibility ? 'm3-1' : 'm3'}-workspace-desktop.png`,
  });
  await page.setViewportSize({ width: 390, height: 844 });
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await page.screenshot({
    path: `docs/implementation/screenshots/${compatibility ? 'm3-1' : 'm3'}-workspace-narrow.png`,
    fullPage: true,
  });
  await page.locator('.project-menu summary').click();
  await page.getByRole('button', { name: 'New project', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('Empty timeline');
  report.resources = await page.evaluate(() => ({
    workersCreated: globalThis.clipcraftBenchmarkAudit.workersCreated,
    workersTerminated: globalThis.clipcraftBenchmarkAudit.workersTerminated,
    workersLive: globalThis.clipcraftBenchmarkAudit.workersLive,
    audioContexts: globalThis.clipcraftBenchmarkAudit.audioContexts.map((c) => c.state),
  }));
  await page.goto(new URL('/qualification.html', baseURL).href);
  for (const name of [
    'mono-44100.wav',
    'stereo-48000.wav',
    'av-vp8-opus.webm',
    ...(compatibility ? ['av-h264-aac.mp4', 'tone.mp3'] : []),
  ]) {
    const bytes = Array.from(await readFile(resolve('tests/fixtures', name)));
    report.audio.push({
      name,
      ...(await page.evaluate(
        ({ bytes, name }) => globalThis.clipcraftMediaLab.verifyPcm(bytes, name),
        { bytes, name },
      )),
    });
  }
  const cleanupName = compatibility ? 'av-h264-aac.mp4' : 'av-vp8-opus.webm';
  const bytes = Array.from(await readFile(resolve('tests/fixtures', cleanupName)));
  report.nativeCleanup = await page.evaluate(
    ({ bytes, name }) => globalThis.clipcraftMediaLab.verifyResources(bytes, name),
    { bytes, name: cleanupName },
  );
  const sorted = report.seeksMs.slice().sort((a, b) => a - b);
  report.seekMedianMs = sorted[Math.floor(sorted.length / 2)];
  report.seekP95Ms = sorted[Math.ceil(sorted.length * 0.95) - 1];
  report.measurementLimits =
    'Three-second 320×180 fixtures, two video layers/four audio sources. Seek resets the worker, so latencies are cold decoder generations. A/V offset compares presented frame identity with AudioContext time; frame-hold excess and actual one-second color-cut lag are separately recorded. No physical speaker/display latency calibration. Heap samples cover the main renderer after GC, excluding worker/native/GPU memory. No universal 1080p/long-project/browser claim.';
  await writeFile(
    process.env.CLIPCRAFT_BENCHMARK_REPORT ??
      `docs/implementation/${compatibility ? 'MILESTONE_3_1' : 'MILESTONE_3'}_PERFORMANCE.json`,
    JSON.stringify(report, null, 2) + '\n',
  );
  console.log(
    JSON.stringify(
      {
        initialPreviewMs: report.initialPreviewMs,
        seekMedianMs: report.seekMedianMs,
        seekP95Ms: report.seekP95Ms,
        playback: report.playback.map((p) => ({
          fps: p.sampledFps,
          drops: p.droppedFrames,
          maxAvOffsetMs: p.maxPresentationAvOffsetMs,
          underruns: p.underruns,
          heldPastFrameIntervalMs: p.ended.maxFrameHoldPastIntervalMs,
          colorCutLagMs: p.actualColorCutLagMs,
        })),
        resources: report.resources,
        audio: report.audio.map((a) => ({
          name: a.name,
          onsetOffsetMs: a.onsetOffsetMs,
          chunkParityError: a.chunkParityError,
        })),
        nativeCleanup: report.nativeCleanup,
      },
      null,
      2,
    ),
  );
} finally {
  await browser.close();
}
