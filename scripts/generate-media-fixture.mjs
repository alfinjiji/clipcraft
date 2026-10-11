import { chromium } from '@playwright/test';
import { mkdir, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
import { Buffer } from 'node:buffer';
const baseUrl = process.env.CLIPCRAFT_BASE_URL ?? 'http://127.0.0.1:4173';
const browser = await chromium.launch({
  ...(process.env.PLAYWRIGHT_CHANNEL ? { channel: process.env.PLAYWRIGHT_CHANNEL } : {}),
});
try {
  const page = await browser.newPage();
  await page.goto(new URL('/qualification.html', baseUrl).href);
  const encoded = await page.evaluate(async () => {
    // This URL is a Vite-served qualification module, not a production editor import.
    const path = '/qualification/fixture.ts';
    const { generateFixture } = await import(path);
    return Array.from(new Uint8Array(await (await generateFixture()).arrayBuffer()));
  });
  const bytes = Buffer.from(encoded);
  await mkdir('tests/fixtures', { recursive: true });
  await writeFile('tests/fixtures/blue-vp8.webm', bytes);
  const metadata = {
    file: 'blue-vp8.webm',
    width: 160,
    height: 90,
    fps: 10,
    frames: 10,
    durationSeconds: 1,
    codec: 'vp8',
    audio: false,
    color: '#3366cc',
    bytes: bytes.length,
    sha256: createHash('sha256').update(bytes).digest('hex'),
    generatorBrowser: browser.version(),
    source: 'Original synthetic Canvas pixels; no external media',
    license: 'CC0-1.0',
  };
  await writeFile('tests/fixtures/blue-vp8.json', JSON.stringify(metadata, null, 2) + '\n');
  console.log(metadata);
} finally {
  await browser.close();
}
