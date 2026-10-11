import { Buffer } from 'node:buffer';
import { setInterval, clearInterval } from 'node:timers';
import { chromium, expect } from '@playwright/test';
import { mkdtemp, rm, writeFile, stat } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
const directory = await mkdtemp(resolve(os.tmpdir(), 'clipcraft-export-benchmark-'));
const context = await chromium.launchPersistentContext(resolve(directory, 'browser'), {
  channel: process.env.PLAYWRIGHT_CHANNEL ?? 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
  viewport: { width: 1440, height: 900 },
});
const ffmpeg = process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
  ffprobe = process.env.CLIPCRAFT_FFPROBE ?? 'ffprobe';
const report = {
  browser: context.browser().version(),
  cpu: os.cpus()[0]?.model,
  logicalCpus: os.cpus().length,
  ramGiB: os.totalmem() / 1024 ** 3,
  platform: os.platform(),
  headed: process.env.CLIPCRAFT_HEADED === '1',
  cases: [],
  limitations:
    'RSS is sampled aggregate Chrome process-tree RSS (shared-page double counting/browser overhead), not a continuous/private/native/GPU maximum. Owned tiny 320x180/160x90 inputs are reused across sixty seconds, two video layers and four audio sources. These measurements do not qualify arbitrary camera, 4K, longer projects, or other browsers.',
};
let peak = 0;
function sampleRss() {
  const rows = execFileSync('ps', ['-eo', 'pid,ppid,rss,args'], { encoding: 'utf8' })
    .split('\n')
    .flatMap((line) => {
      const m = line.match(/^\s*(\d+)\s+(\d+)\s+(\d+)\s+(.*)$/);
      return m ? [{ pid: +m[1], parent: +m[2], bytes: +m[3] * 1024, command: m[4] }] : [];
    });
  const ids = new Set(
    rows
      .filter((r) => r.command.includes(`--user-data-dir=${resolve(directory, 'browser')}`))
      .map((r) => r.pid),
  );
  for (let i = 0; i < 8; i++) for (const r of rows) if (ids.has(r.parent)) ids.add(r.pid);
  const rss = rows.filter((r) => ids.has(r.pid)).reduce((n, r) => n + r.bytes, 0);
  peak = Math.max(peak, rss);
  return rss;
}
const timer = setInterval(sampleRss, 250);
try {
  await context.addInitScript(() => {
    globalThis.clipcraftExportAudit = { created: 0, terminated: 0, results: [], progress: [] };
    const Native = globalThis.Worker;
    globalThis.Worker = class extends Native {
      constructor(url, options) {
        super(url, options);
        this.exportWorker = String(url).includes('export.worker');
        if (this.exportWorker) globalThis.clipcraftExportAudit.created++;
        this.addEventListener('message', ({ data }) => {
          if (data?.kind === 'complete') globalThis.clipcraftExportAudit.results.push(data);
          if (data?.kind === 'progress')
            globalThis.clipcraftExportAudit.progress.push(data.progress);
        });
      }
      terminate() {
        if (this.exportWorker) globalThis.clipcraftExportAudit.terminated++;
        super.terminate();
      }
    };
  });
  const page = await context.newPage();
  await page.goto(`${process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4574'}/`);
  for (const name of ['av-h264-aac.mp4', 'av-vp8-opus.webm', 'tone.mp3', 'mono-44100.wav']) {
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  }
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  const project = await page.evaluate(async () => {
    const db = await new Promise((resolve) => {
      const r = globalThis.indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    const row = await new Promise((resolve) => {
      const r = db
        .transaction('projects')
        .objectStore('projects')
        .get(globalThis.sessionStorage.getItem('clipcraft-active-project'));
      r.onsuccess = () => resolve(r.result);
    });
    db.close();
    return JSON.parse(row.current);
  });
  project.name = 'Owned sixty-second export';
  const seq = project.sequences[0],
    originals = seq.clips;
  seq.clips = [];
  for (let block = 0; block < 20; block++)
    for (const original of originals) {
      const clip = globalThis.structuredClone(original);
      clip.id = `export-bench-${block}-${original.id}`;
      clip.linkGroupId = null;
      clip.startFrame = block * 90;
      clip.durationFrames = 90;
      const n = BigInt(clip.sourceIn.num),
        d = BigInt(clip.sourceIn.den);
      clip.sourceOut = { num: String(n + 3n * d), den: String(d) };
      seq.clips.push(clip);
    }
  for (const track of seq.tracks)
    track.clipIds = seq.clips.filter((c) => c.trackId === track.id).map((c) => c.id);
  await page.getByText('Projects', { exact: true }).click();
  await page.getByLabel('Restore manifest').setInputFiles({
    name: 'owned-benchmark.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(project)),
  });
  await expect(page.getByLabel('Project name')).toHaveValue(project.name);
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  for (const size of [720, 1080]) {
    await page.getByRole('button', { name: 'Export video', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
      timeout: 60000,
    });
    const width = (size * 16) / 9;
    const option = page
      .getByLabel('Export configuration')
      .locator('option')
      .filter({ hasText: `WebM · VP9/Opus · ${width} × ${size}` });
    await page.getByLabel('Export configuration').selectOption(await option.getAttribute('value'));
    const baseline = sampleRss();
    peak = baseline;
    const loadStart = os.loadavg();
    const start = performance.now();
    await page.getByRole('button', { name: 'Start export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
      timeout: 600000,
    });
    const elapsedMs = performance.now() - start;
    const peakRss = peak;
    const event = page.waitForEvent('download');
    await page.getByRole('link', { name: 'Download video' }).click();
    const download = await event;
    const file = resolve(directory, `export-${size}.webm`);
    await download.saveAs(file);
    const probe = JSON.parse(
      execFileSync(
        ffprobe,
        ['-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', file],
        { encoding: 'utf8' },
      ),
    );
    delete probe.format.filename;
    const video = probe.streams.find((s) => s.codec_type === 'video'),
      audio = probe.streams.find((s) => s.codec_type === 'audio');
    if (
      Number(video.nb_read_frames) !== 1800 ||
      video.width !== width ||
      video.height !== size ||
      audio?.codec_name !== 'opus'
    )
      throw new Error('Export output does not match benchmark profile.');
    execFileSync(ffmpeg, ['-v', 'error', '-i', file, '-f', 'null', '-']);
    const audit = await page.evaluate(() => {
      const result = { ...globalThis.clipcraftExportAudit.results.at(-1) };
      delete result.file;
      return {
        created: globalThis.clipcraftExportAudit.created,
        terminated: globalThis.clipcraftExportAudit.terminated,
        result,
        progress: globalThis.clipcraftExportAudit.progress,
      };
    });
    await page.getByRole('button', { name: 'Close export' }).click();
    const stages = await page.evaluate(async () => {
      const d = await (
        await globalThis.navigator.storage.getDirectory()
      ).getDirectoryHandle('clipcraft-exports-v1');
      const names = [];
      for await (const name of d.keys()) names.push(name);
      return names;
    });
    if (stages.length) throw new Error('Completed export stage was not released.');
    report.cases.push({
      size,
      frames: 1800,
      duration: 60,
      elapsedMs,
      speedRelativeToRealtime: 60000 / elapsedMs,
      outputBytes: (await stat(file)).size,
      baselineChromeRssBytes: baseline,
      peakChromeAggregateRssBytes: peakRss,
      loadStart,
      loadEnd: os.loadavg(),
      independentProbe: probe,
      independentDecode: true,
      stagesAfterClose: stages,
      audit,
    });
    console.log(size, elapsedMs.toFixed(0), 'ms', peakRss, 'RSS bytes');
  }
  // Actual cancellation during rendering, then acknowledged storage/resource cleanup.
  await page.getByRole('button', { name: 'Export video', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({ timeout: 60000 });
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
  const cancelled = performance.now();
  await page.getByRole('button', { name: 'Cancel export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
  report.cancellationLatencyMs = performance.now() - cancelled;
  await page.getByRole('button', { name: 'Close export' }).click();
} finally {
  clearInterval(timer);
  await context.close();
  await writeFile(
    process.env.CLIPCRAFT_EXPORT_REPORT ?? '/tmp/clipcraft-export-performance.json',
    JSON.stringify(report, null, 2) + '\n',
  );
  await rm(directory, { recursive: true, force: true });
}
