import { chromium } from '@playwright/test';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { Buffer } from 'node:buffer';
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import os from 'node:os';

const baseURL = process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:5273';
const mediaDirectory = process.env.CLIPCRAFT_M6_MEDIA ?? '/tmp/clipcraft-m6-media';
const outputDirectory = process.env.CLIPCRAFT_M6_GPU_OUTPUT ?? '/tmp/clipcraft-m6-webgl-output';
const samples = Number(process.env.CLIPCRAFT_M6_GPU_SAMPLES ?? 20);
const environment = process.env.CLIPCRAFT_M6_GPU_ENVIRONMENT ?? 'user-system';
const userSystem = environment === 'user-system';
const channel = process.env.PLAYWRIGHT_CHANNEL ?? (userSystem ? 'chrome' : undefined);
const headed = process.env.CLIPCRAFT_HEADED ? process.env.CLIPCRAFT_HEADED === '1' : userSystem;
const reportPath =
  process.env.CLIPCRAFT_M6_GPU_REPORT ??
  (userSystem ? '/tmp/clipcraft-m6-webgl-user-system.json' : '/tmp/clipcraft-m6-webgl-native.json');
console.log(JSON.stringify({ environment, channel: channel ?? 'pinned-chromium', headed }));
const browser = await chromium.launch({
  ...(channel ? { channel } : {}),
  headless: !headed,
});
const cdp = await browser.newBrowserCDPSession(),
  info = await cdp.send('SystemInfo.getInfo');
