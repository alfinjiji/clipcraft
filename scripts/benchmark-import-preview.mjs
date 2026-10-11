import { chromium, expect } from '@playwright/test';
import { basename, resolve } from 'node:path';
import { writeFile } from 'node:fs/promises';
import { performance } from 'node:perf_hooks';
const playbackSeconds = Number(process.env.CLIPCRAFT_PLAYBACK_SECONDS ?? 3);
if (!Number.isFinite(playbackSeconds) || playbackSeconds < 1 || playbackSeconds > 3600)
  throw new Error('CLIPCRAFT_PLAYBACK_SECONDS must be between one second and one hour.');
const browser = await chromium.launch({
  channel: process.env.PLAYWRIGHT_CHANNEL || 'chrome',
  headless: process.env.CLIPCRAFT_HEADED !== '1',
});
const report = { browser: browser.version(), sources: [] };
const reportPath =
  process.env.CLIPCRAFT_PLAYBACK_REPORT ??
  'docs/implementation/MILESTONE_3_1_RESOLUTION_PERFORMANCE.json';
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
      (playbackSeconds) => {
        const d = JSON.parse(
          globalThis.document.querySelector('[data-testid="preview-diagnostics"]').textContent,
        );
        if (d.media.decoder) globalThis.clipcraftLastPlayingDecoder = d.media.decoder;
        return d.status !== 'playing' || d.masterTime >= playbackSeconds;
      },
      playbackSeconds,
      { timeout: (playbackSeconds + 30) * 1000 },
    );
    const after = await diag();
    const lastPlayingDecoder = await page.evaluate(
      () => globalThis.clipcraftLastPlayingDecoder ?? null,
    );
    if (after.status === 'playing')
      await page.getByRole('button', { name: 'Pause', exact: true }).click();
    report.sources.push({
      name,
      importMs,
      before,
      after,
      lastPlayingDecoder,
      revisionUnchanged: after.revision === before.revision,
      completedRequestedPlayback:
        after.revision === before.revision &&
        (after.status === 'ended' ||
          (after.status === 'playing' && after.masterTime >= playbackSeconds)),
      presentedFrames: after.renderedFrames - before.renderedFrames,
      sampledFps:
        (after.renderedFrames - before.renderedFrames) / Math.max(0.001, after.masterTime),
      measurement: `One source, up to ${playbackSeconds} seconds or natural end. Presentation counts include initial/end draws. Native decoding is full-resolution; application bitmaps are scaled. Any actual underrun or interruption is retained.`,
    });
    // Persist completed cases before moving on; later interruption must not lose evidence.
    await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
    await page.close();
  }
  await writeFile(reportPath, JSON.stringify(report, null, 2) + '\n');
  console.log(
    JSON.stringify(
      report.sources.map((source) => ({
        name: source.name,
        fps: source.sampledFps,
        status: source.after.status,
        underruns: source.after.underruns,
        drops: source.after.droppedFrames,
        peakCachedVideoBytes: source.lastPlayingDecoder?.peakCachedVideoBytes,
        completedRequestedPlayback: source.completedRequestedPlayback,
      })),
      null,
      2,
    ),
  );
} finally {
  await browser.close();
}
