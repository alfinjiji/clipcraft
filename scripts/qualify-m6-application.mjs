import { Buffer } from 'node:buffer';
import { setInterval, clearInterval } from 'node:timers';
import { chromium, expect } from '@playwright/test';
import { mkdtemp, rm, writeFile, stat } from 'node:fs/promises';
import { readdirSync, readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { resolve, basename } from 'node:path';
import os from 'node:os';
import { performance } from 'node:perf_hooks';
const staticContent = true;
const previewOnly = process.env.CLIPCRAFT_M6_PREVIEW_ONLY === '1';
const lifecycleOnly = process.env.CLIPCRAFT_M6_LIFECYCLE_ONLY === '1';
if (previewOnly && lifecycleOnly)
  throw new Error('Choose one explicitly scoped qualification mode.');
const transitionCohort = process.env.CLIPCRAFT_M6_TRANSITION_COHORT === '1';
const hdSources = [process.env.CLIPCRAFT_M6_SOURCE_A, process.env.CLIPCRAFT_M6_SOURCE_B];
function canonical(num, den) {
  let a = num < 0n ? -num : num,
    b = den;
  while (b) [a, b] = [b, a % b];
  return { num: String(num / a), den: String(den / a) };
}
if (hdSources.some(Boolean) && !hdSources.every(Boolean))
  throw new Error('Provide both owned M6 source paths.');
const directory = await mkdtemp(resolve(os.tmpdir(), 'clipcraft-export-benchmark-'));
const context = await chromium.launchPersistentContext(resolve(directory, 'browser'), {
  ...(process.env.PLAYWRIGHT_CHANNEL ? { channel: process.env.PLAYWRIGHT_CHANNEL } : {}),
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
  scope: lifecycleOnly
    ? 'lifecycle-only resource qualification'
    : previewOnly
      ? 'preview-only preliminary qualification'
      : 'complete application qualification',
  stage: 'importing-owned-media',
  rssMethod:
    'Linux /proc status sampled every 250 ms; Chrome profile process tree, shared pages counted per process',
  cases: [],
  limitations:
    'RSS is sampled aggregate Chrome process-tree RSS (shared-page double counting/browser overhead), not a continuous/private/native/GPU maximum. Owned tiny 320x180/160x90 inputs are reused across sixty seconds, two video layers and four audio sources. These measurements do not qualify arbitrary camera, 4K, longer projects, or other browsers.',
};
let peak = 0;
function sampleRss() {
  const rows = readdirSync('/proc')
    .filter((n) => /^\d+$/.test(n))
    .flatMap((name) => {
      try {
        const status = readFileSync(`/proc/${name}/status`, 'utf8');
        return [
          {
            pid: Number(name),
            parent: Number(status.match(/^PPid:\s+(\d+)/m)?.[1]),
            bytes: Number(status.match(/^VmRSS:\s+(\d+)/m)?.[1] ?? 0) * 1024,
            command: readFileSync(`/proc/${name}/cmdline`, 'utf8').replaceAll('\0', ' '),
          },
        ];
      } catch (error) {
        if (['ENOENT', 'ESRCH', 'EACCES'].includes(error.code)) return [];
        throw error;
      }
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
let page;
const reportPath =
  process.env.CLIPCRAFT_M6_APPLICATION_REPORT ?? '/tmp/clipcraft-m6-application-performance.json';
let writingCheckpoint = false;
const checkpointTimer = setInterval(() => {
  if (!page || writingCheckpoint) return;
  writingCheckpoint = true;
  void (async () => {
    const live = await page.evaluate(() => ({
      playback: globalThis.document.querySelector('[aria-label="Playback status"]')?.textContent,
      exportStatus: globalThis.document.querySelector('[aria-label="Export status"]')?.textContent,
      exportProgress: globalThis.clipcraftExportAudit.progress.at(-1) ?? null,
      pingSamples: globalThis.ownedM6Pings.length,
    }));
    report.live = live;
    await writeFile(
      reportPath + '.partial',
      JSON.stringify(
        {
          ...report,
          outcome: 'RUNNING_NOT_COMPLETED',
          sampledPeakChromeTreeRssMiB: peak / 1024 ** 2,
        },
        null,
        2,
      ) + '\n',
    );
  })()
    .catch((error) => {
      report.checkpointError = String(error);
    })
    .finally(() => {
      writingCheckpoint = false;
    });
}, 30000);
try {
  report.contextReleases = [];
  await context.exposeBinding('ownedM6ContextRelease', (_source, value) => {
    report.contextReleases.push(value);
  });
  await context.addInitScript(() => {
    globalThis.ownedWorkerEvents = [];
    globalThis.ownedEffectFrames = [];
    globalThis.ownedM6Pings = [];
    globalThis.clipcraftExportAudit = { created: 0, terminated: 0, results: [], progress: [] };
    const Native = globalThis.Worker;
    globalThis.Worker = class extends Native {
      constructor(url, options) {
        super(url, options);
        this.exportWorker = String(url).includes('export.worker');
        this.label = String(url).split('/').at(-1);
        this.pingTimer = null;
        this.pingFlight = null;
        this.pingNonce = 0;
        this.addEventListener('message', ({ data }) => {
          if (data?.kind === 'pong' && this.pingFlight?.nonce === data.nonce) {
            globalThis.ownedM6Pings.push(globalThis.performance.now() - this.pingFlight.at);
            this.pingFlight = null;
          }
          if (data?.kind === 'complete' || data?.kind === 'error') {
            if (this.pingTimer) globalThis.clearInterval(this.pingTimer);
            this.pingTimer = null;
          }
          if (this.label.includes('effect-preview') && data?.released)
            void globalThis.ownedM6ContextRelease(data.released);
          if (this.label.includes('effect-preview') && data?.image && data.diagnostics?.timings) {
            globalThis.ownedEffectFrames.push({
              timelineSeconds: data.image.timestamp,
              timings: data.diagnostics.timings,
              atMs: globalThis.performance.now(),
            });
            if (globalThis.ownedEffectFrames.length > 2200) globalThis.ownedEffectFrames.shift();
          }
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
        if (this.exportWorker && data?.kind === 'export' && !this.pingTimer) {
          this.pingTimer = globalThis.setInterval(() => {
            if (this.pingFlight) return;
            this.pingFlight = { nonce: ++this.pingNonce, at: globalThis.performance.now() };
            super.postMessage({ version: 1, id: data.id, kind: 'ping', nonce: this.pingNonce });
          }, 200);
        }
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
        if (this.pingTimer) globalThis.clearInterval(this.pingTimer);
        if (this.exportWorker) globalThis.clipcraftExportAudit.terminated++;
        super.terminate();
      }
    };
  });
  page = await context.newPage();
  await page.goto(`${process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4574'}/`);
  report.graphics = await page.evaluate(() => {
    const canvas = new globalThis.OffscreenCanvas(1, 1),
      gl = canvas.getContext('webgl2');
    if (!gl) return { webgl2: false, renderer: null };
    const ext = gl.getExtension('WEBGL_debug_renderer_info');
    const result = {
      webgl2: true,
      vendor: gl.getParameter(ext?.UNMASKED_VENDOR_WEBGL ?? gl.VENDOR),
      renderer: gl.getParameter(ext?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER),
      version: gl.getParameter(gl.VERSION),
      effectsBackend:
        'shared TypeScript CPU / worker Canvas2D; this GL probe does not identify video-codec acceleration',
    };
    gl.getExtension('WEBGL_lose_context')?.loseContext();
    canvas.width = 1;
    canvas.height = 1;
    return result;
  });
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  for (const name of ['av-h264-aac.mp4', 'av-vp8-opus.webm', 'tone.mp3', 'mono-44100.wav']) {
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  }
  for (const file of hdSources.filter(Boolean)) {
    await page.getByLabel('Choose media file').setInputFiles(resolve(file));
    await expect(
      page.getByRole('button', { name: `Add ${basename(file)} at playhead` }),
    ).toBeEnabled();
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
  project.name = 'Owned M6 sixty-second effects qualification';
  const seq = project.sequences[0],
    originals = seq.clips.filter((c) => c.kind === 'video' || c.kind === 'audio'),
    statics = seq.clips.filter((c) => c.kind !== 'video' && c.kind !== 'audio');
  if (process.env.CLIPCRAFT_M6_WIDTH || process.env.CLIPCRAFT_M6_HEIGHT) {
    seq.width = Number(process.env.CLIPCRAFT_M6_WIDTH);
    seq.height = Number(process.env.CLIPCRAFT_M6_HEIGHT);
    if (!['1280x720', '720x1280', '1920x1080', '1080x1920'].includes(`${seq.width}x${seq.height}`))
      throw new Error('M6 application study requires an approved 720p/1080p geometry.');
  }
  report.geometry = { width: seq.width, height: seq.height };
  if (hdSources.every(Boolean)) {
    const videos = originals.filter((c) => c.kind === 'video');
    if (videos.length !== 2) throw new Error('Expected exactly two source video clips.');
    for (const [i, clip] of videos.entries()) {
      const asset = project.assets.find((a) => a.name === basename(hdSources[i]));
      const stream = asset?.streams.find((s) => s.kind === 'video');
      if (!stream) throw new Error('Owned HD video stream missing.');
      clip.assetId = asset.id;
      clip.streamId = stream.id;
      clip.sourceIn = stream.start;
    }
    report.videoInputs = videos.map((c) => {
      const a = project.assets.find((a) => a.id === c.assetId);
      return {
        name: a.name,
        sha256: a.hash,
        bytes: a.byteLength,
        stream: a.streams.find((s) => s.id === c.streamId),
      };
    });
    report.limitations = report.limitations.replace(
      'Owned tiny 320x180/160x90 inputs',
      'Owned HD source inputs',
    );
  }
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
  if (transitionCohort) {
    const videos = originals.filter((c) => c.kind === 'video'),
      trackId = videos[0].trackId;
    seq.clips = seq.clips.filter((c) => c.kind !== 'video');
    const pair = [];
    for (let block = 0; block < 40; block++) {
      const clip = globalThis.structuredClone(videos[block % 2]),
        n = BigInt(clip.sourceIn.num),
        d = BigInt(clip.sourceIn.den);
      clip.id = `m6-changing-pair-${block}`;
      clip.linkGroupId = null;
      clip.trackId = trackId;
      clip.startFrame = block * 45;
      clip.durationFrames = 45;
      // Real 3-second originals leave both leading/trailing handles; audio keeps
      // its existing sixty-second/four-source mapping independently.
      clip.sourceIn = canonical(2n * n + d, 2n * d);
      clip.sourceOut = canonical(n + 2n * d, d);
      pair.push(clip);
    }
    seq.clips.push(...pair);
    seq.transitions = pair.slice(0, -1).map((clip, i) => ({
      id: `m6-changing-edge-${i}`,
      version: 1,
      enabled: true,
      trackId,
      fromClipId: clip.id,
      toClipId: pair[i + 1].id,
      kind: ['crossfade', 'dissolve', 'fade-to-black'][i % 3],
      durationFrames: 15,
    }));
    report.transitionWorkload =
      'Forty changing 45-frame clips from two real HD originals, 39 alternating crossfade/smooth-dissolve/fade-to-black edges of 15 frames, maximum blur/color on each endpoint plus PNG/title/changing captions; four original audio sources unchanged.';
  }
  // All actual visual layers carry the approved maximum blur and bounded color look.
  // Audio clips and original metadata/timing stay untouched.
  for (const clip of seq.clips)
    if (clip.kind !== 'audio') {
      clip.visualEffects.brightness = { version: 1, enabled: true, amount: 13 };
      clip.visualEffects.contrast = { version: 1, enabled: true, amount: 17 };
      clip.visualEffects.saturation = { version: 1, enabled: true, amount: 123 };
      clip.visualEffects.blur = { version: 1, enabled: true, amount: 24 };
      clip.visualEffects.preset = { version: 1, enabled: true, preset: 'warm', intensity: 60 };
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
  report.stage = 'warm-seeks';
  console.log('M6 application: actual effect-bearing warm seeks');
  if (staticContent && !lifecycleOnly) {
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
    report.warmSeeks = { wallMs: seeks, nativeMs: nativeSeeks, before };
    report.stage = 'sixty-second-changing-media-playback';
    console.log('M6 application: sixty-second changing-media/audio playback');
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    // This new feature evaluates three explicit grids before anchoring audio. Measure that
    // cold calibration separately; the existing no-effect tests and timing/drop gates stay fixed.
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing', {
      timeout: 60000,
    });
    report.calibrationAndPrerollMs = performance.now() - start;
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
      firstVisitSeeksMs: nativeSeeks.slice(0, 4),
      revisitedWarmSeekP95Ms: percentile(nativeSeeks.slice(4), 0.95),
      warmSeekP95Ms: percentile(seeks, 0.95),
      presentationOffsetP95Ms: percentile(
        presentation.map((s) => Math.abs(s.timelineSeconds - s.frame / 30) * 1000),
        0.95,
      ),
      dropPercentage: ((after.droppedFrames - before.droppedFrames) / 1800) * 100,
      presentation,
      before,
      after,
      effectFrames: await page.evaluate(() => globalThis.ownedEffectFrames),
    };
    if (after.underruns !== before.underruns || after.maxAvOffsetMs >= 40)
      throw new Error('M6 preview violated unchanged audio/timing requirement.');
    if (report.preview.dropPercentage >= 5)
      throw new Error('M6 actual playback exceeds the unchanged <5% drop gate.');
  }
  if (!previewOnly && !lifecycleOnly) {
    report.stage = 'concurrent-sixty-second-playback-export';
    console.log('M6 application: actual concurrent sixty-second playback/export');
    await page.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    const read = async () =>
      JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
    const before = await read();
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing', {
      timeout: 60000,
    });
    await page.getByRole('button', { name: 'Export video', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
      timeout: 60000,
    });
    await page.getByRole('button', { name: 'Start export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
    const progressBefore = await page.evaluate(
      () => globalThis.clipcraftExportAudit.progress.at(-1)?.frames ?? 0,
    );
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
      timeout: 90000,
    });
    const after = await read();
    const progressAfter = await page.evaluate(
      () => globalThis.clipcraftExportAudit.progress.at(-1)?.frames ?? 0,
    );
    const pings = await page.evaluate(() => globalThis.ownedM6Pings);
    const sorted = pings.slice().sort((a, b) => a - b);
    report.concurrent = {
      before,
      after,
      exportFramesBefore: progressBefore,
      exportFramesAfter: progressAfter,
      dropPercentage: ((after.droppedFrames - before.droppedFrames) / 1800) * 100,
      pingSamples: pings.length,
      pingP95Ms: sorted[Math.ceil(sorted.length * 0.95) - 1] ?? null,
    };
    if (
      progressAfter <= progressBefore ||
      after.underruns !== before.underruns ||
      after.maxAvOffsetMs >= 40 ||
      report.concurrent.dropPercentage >= 5 ||
      !pings.length ||
      report.concurrent.pingP95Ms > 50
    )
      throw new Error(
        'M6 concurrent playback/export violates the unchanged progress, drop, audio or responsiveness gate.',
      );
    const cancelling = performance.now();
    await page.getByRole('button', { name: 'Cancel export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
    report.concurrent.cancellationUiMs = performance.now() - cancelling;
    await page.getByRole('button', { name: 'Close export' }).click();
  }
  if (!previewOnly && !lifecycleOnly)
    for (const size of [720, 1080]) {
      report.stage = `full-sixty-second-export-${size}`;
      console.log(`M6 application: full sixty-second ${size} export`);
      await page.getByRole('button', { name: 'Export video', exact: true }).click();
      await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
        timeout: 60000,
      });
      const width = seq.width >= seq.height ? (size * 16) / 9 : size,
        height = seq.width >= seq.height ? size : (size * 16) / 9;
      const option = page
        .getByLabel('Export configuration')
        .locator('option')
        .filter({ hasText: `WebM · VP9/Opus · ${width} × ${height}` });
      await page
        .getByLabel('Export configuration')
        .selectOption(await option.getAttribute('value'));
      const baseline = sampleRss();
      peak = baseline;
      const loadStart = os.loadavg();
      const start = performance.now();
      const pingStart = await page.evaluate(() => globalThis.ownedM6Pings.length);
      await page.getByRole('button', { name: 'Start export' }).click();
      await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
        // Full-grid M6 disables processed static caches to retain the scratch bound.
        // This new stress study allows thirty minutes per sixty-second output; existing
        // M4/M5 scripts/tests and all frame/quality/cancellation thresholds are unchanged.
        timeout: 1800000,
      });
      const elapsedMs = performance.now() - start;
      const exportPings = await page.evaluate(
        (from) => globalThis.ownedM6Pings.slice(from),
        pingStart,
      );
      const sortedPings = exportPings.slice().sort((a, b) => a - b);
      const exportPingP95Ms = sortedPings[Math.ceil(sortedPings.length * 0.95) - 1] ?? null;
      if (!exportPings.length || exportPingP95Ms > 50)
        throw new Error('M6 full export violates the unchanged worker responsiveness gate.');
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
        video.height !== height ||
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
        width,
        height,
        frames: 1800,
        duration: 60,
        elapsedMs,
        workerPingSamples: exportPings.length,
        workerPingP95Ms: exportPingP95Ms,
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
  if (staticContent && !previewOnly) {
    report.cleanupCycles = [];
    const benchmarkId = await page.evaluate(() =>
      globalThis.sessionStorage.getItem('clipcraft-active-project'),
    );
    for (let cycle = 0; cycle < 10; cycle++) {
      report.stage = `lifecycle-${cycle + 1}`;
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
      await page.getByRole('button', { name: 'Play', exact: true }).click();
      await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing', {
        timeout: 60000,
      });
      const playingBefore = JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
      await expect
        .poll(async () =>
          Number(await page.locator('.preview-frame canvas').getAttribute('data-frame')),
        )
        .toBeGreaterThan(((cycle * 73) % 1800) + 20);
      await page.getByRole('button', { name: 'Pause', exact: true }).click();
      const played = JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
      if (played.underruns !== playingBefore.underruns || played.maxAvOffsetMs >= 40)
        throw new Error('M6 lifecycle playback violates audio/freshness requirements.');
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
        throw new Error('M6 project switch retained native resources.');
      if (!(await page.getByRole('button', { name: 'Open project', exact: true }).isVisible()))
        await page.locator('.project-menu summary').click();
      await page.getByLabel('Stored project').selectOption(benchmarkId);
      await page.getByRole('button', { name: 'Open project', exact: true }).click();
      await expect(page.getByLabel('Project name')).toHaveValue(project.name);
      await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
      const cdp = await context.newCDPSession(page);
      await cdp.send('HeapProfiler.collectGarbage');
      const heap = await cdp.send('Runtime.getHeapUsage');
      if (process.env.CLIPCRAFT_M6_HEAP_SNAPSHOTS === '1' && [0, 5, 9].includes(cycle)) {
        const chunks = [];
        cdp.on('HeapProfiler.addHeapSnapshotChunk', ({ chunk }) => chunks.push(chunk));
        await cdp.send('HeapProfiler.takeHeapSnapshot');
        await writeFile(`${reportPath}.heap-${cycle}.json`, chunks.join(''));
      }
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
        throw new Error('M6 cleanup retained sources/requests/owned bitmaps.');
    }
  }
  if (!previewOnly) {
    // Actual cancellation during rendering, then acknowledged storage/resource cleanup.
    await page.getByRole('button', { name: 'Export video', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
      timeout: 60000,
    });
    await page.getByRole('button', { name: 'Start export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
    const cancelled = performance.now();
    await page.getByRole('button', { name: 'Cancel export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
    report.cancellationLatencyMs = performance.now() - cancelled;
    await page.getByRole('button', { name: 'Close export' }).click();
  }
  report.outcome = lifecycleOnly
    ? 'PASS_M6_LIFECYCLE_QUALIFICATION'
    : previewOnly
      ? 'PASS_M6_PRELIMINARY_PREVIEW_ONLY'
      : 'PASS_M6_APPLICATION_QUALIFICATION';
} catch (error) {
  report.outcome = 'FAIL_M6_APPLICATION_QUALIFICATION';
  report.error = String(error);
  if (page)
    report.failureDiagnostics = await page
      .evaluate(() => ({
        lastExportProgress: globalThis.clipcraftExportAudit.progress.at(-1) ?? null,
        diagnostics: globalThis.document.querySelector('[data-testid="preview-diagnostics"]')
          ?.textContent,
        playback: globalThis.document.querySelector('[aria-label="Playback status"]')?.textContent,
        workerEvents: globalThis.ownedWorkerEvents,
      }))
      .catch(() => null);
  throw error;
} finally {
  clearInterval(timer);
  clearInterval(checkpointTimer);
  report.sampledPeakChromeTreeRssMiB = peak / 1024 ** 2;
  await context.close();
  await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  await rm(directory, { recursive: true, force: true });
}