const activeRenderer = String(info.gpu.auxAttributes?.glRenderer ?? '');
const softwareRenderer = /swiftshader|llvmpipe|software|basic render/i.test(activeRenderer);
const namedHardware = /nvidia|intel|amd|radeon|apple|mali|adreno|powervr/i.test(activeRenderer);
const enabledGpuFeature = Object.values(info.gpu.featureStatus ?? {}).some((v) =>
  /^enabled/.test(String(v)),
);
const report = {
  date: new Date().toISOString(),
  environment,
  browser: browser.version(),
  channel: channel ?? 'pinned-chromium',
  headed,
  cpu: os.cpus()[0]?.model,
  logicalCpus: os.cpus().length,
  memoryGiB: os.totalmem() / 1024 ** 3,
  cpuQuota: await readFile('/sys/fs/cgroup/cpu.max', 'utf8').then(
    (s) => s.trim(),
    () => null,
  ),
  gpu: {
    devices: info.gpu.devices,
    renderer: info.gpu.auxAttributes?.glRenderer,
    featureStatus: info.gpu.featureStatus,
  },
  hardwareAcceleration: softwareRenderer ? false : namedHardware && enabledGpuFeature ? true : null,
  accelerationClassification: softwareRenderer
    ? 'software'
    : namedHardware && enabledGpuFeature
      ? 'hardware-indicated'
      : 'unknown',
  thresholds: {
    minimumSustainedFps: 28.5,
    scratchMiB: 96,
    inputMiB: 128,
    decodedMeanChannelError: 8,
    uncompressedMaximumChannelError: 1,
    workerPingP95Ms: 50,
  },
  workload:
    'Five warmups + measured canonical frames from frozen original video/image/title/caption pixels; shared GPU renderer serves preview bitmap and actual VP9 encoder canvas. This initial capacity study excludes changing-media decode, audio and concurrent export.',
  fixtures: [],
  cases: [],
  rssSamplesBytes: [],
  failures: [],
};
let sampling = false;
const sampler = globalThis.setInterval(async () => {
  if (sampling) return;
  sampling = true;
  try {
    const { processInfo } = await cdp.send('SystemInfo.getProcessInfo');
    let bytes = 0;
    for (const { id } of processInfo) {
      const status = await readFile(`/proc/${id}/status`, 'utf8').catch(() => '');
      bytes += Number(status.match(/^VmRSS:\s+(\d+)/m)?.[1] ?? 0) * 1024;
    }
    report.rssSamplesBytes.push(bytes);
  } catch {
    /* Preserve completed samples when closing; other hosts may lack /proc. */
  } finally {
    sampling = false;
  }
}, 250);
const percentile = (values, p) => {
  const a = [...values].sort((x, y) => x - y);
  return a[Math.min(a.length - 1, Math.ceil(a.length * p) - 1)];
};
try {
  await mkdir(outputDirectory, { recursive: true });
  const page = await browser.newPage();
  page.on('console', (message) => {
    if (message.text().startsWith('M6 GPU ')) console.log(message.text());
  });
  await page.goto(`${baseURL}/qualification.html`);
  await page.evaluate(async () => {
    await import('/qualification/m6-webgl.ts');
    const input = globalThis.document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.setAttribute('data-m6-gpu-files', '');
    globalThis.document.body.append(input);
  });
  for (const [name, width, height] of [
    ['owned-720.mp4', 1280, 720],
    ['owned-720-portrait.mp4', 720, 1280],
    ['owned-1080.mp4', 1920, 1080],
    ['owned-1080-portrait.mp4', 1080, 1920],
  ]) {
    const sourcePath = join(mediaDirectory, name),
      source = await readFile(sourcePath);
    report.fixtures.push({
      name,
      width,
      height,
      bytes: source.length,
      sha256: createHash('sha256').update(source).digest('hex'),
    });
    // Actual browser File inputs avoid inflating memory with multi-MiB JavaScript literal arrays.
    await page
      .locator('[data-m6-gpu-files]')
      .setInputFiles([sourcePath, sourcePath, 'tests/fixtures/overlay-alpha.png']);
    const result = await page.evaluate(
      async ({ width, height, samples }) => {
        const files = Array.from(globalThis.document.querySelector('[data-m6-gpu-files]').files);
        const result = await globalThis.measureM6WebGL(files, width, height, samples);
        const base64 = (data) => {
          let binary = '';
          for (let i = 0; i < data.length; i += 32768)
            binary += String.fromCharCode(...data.subarray(i, i + 32768));
          return globalThis.btoa(binary);
        };
        const encoded = result.encoded;
        return {
          ...result,
          encoded: {
            ...encoded,
            file: undefined,
            fileBase64: base64(new Uint8Array(await encoded.file.arrayBuffer())),
            referenceFrames: encoded.referenceFrames.map(({ frame, pixels }) => ({
              frame,
              base64: base64(pixels),
            })),
          },
        };
      },
      { width, height, samples },
    );
    const summary = result.results.map(({ mode, times }) => {
      const totals = times.map((t) => t.totalMs);
      return {
        mode,
        medianMs: percentile(totals, 0.5),
        p95Ms: percentile(totals, 0.95),
        fps: (1000 * totals.length) / totals.reduce((a, b) => a + b, 0),
        submitMedianMs: percentile(
          times.map((t) => t.submitMs),
          0.5,
        ),
        completionMedianMs: percentile(
          times.map((t) => t.completedMs),
          0.5,
        ),
      };
    });
    const encodedPath = join(outputDirectory, `${width}x${height}.webm`);
    await writeFile(encodedPath, Buffer.from(result.encoded.fileBase64, 'base64'));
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
          encodedPath,
        ],
        { encoding: 'utf8' },
      ),
    );
    if (
      Number(probe.streams[0].nb_read_frames) !== 9 ||
      probe.streams[0].width !== width ||
      probe.streams[0].height !== height
    )
      throw new Error('Independent encoded output dimensions/frame count failed.');
    const exportPixels = [];
    for (const reference of result.encoded.referenceFrames) {
      const decoded = execFileSync(
        process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
        [
          '-v',
          'error',
          '-i',
          encodedPath,
          '-vf',
          `select=eq(n\\,${reference.frame})`,
          '-frames:v',
          '1',
          '-f',
          'rawvideo',
          '-pix_fmt',
          'rgba',
          '-threads',
          '1',
          'pipe:1',
        ],
        { maxBuffer: 16 * 1024 ** 2 },
      );
      const expected = Buffer.from(reference.base64, 'base64');
      if (decoded.length !== expected.length)
        throw new Error('Independent export raster size mismatch.');
      let sum = 0;
      for (let i = 0; i < expected.length; i += 4)
        for (let c = 0; c < 3; c++) sum += Math.abs(decoded[i + c] - expected[i + c]);
      const mean = sum / (width * height * 3);
      exportPixels.push({ frame: reference.frame, meanChannelError: mean });
      if (mean > 8)
        report.failures.push({
          width,
          height,
          gate: 'independentExportPixels',
          frame: reference.frame,
          mean,
        });
    }
    const throughputPass = summary.every((r) => r.fps > 28.5);
    const workerPingP95Ms = percentile(result.pings, 0.95);
    if (!throughputPass) report.failures.push({ width, height, gate: 'throughput' });
    if (workerPingP95Ms > 50)
      report.failures.push({ width, height, gate: 'workerResponsiveness', workerPingP95Ms });
    if (
      result.prepared.ledger.scratchBytes > 96 * 1024 ** 2 ||
      result.prepared.inputBytes > 128 * 1024 ** 2
    )
      report.failures.push({ width, height, gate: 'resourceLedger' });
    // Keep raw timings, references and failure status; encoded bytes remain outside Git.
    delete result.encoded.fileBase64;
    delete result.encoded.referenceFrames;
    report.cases.push({
      ...result,
      summary,
      workerPingP95Ms,
      heartbeatP95Ms: percentile(result.heartbeat, 0.95),
      throughputPass,
      independentExport: { probe, frames: exportPixels },
    });
    console.log(
      JSON.stringify({
        environment,
        width,
        height,
        summary,
        workerPingP95Ms,
        throughputPass,
        exportPixels,
      }),
    );
    await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  }
  report.outcome = report.failures.length ? 'FAIL_INITIAL_GATE' : 'PASS_INITIAL_GATE';
  process.exitCode = report.failures.length ? 1 : 0;
} catch (error) {
  report.outcome = 'FAIL_QUALIFICATION';
  report.error = String(error);
  process.exitCode = 1;
  console.error(String(error));
} finally {
  globalThis.clearInterval(sampler);
  await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  await browser.close();
}
