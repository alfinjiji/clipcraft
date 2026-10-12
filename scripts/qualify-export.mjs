import { Buffer } from 'node:buffer';
import { setInterval, clearInterval } from 'node:timers';
import { chromium, expect } from '@playwright/test';
import { mkdtemp, rm, writeFile, stat } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { resolve } from 'node:path';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
const staticContent = process.env.CLIPCRAFT_M5_QUALIFICATION === '1';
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
    globalThis.ownedWorkerEvents = [];
    globalThis.clipcraftExportAudit = { created: 0, terminated: 0, results: [], progress: [] };
    const Native = globalThis.Worker;
    globalThis.Worker = class extends Native {
      constructor(url, options) {
        super(url, options);
        this.exportWorker = String(url).includes('export.worker');
        this.label = String(url).split('/').at(-1);
        this.addEventListener('message', ({ data }) => {
          globalThis.ownedWorkerEvents.push({
            event: 'reply',
            worker: this.label,
            id: data?.id,
            generation: data?.generation,
            kind: data?.kind,
            ok: data?.ok,
            error: data?.error,
            atMs: globalThis.performance.now(),
          });
          if (globalThis.ownedWorkerEvents.length > 200) globalThis.ownedWorkerEvents.shift();
        });
        if (this.exportWorker) globalThis.clipcraftExportAudit.created++;
        this.addEventListener('message', ({ data }) => {
          if (data?.kind === 'complete') globalThis.clipcraftExportAudit.results.push(data);
          if (data?.kind === 'progress')
            globalThis.clipcraftExportAudit.progress.push(data.progress);
        });
      }
      postMessage(data, options) {
        globalThis.ownedWorkerEvents.push({
          event: 'request',
          worker: this.label,
          id: data?.id,
          generation: data?.generation,
          kind: data?.kind,
          atMs: globalThis.performance.now(),
        });
        if (globalThis.ownedWorkerEvents.length > 200) globalThis.ownedWorkerEvents.shift();
        return super.postMessage(data, options);
      }
      terminate() {
        if (this.exportWorker) globalThis.clipcraftExportAudit.terminated++;
        super.terminate();
      }
    };
  });
  const page = await context.newPage();
  await page.goto(`${process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4574'}/`);
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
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
  if (staticContent) {
    await page
      .getByLabel('Choose media file')
      .setInputFiles(resolve('tests/fixtures/overlay-alpha.png'));
    await page.getByRole('button', { name: 'Add overlay-alpha.png at playhead' }).click();
    await page.getByRole('tab', { name: 'Text', exact: true }).click();
    await page.getByLabel('New title text').fill('ClipCraft Café');
    await page.getByRole('button', { name: 'Add title at playhead' }).click();
    await page.getByRole('tab', { name: 'Captions', exact: true }).click();
    await page.getByLabel('New caption text').fill('Owned caption');
    await page.getByRole('button', { name: 'Add caption at playhead' }).click();
    await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
    const updated = await page.evaluate(
      () =>
        new Promise((resolve) => {
          const r = globalThis.indexedDB.open('clipcraft-v1');
          r.onsuccess = () => {
            const db = r.result,
              q = db
                .transaction('projects')
                .objectStore('projects')
                .get(globalThis.sessionStorage.getItem('clipcraft-active-project'));
            q.onsuccess = () => {
              resolve(JSON.parse(q.result.current));
              db.close();
            };
          };
        }),
    );
    Object.assign(project, updated);
    report.staticWorkload =
      'One PNG image and one static title for sixty seconds; twenty changing three-second caption cues, plus two video/four audio sources.';
  }
  project.name = staticContent ? 'Owned M5 sixty-second export' : 'Owned sixty-second export';
  const seq = project.sequences[0],
    originals = seq.clips.filter((c) => c.kind === 'video' || c.kind === 'audio'),
    statics = seq.clips.filter((c) => c.kind !== 'video' && c.kind !== 'audio');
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
  if (staticContent)
    for (const original of statics) {
      if (original.kind === 'caption')
        for (let block = 0; block < 20; block++)
          seq.clips.push({
            ...original,
            id: `m5-cue-${block}`,
            text: `Owned caption ${block + 1}`,
            startFrame: block * 90,
            durationFrames: 90,
          });
      else
        seq.clips.push({
          ...original,
          durationFrames: 1800,
          ...(original.kind === 'image' ? { sourceOut: { num: '60', den: '1' } } : {}),
        });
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
  if (staticContent) {
    const diagnostics = async () =>
      JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
    const seeks = [],
      nativeSeeks = [];
    for (const frame of [300, 900, 1799, 0, 300, 900, 1799, 0, 300, 900, 1799, 0]) {
      const start = performance.now();
      await page.getByLabel('Seek frame').fill(String(frame));
      await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
        'data-frame',
        String(frame),
      );
      await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
      seeks.push(performance.now() - start);
      nativeSeeks.push((await diagnostics()).lastSeekMs);
    }
    await page.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    await page.evaluate(() => {
      globalThis.ownedM5Presentation = [];
      const canvas = globalThis.document.querySelector('.preview-frame canvas');
      globalThis.ownedM5Observer = new globalThis.MutationObserver(() => {
        if (canvas.dataset.playing !== 'true') return;
        const frame = Number(canvas.dataset.frame),
          clock = Number(canvas.dataset.timelineSeconds);
        if (Number.isFinite(frame) && Number.isFinite(clock))
          globalThis.ownedM5Presentation.push({
            frame,
            timelineSeconds: clock,
            presentedAtMs: globalThis.performance.now(),
          });
      });
      globalThis.ownedM5Observer.observe(canvas, {
        attributes: true,
        attributeFilter: ['data-frame'],
      });
    });
    const before = await diagnostics(),
      start = performance.now();
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
      timeout: 90000,
    });
    const after = await diagnostics();
    const presentation = await page.evaluate(() => {
      globalThis.ownedM5Observer.disconnect();
      return globalThis.ownedM5Presentation;
    });
    if (!presentation.length)
      throw new Error('No actual frame presentation samples were recorded.');
    const percentile = (values, p) =>
      values.slice().sort((a, b) => a - b)[Math.ceil(values.length * p) - 1] ?? null;
    report.preview = {
      wallMs: performance.now() - start,
      warmSeeksMs: seeks,
      nativeWarmSeeksMs: nativeSeeks,
      nativeWarmSeekP95Ms: percentile(nativeSeeks, 0.95),
      warmSeekP95Ms: percentile(seeks, 0.95),
      presentationOffsetP95Ms: percentile(
        presentation.map((s) => Math.abs(s.timelineSeconds - s.frame / 30) * 1000),
        0.95,
      ),
      dropPercentage: ((after.droppedFrames - before.droppedFrames) / 1800) * 100,
      presentation,
      before,
      after,
    };
    if (after.underruns !== before.underruns || after.maxAvOffsetMs >= 40)
      throw new Error('M5 preview violated unchanged audio/timing requirement.');
  }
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
    const cleanupStart = performance.now();
    const readStages = () =>
      page.evaluate(async () => {
        const d = await (
          await globalThis.navigator.storage.getDirectory()
        ).getDirectoryHandle('clipcraft-exports-v1');
        const names = [];
        for await (const name of d.keys()) names.push(name);
        return names;
      });
    // Close unmounts the dialog; durable removal completes asynchronously through
    // ExportJob.release. Await the existing ten-second cleanup contract, not a sleep.
    await expect.poll(readStages, { timeout: 10000 }).toEqual([]);
    const stages = await readStages();
    const cleanupLatencyMs = performance.now() - cleanupStart;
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
      cleanupLatencyMs,
      audit,
    });
    console.log(size, elapsedMs.toFixed(0), 'ms', peakRss, 'RSS bytes');
  }
  if (staticContent) {
    report.cleanupCycles = [];
    const benchmarkId = await page.evaluate(() =>
      globalThis.sessionStorage.getItem('clipcraft-active-project'),
    );
    for (let cycle = 0; cycle < 10; cycle++) {
      await page.reload();
      await expect(page.getByLabel('Project name')).toHaveValue(project.name);
      await page.getByLabel('Seek frame').fill(String((cycle * 73) % 1800));
      try {
        await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
      } catch (error) {
        report.cleanupFailure = {
          cycle,
          diagnostics: JSON.parse(await page.getByTestId('preview-diagnostics').textContent()),
          events: await page.evaluate(() => globalThis.ownedWorkerEvents),
        };
        throw error;
      }
      await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
        'data-frame',
        String((cycle * 73) % 1800),
      );
      await page.getByRole('button', { name: 'Export video', exact: true }).click();
      await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
        timeout: 60000,
      });
      await page.getByRole('button', { name: 'Start export' }).click();
      await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
      await page.getByRole('button', { name: 'Cancel export' }).click();
      await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
      await page.getByRole('button', { name: 'Close export' }).click();
      if (!(await page.getByRole('button', { name: 'New project', exact: true }).isVisible()))
        await page.locator('.project-menu summary').click();
      await page.getByRole('button', { name: 'New project', exact: true }).click();
      await expect(page.getByTestId('timeline-clip')).toHaveCount(0);
      await expect
        .poll(
          async () =>
            JSON.parse(await page.getByTestId('preview-diagnostics').textContent()).media.workers,
        )
        .toBe(0);
      const emptyDiagnostics = JSON.parse(
        await page.getByTestId('preview-diagnostics').textContent(),
      );
      if (emptyDiagnostics.sources !== 0 || emptyDiagnostics.bitmapsHeld !== 0)
        throw new Error('M5 project switch retained native resources.');
      if (!(await page.getByRole('button', { name: 'Open project', exact: true }).isVisible()))
        await page.locator('.project-menu summary').click();
      await page.getByLabel('Stored project').selectOption(benchmarkId);
      await page.getByRole('button', { name: 'Open project', exact: true }).click();
      await expect(page.getByLabel('Project name')).toHaveValue(project.name);
      await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
      const cdp = await context.newCDPSession(page);
      await cdp.send('HeapProfiler.collectGarbage');
      const heap = await cdp.send('Runtime.getHeapUsage');
      await cdp.detach();
      const diagnostics = JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
      report.cleanupCycles.push({
        cycle,
        heap,
        diagnostics,
        emptyDiagnostics,
        rssBytes: sampleRss(),
      });
      if (
        diagnostics.sources !== 0 ||
        diagnostics.media.pending !== 0 ||
        diagnostics.bitmapsHeld !== 0
      )
        throw new Error('M5 cleanup retained sources/requests/owned bitmaps.');
    }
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
