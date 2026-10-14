import { chromium } from '@playwright/test';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import os from 'node:os';
import { Buffer } from 'node:buffer';

const environment = process.env.CLIPCRAFT_M6_RASTER_ENVIRONMENT ?? 'native-cloud';
const userSystem = environment === 'user-system';
const reportPath = process.env.CLIPCRAFT_M6_RASTER_REPORT ?? '/tmp/clipcraft-m6-raster-native.json';
const media = process.env.CLIPCRAFT_M6_MEDIA ?? '/tmp/clipcraft-m6-media';
const output = process.env.CLIPCRAFT_M6_RASTER_OUTPUT ?? '/tmp/clipcraft-m6-raster-exports';
const baseURL = process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:5273';
const browser = await chromium.launch({
  ...((process.env.PLAYWRIGHT_CHANNEL ?? (userSystem ? 'chrome' : ''))
    ? { channel: process.env.PLAYWRIGHT_CHANNEL ?? 'chrome' }
    : {}),
  headless: process.env.CLIPCRAFT_HEADED ? process.env.CLIPCRAFT_HEADED !== '1' : !userSystem,
});
const cdp = await browser.newBrowserCDPSession(),
  info = await cdp.send('SystemInfo.getInfo');
const report = {
  date: new Date().toISOString(),
  environment,
  browser: browser.version(),
  node: process.version,
  cpuQuota: await readFile('/sys/fs/cgroup/cpu.max', 'utf8').then(
    (s) => s.trim(),
    () => null,
  ),
  ffmpeg: execFileSync(process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg', ['-version'], {
    encoding: 'utf8',
  }).split('\n')[0],
  cpu: os.cpus()[0]?.model,
  logicalCpus: os.cpus().length,
  memoryGiB: os.totalmem() / 1024 ** 3,
  gpu: {
    devices: info.gpu.devices,
    renderer: info.gpu.auxAttributes?.glRenderer,
    featureStatus: info.gpu.featureStatus,
  },
  backend:
    'Shared TypeScript CPU compositor plus two bounded preview decode workers; full export reuses original decoding',
  optimization:
    'Approved source-raster refinement: geometry-aware optional source bounds; existing 960 default and original export retained. One ready/one-flight lanes and exact effect/Auto gates retained.',
  contract:
    'Explicit approximate 540/360/240 short-edge preview; original-grid 720p/1080p export. Same effect implementation; preview raster scale changes spatial pixels, not project values/FPS/export quality.',
  thresholds: {
    minimumSustainedFps: 28.5,
    previewScratchMiB: 48,
    exportScratchMiB: 96,
    inputMiB: 128,
    workerPingP95Ms: 50,
    uncompressedMaximumError: 1,
    decodedMeanError: 8,
  },
  samples: 20,
  warmups: 5,
  fixtures: [],
  cases: [],
  lifecycle: [],
  sourceReferences: [],
  selections: [],
  failures: [],
  rssSamplesBytes: [],
};
let sampling = false;
const timer = globalThis.setInterval(async () => {
  if (sampling) return;
  sampling = true;
  try {
    const { processInfo } = await cdp.send('SystemInfo.getProcessInfo');
    let bytes = 0;
    for (const { id } of processInfo) {
      const s = await readFile(`/proc/${id}/status`, 'utf8').catch(() => '');
      bytes += Number(s.match(/^VmRSS:\s+(\d+)/m)?.[1] ?? 0) * 1024;
    }
    report.rssSamplesBytes.push(bytes);
  } catch {
    /* Preserve completed samples; non-Linux RSS remains unqualified. */
  } finally {
    sampling = false;
  }
}, 250);
const percentile = (a, p) => {
  const b = [...a].sort((x, y) => x - y);
  return b[Math.min(b.length - 1, Math.ceil(b.length * p) - 1)];
};
async function save() {
  await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
}
async function decodedExport(encoded, width, height) {
  const path = join(output, `${width}x${height}.webm`);
  await writeFile(path, Buffer.from(encoded.fileBase64, 'base64'));
  const probe = JSON.parse(
    execFileSync(
      process.env.CLIPCRAFT_FFPROBE ?? 'ffprobe',
      [
        '-v',
        'error',
        '-count_frames',
        '-select_streams',
        'v:0',
        '-show_entries',
        'stream=width,height,nb_read_frames,codec_name',
        '-show_entries',
        'format=duration',
        '-of',
        'json',
        path,
      ],
      { encoding: 'utf8' },
    ),
  );
  const stream = probe.streams[0];
  if (
    stream.width !== width ||
    stream.height !== height ||
    Number(stream.nb_read_frames) !== 9 ||
    stream.codec_name !== 'vp9'
  )
    throw new Error('Full export grid/count/codec mismatch.');
  const frames = [];
  for (const reference of encoded.referenceFrames) {
    const actual = execFileSync(
      process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
      [
        '-v',
        'error',
        '-i',
        path,
        '-vf',
        `select=eq(n\\,${reference.frame})`,
        '-vsync',
        '0',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgba',
        '-frames:v',
        '1',
        'pipe:1',
      ],
      { maxBuffer: 16 * 1024 ** 2 },
    );
    const expected = Buffer.from(reference.base64, 'base64');
    if (actual.length !== expected.length) throw new Error('Export reference size mismatch.');
    let sum = 0;
    for (let i = 0; i < expected.length; i += 4)
      for (let c = 0; c < 3; c++) sum += Math.abs(actual[i + c] - expected[i + c]);
    const mean = sum / (width * height * 3);
    frames.push({ frame: reference.frame, meanChannelError: mean });
    if (mean > 8)
      report.failures.push({ width, height, gate: 'decodedExport', frame: reference.frame, mean });
  }
  return { probe, frames };
}
try {
  await mkdir(output, { recursive: true });
  const page = await browser.newPage();
  page.on('console', (m) => {
    if (m.text().startsWith('M6 adaptive ')) console.log(m.text());
  });
  await page.goto(`${baseURL}/qualification.html`);
  await page.evaluate(async () => {
    await import('/qualification/m6-raster.ts');
    const input = globalThis.document.createElement('input');
    input.id = 'adaptive-files';
    input.type = 'file';
    input.multiple = true;
    globalThis.document.body.append(input);
  });
  async function measure(width, height, tier, changing = false) {
    const result = await page.evaluate(
      async ({ width, height, tier, changing }) => {
        const files = Array.from(globalThis.document.querySelector('#adaptive-files').files);
        const result = await globalThis.measureM6Raster(
          files,
          width,
          height,
          tier,
          changing ? 30 : 20,
          changing,
        );
        if (!result.encoded) return result;
        const base64 = (data) => {
          let s = '';
          for (let i = 0; i < data.length; i += 32768)
            s += String.fromCharCode(...data.subarray(i, i + 32768));
          return globalThis.btoa(s);
        };
        return {
          ...result,
          encoded: {
            ...result.encoded,
            file: undefined,
            fileBase64: base64(new Uint8Array(await result.encoded.file.arrayBuffer())),
            referenceFrames: result.encoded.referenceFrames.map(({ frame, pixels }) => ({
              frame,
              base64: base64(pixels),
            })),
          },
        };
      },
      { width, height, tier, changing },
    );
    const summary = result.results.map(({ mode, times }) => {
      const t = times.map((x) => x.totalMs);
      return {
        mode,
        medianMs: percentile(t, 0.5),
        p95Ms: percentile(t, 0.95),
        fps: (1000 * t.length) / t.reduce((a, b) => a + b, 0),
      };
    });
    const pingP95Ms = result.pings.length ? percentile(result.pings, 0.95) : null;
    const throughputPass = tier === 'full' ? null : summary.every((s) => s.fps > 28.5);
    const decoderCachePeakBytes =
      result.released.decoder.peakCachedVideoBytes +
      result.released.sourceDecoders.reduce((n, d) => n + d.peakCachedVideoBytes, 0) +
      result.released.sources.reduce((n, s) => n + s.worker.peakCachedVideoBytes, 0);
    const resourcePass =
      result.prepared.ledger.scratchBytes <= (tier === 'full' ? 96 : 48) * 1024 ** 2 &&
      result.prepared.inputBytes <= 128 * 1024 ** 2 &&
      result.prepared.decodeTransferReservationBytes <= 16 * 1024 ** 2 &&
      result.prepared.combinedInputReservationBytes <= 128 * 1024 ** 2 &&
      decoderCachePeakBytes <= 64 * 1024 ** 2;
    const encodingPingP95Ms = result.encodingPings.length
      ? percentile(result.encodingPings, 0.95)
      : null;
    const responsivenessPass =
      tier === 'full'
        ? pingP95Ms !== null &&
          pingP95Ms <= 50 &&
          encodingPingP95Ms !== null &&
          encodingPingP95Ms <= 50
        : pingP95Ms !== null && pingP95Ms <= 50;
    const sourceCleanupPass = result.released.sources.every(
      ({ lane, worker }) =>
        lane.opened === lane.closed &&
        lane.ownedBytes === 0 &&
        lane.ready === 0 &&
        lane.inFlight === 0 &&
        lane.active === 0 &&
        lane.peakReady <= 1 &&
        lane.peakInFlight <= 1 &&
        worker.produced === worker.transferred + worker.closed &&
        worker.transferred === lane.opened &&
        worker.decoders.every(
          (d) =>
            d.inputs === 0 &&
            d.activeOperations === 0 &&
            d.openedSamples === d.closedSamples &&
            d.cacheBitmapsOpened === d.cacheBitmapsClosed &&
            d.videoCursorStarts === d.videoCursorCloses,
        ),
    );
    if (
      !result.released.sourceDecoders.every(
        (d) =>
          d.inputs === 0 &&
          d.openedSamples === d.closedSamples &&
          d.cacheBitmapsOpened === d.cacheBitmapsClosed &&
          d.videoCursorStarts === d.videoCursorCloses,
      )
    )
      throw new Error('Prepared source decoder cleanup failed.');
    if (!sourceCleanupPass) throw new Error('Source-worker ownership/queue cleanup failed.');
    const complete = {
      ...result,
      summary,
      pingP95Ms,
      throughputPass,
      resourcePass,
      sourceCleanupPass,
      decoderCachePeakBytes,
      responsivenessPass,
      encodingPingP95Ms,
    };
    if (result.encoded) {
      complete.independentExport = await decodedExport(result.encoded, width, height);
      delete result.encoded.fileBase64;
      delete result.encoded.referenceFrames;
    }
    report.cases.push(complete);
    console.log(
      JSON.stringify({
        environment,
        width,
        height,
        tier,
        changing,
        summary,
        pingP95Ms,
        throughputPass,
        resourcePass,
        sourceCleanupPass,
        decoderCachePeakBytes,
        responsivenessPass,
        encodingPingP95Ms,
      }),
    );
    await save();
    return complete;
  }
  for (const [file, width, height] of [
    ['owned-720.mp4', 1280, 720],
    ['owned-720-portrait.mp4', 720, 1280],
    ['owned-1080.mp4', 1920, 1080],
    ['owned-1080-portrait.mp4', 1080, 1920],
  ]) {
    const path = join(media, file),
      bytes = await readFile(path);
    report.fixtures.push({
      file,
      width,
      height,
      bytes: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    });
    await page
      .locator('#adaptive-files')
      .setInputFiles([path, path, 'tests/fixtures/overlay-alpha.png']);
    const sourceReferences = await page.evaluate(
      async ({ width, height }) => {
        const mod = await import('/qualification/m6-raster-reference.ts');
        return await mod.qualifyM6RasterSources(
          globalThis.document.querySelector('#adaptive-files').files[0],
          width,
          height,
        );
      },
      { width, height },
    );
    report.sourceReferences.push({ width, height, ...sourceReferences });
    const sourceReferenceCleanupPass =
      sourceReferences.imagesOpened === sourceReferences.imagesClosed &&
      sourceReferences.decoders.every(
        (d) =>
          d.inputs === 0 &&
          d.openedSamples === d.closedSamples &&
          d.cacheBitmapsOpened === d.cacheBitmapsClosed &&
          d.videoCursorStarts === d.videoCursorCloses,
      );
    if (!sourceReferenceCleanupPass)
      report.failures.push({ width, height, gate: 'sourceReferenceCleanup' });
    if (sourceReferences.error)
      report.failures.push({
        width,
        height,
        gate: 'sourceRasterReference',
        error: sourceReferences.error,
      });
    let selected = null;
    for (const tier of [540, 360, 240]) {
      const candidate = await measure(width, height, tier);
      if (!candidate.throughputPass || !candidate.resourcePass || !candidate.responsivenessPass)
        continue;
      const changing = await measure(width, height, tier, true);
      if (changing.throughputPass && changing.resourcePass && changing.responsivenessPass) {
        selected = tier;
        break;
      }
    }
    report.selections.push({ width, height, shortEdge: selected });
    if (selected === null) {
      report.failures.push({ width, height, gate: 'noQualifiedPreviewTierIncludingChangingMedia' });
      await save();
    }
    const full = await measure(width, height, 'full');
    if (!full.resourcePass || !full.responsivenessPass) {
      report.failures.push({
        width,
        height,
        gate: 'fullGridResourceOrResponsiveness',
        pingP95Ms: full.pingP95Ms,
        encodingPingP95Ms: full.encodingPingP95Ms,
      });
    }
    const lifecycle = await page.evaluate(
      async ({ width, height }) => {
        const mod = await import('/qualification/m6-raster-lifecycle.ts');
        const files = Array.from(globalThis.document.querySelector('#adaptive-files').files);
        return await mod.qualifyM6RasterLifecycle(files, width, height);
      },
      { width, height },
    );
    report.lifecycle.push({ width, height, ...lifecycle });
    if (!lifecycle.passed)
      report.failures.push({ width, height, gate: 'lifecycle', error: lifecycle.error });
    await save();
  }
  report.outcome = report.failures.length ? 'FAIL_RASTER_INITIAL_GATE' : 'PASS_RASTER_INITIAL_GATE';
  process.exitCode = report.failures.length ? 1 : 0;
} catch (error) {
  report.outcome = 'FAIL_RASTER_QUALIFICATION';
  report.error = String(error);
  process.exitCode = 1;
  console.error(String(error));
} finally {
  globalThis.clearInterval(timer);
  await save();
  await browser.close();
}
