import { chromium } from '@playwright/test';
import { writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { Buffer } from 'node:buffer';
const browser = await chromium.launch({ channel: process.env.PLAYWRIGHT_CHANNEL ?? 'chrome' });
try {
  const page = await browser.newPage();
  await page.goto('http://127.0.0.1:4173/qualification.html');
  const results = [];
  for (const [name, args] of [
    ['av-vp8-opus.webm', ['vp8', true, false]],
    ['colors-avc.mp4', ['avc', false, false]],
    ['colors-vfr.webm', ['vp8', false, true]],
    ['colors-vfr.mp4', ['avc', false, true]],
    ['mono-44100.wav', [1, 44100]],
    ['stereo-48000.wav', [2, 48000]],
  ]) {
    const result = await page.evaluate(
      async ({ name, args }) => {
        const path = '/qualification/preview-fixtures.ts';
        const lab = await import(path);
        const start = globalThis.performance.now();
        const blob = name.endsWith('.wav')
          ? lab.waveFixture(...args)
          : await lab.previewFixture(...args);
        const report = await lab.qualify(blob);
        return {
          bytes: Array.from(new Uint8Array(await blob.arrayBuffer())),
          report,
          elapsedMs: globalThis.performance.now() - start,
        };
      },
      { name, args },
    );
    const bytes = Buffer.from(result.bytes);
    await writeFile(`tests/fixtures/${name}`, bytes);
    results.push({
      name,
      bytes: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
      report: result.report,
      elapsedMs: result.elapsedMs,
    });
    console.log(
      name,
      result.report.video?.codec,
      result.report.audio?.codec,
      result.elapsedMs.toFixed(1),
    );
  }
  await writeFile(
    'docs/implementation/MILESTONE_3_QUALIFICATION.json',
    JSON.stringify(
      {
        browser: browser.version(),
        platform: process.platform,
        source: 'Original synthetic Canvas/PCM; CC0-1.0',
        results,
      },
      null,
      2,
    ) + '\n',
  );
} finally {
  await browser.close();
}
