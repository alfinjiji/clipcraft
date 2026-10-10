import { chromium, expect } from '@playwright/test';
import { basename, resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { performance } from 'node:perf_hooks';
const browser = await chromium.launch({
  channel: process.env.PLAYWRIGHT_CHANNEL || 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
});
const report = { browser: browser.version(), sources: [] };
try {
  for (const path of process.argv.slice(2)) {
    const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
    await page.goto(process.env.CLIPCRAFT_BASE_URL || 'http://127.0.0.1:4374');
    const name = basename(path),
      start = performance.now();
    await page.getByLabel('Choose media file').setInputFiles(resolve(path));
    await expect(page.getByRole('button', { name: `Add ${name} at playhead` })).toBeVisible({
      timeout: 60000,
    });
    const importMs = performance.now() - start;
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    const diag = async () =>
      JSON.parse(await page.getByTestId('preview-diagnostics').textContent());
    const before = await diag();
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    // Record actual playing time or a visible underrun/end; never manufacture successful FPS.
    await page.waitForFunction(
      () => {
        const d = JSON.parse(
          globalThis.document.querySelector('[data-testid="preview-diagnostics"]').textContent,
        );
        return d.status !== 'playing' || d.masterTime >= 3;
      },
      null,
      { timeout: 30000 },
    );
    const after = await diag();
    if (after.status === 'playing')
      await page.getByRole('button', { name: 'Pause', exact: true }).click();
    report.sources.push({
      name,
      importMs,
      before,
      after,
      presentedFrames: after.renderedFrames - before.renderedFrames,
      sampledFps:
        (after.renderedFrames - before.renderedFrames) / Math.max(0.001, after.masterTime),
      measurement:
        'One source, at most three seconds. Native decoding is full-resolution; application bitmaps are scaled. Any actual underrun is retained in diagnostics.',
    });
    await page.close();
  }
  await writeFile(
    'docs/implementation/MILESTONE_3_1_RESOLUTION_PERFORMANCE.json',
    JSON.stringify(report, null, 2) + '\n',
  );
  console.log(
    JSON.stringify(
      report.sources.map((source) => ({
        name: source.name,
        fps: source.sampledFps,
        status: source.after.status,
        underruns: source.after.underruns,
        drops: source.after.droppedFrames,
        peakCachedVideoBytes: source.after.media.decoder?.peakCachedVideoBytes,
      })),
      null,
      2,
    ),
  );
} finally {
  await browser.close();
}
