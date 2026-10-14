import { chromium } from '@playwright/test';
import { readFile, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { join } from 'node:path';
import os from 'node:os';

const baseURL = process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:5273';
const sourceDirectory = process.env.CLIPCRAFT_M6_MEDIA ?? '/tmp/clipcraft-m6-media';
const reportPath = process.env.CLIPCRAFT_M6_REPORT ?? '/tmp/clipcraft-m6-feasibility.json';
const samples = Number(process.env.CLIPCRAFT_M6_SAMPLES ?? 40);
const browser = await chromium.launch();
const cdp = await browser.newBrowserCDPSession();
const gpu = await cdp.send('SystemInfo.getInfo');
const report = {
  date: new Date().toISOString(),
  browser: browser.version(),
  headed: false,
  cpu: os.cpus()[0]?.model,
  logicalCpus: os.cpus().length,
  memoryGiB: os.totalmem() / 1024 ** 3,
  cpuQuota: (await readFile('/sys/fs/cgroup/cpu.max', 'utf8')).trim(),
  gpu: { devices: gpu.gpu.devices, renderer: gpu.gpu.auxAttributes?.glRenderer },
  description:
    'Optimistic necessary throughput gate: original-resolution inputs decoded once, canonical fixed-frame scenes, no repeated decode, audio, export, or source bitmap transfer cost. Five warmup frames then measured serial worker frames; presentation <=960 axis. This is not actual playback/drop/sync qualification.',
  target: {
    fps: 30,
    minimumSustainedFpsForUnder5PercentDrops: 28.5,
    scratchMiB: 96,
    inputMiB: 128,
  },
  fixtures: [],
  cases: [],
  rssSamplesBytes: [],
  gates: [],
};
let sampling = false;
const sampler = globalThis.setInterval(async () => {
  if (sampling) return;
  sampling = true;
  try {
    const { processInfo } = await cdp.send('SystemInfo.getProcessInfo');
    let sum = 0;
    for (const { id } of processInfo) {
      try {
        const status = await readFile(`/proc/${id}/status`, 'utf8');
        sum += Number(status.match(/^VmRSS:\s+(\d+)/m)?.[1] ?? 0) * 1024;
      } catch {
        /* A process may exit between samples. */
      }
    }
    report.rssSamplesBytes.push(sum);
  } catch {
    /* Preserve already sampled values if the browser is closing. */
  } finally {
    sampling = false;
  }
}, 250);
const percentile = (values, p) => {
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.min(sorted.length - 1, Math.ceil(sorted.length * p) - 1)];
};
try {
  const page = await browser.newPage();
  await page.goto(`${baseURL}/qualification.html`);
  await page.evaluate(async () => {
    await import('/qualification/m6-feasibility.ts');
  });
  for (const [name, width, height] of [
    ['owned-720.mp4', 1280, 720],
    ['owned-720-portrait.mp4', 720, 1280],
    ['owned-1080.mp4', 1920, 1080],
    ['owned-1080-portrait.mp4', 1080, 1920],
  ]) {
    const video = await readFile(join(sourceDirectory, name));
    const image = await readFile('tests/fixtures/overlay-alpha.png');
    report.fixtures.push({
      name,
      width,
      height,
      bytes: video.length,
      sha256: createHash('sha256').update(video).digest('hex'),
    });
    const sources = [
      { name: 'source-A.mp4', bytes: [...video] },
      { name: 'source-B.mp4', bytes: [...video] },
      { name: 'overlay-alpha.png', bytes: [...image] },
    ];
    const result = await page.evaluate(
      async ({ sources, width, height, samples }) =>
        globalThis.measureM6Cpu(sources, width, height, samples),
      { sources, width, height, samples },
    );
    const summary = result.results.map(({ mode, times }) => {
      const totals = times.map((t) => t.totalMs);
      const fps = (1000 * totals.length) / totals.reduce((a, b) => a + b, 0);
      return {
        mode,
        medianMs: percentile(totals, 0.5),
        p95Ms: percentile(totals, 0.95),
        fps,
        pixelMedianMs: percentile(
          times.map((t) => t.pixelMs),
          0.5,
        ),
        workerMedianMs: percentile(
          times.map((t) => t.workerMs),
          0.5,
        ),
        rasterMedianMs: percentile(
          times.map((t) => t.rasterMs),
          0.5,
        ),
        optimisticMinimumDropPercent: Math.max(0, ((30 - fps) / 30) * 100),
      };
    });
    const throughputPass = summary.every((r) => r.fps > 28.5);
    const memoryPass =
      result.prepared.scratchWorstCaseBytes <= 96 * 1024 ** 2 &&
      result.prepared.inputBytes <= 128 * 1024 ** 2;
    report.cases.push({
      ...result,
      summary,
      heartbeatP95Ms: percentile(result.heartbeatDelays, 0.95),
      throughputPass,
      memoryPass,
    });
    report.gates.push({ width, height, throughputPass, memoryPass });
    console.log(JSON.stringify({ width, height, summary, throughputPass, memoryPass }));
    await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  }
  report.outcome = report.gates.every((g) => g.throughputPass && g.memoryPass)
    ? 'PASS_INITIAL_GATE'
    : 'FAIL_INITIAL_GATE';
  // No full feature implementation or complete qualification follows a failed necessary gate.
  process.exitCode = report.outcome === 'PASS_INITIAL_GATE' ? 0 : 1;
} catch (error) {
  report.error = String(error);
  report.outcome = 'HARNESS_ERROR';
  process.exitCode = 1;
  console.error(String(error));
} finally {
  globalThis.clearInterval(sampler);
  await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  await browser.close();
}
