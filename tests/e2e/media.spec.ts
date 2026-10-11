import { test, expect } from '@playwright/test';
import { resolve } from 'node:path';
const fixture = resolve('tests/fixtures/blue-vp8.webm');

test('real VP8 fixture decodes in a worker, displays pixels, and releases resources', async ({
  page,
}) => {
  await page.goto('/qualification.html');
  const hasDecoder = await page.evaluate(() => typeof VideoDecoder !== 'undefined');
  test.skip(
    !hasDecoder,
    'This browser lacks WebCodecs VideoDecoder; decode profile remains unqualified.',
  );
  await page.getByLabel('Choose qualification video').setInputFiles(fixture);
  await expect(page.locator('#status')).toContainText('resources released');
  const report = JSON.parse(await page.locator('#report').innerText()) as Record<string, unknown>;
  expect(report).toMatchObject({
    width: 160,
    height: 90,
    durationSeconds: 1,
    codec: 'vp8',
    frameTimestampSeconds: 0,
    decoderSupported: true,
    frameClosed: true,
    inputDisposed: true,
    bitmapClosed: true,
    workerTerminated: true,
  });
  const pixel = await page
    .locator('canvas')
    .evaluate((canvas: HTMLCanvasElement) =>
      Array.from(canvas.getContext('2d')!.getImageData(80, 40, 1, 1).data),
    );
  for (const [index, expected] of [51, 102, 204].entries())
    expect(Math.abs((pixel[index] ?? -255) - expected)).toBeLessThan(8);
  await page.getByRole('button', { name: 'Clear frame' }).click();
  await expect(page.locator('#report')).toBeEmpty();
  const alpha = await page
    .locator('canvas')
    .evaluate(
      (canvas: HTMLCanvasElement) => canvas.getContext('2d')!.getImageData(80, 40, 1, 1).data[3],
    );
  expect(alpha).toBe(0);
});

test('corrupt media fails without displaying a decoded success', async ({ page }) => {
  await page.goto('/qualification.html');
  await page.getByLabel('Choose qualification video').setInputFiles({
    name: 'broken.webm',
    mimeType: 'video/webm',
    buffer: Buffer.from('not a video'),
  });
  await expect(page.getByRole('button', { name: 'Generate VP8 test fixture' })).toBeEnabled();
  await expect(page.locator('#status')).not.toContainText('Reading metadata');
  await expect(page.locator('#status')).not.toContainText('resources released');
  await expect(page.locator('#report')).toBeEmpty();
});

test('fixture encoder performs a real video-only encode/mux/decode roundtrip', async ({ page }) => {
  await page.goto('/qualification.html');
  await page.getByRole('button', { name: 'Generate VP8 test fixture' }).click();
  await expect(page.locator('#status')).toContainText('resources released');
  await expect(page.getByRole('link', { name: 'Download generated fixture' })).toBeVisible();
  const report = JSON.parse(await page.locator('#report').innerText()) as Record<string, unknown>;
  expect(report.width).toBe(160);
  expect(report.durationSeconds).toBe(1);
  const native = await page
    .getByRole('link', { name: 'Download generated fixture' })
    .evaluate(async (link: HTMLAnchorElement) => {
      const video = document.createElement('video');
      video.muted = true;
      video.src = link.href;
      document.body.append(video);
      try {
        await new Promise<void>((resolve, reject) => {
          video.onloadeddata = () => resolve();
          video.onerror = () =>
            reject(new Error('Native browser could not decode generated WebM.'));
          video.load();
        });
        await video.play();
        await new Promise<void>((resolve) => video.requestVideoFrameCallback(() => resolve()));
        video.pause();
        const canvas = document.createElement('canvas');
        canvas.width = 160;
        canvas.height = 90;
        const context = canvas.getContext('2d');
        if (!context) throw new Error('No native verification canvas.');
        context.drawImage(video, 0, 0);
        return {
          width: video.videoWidth,
          height: video.videoHeight,
          duration: video.duration,
          pixel: Array.from(context.getImageData(80, 40, 1, 1).data),
        };
      } finally {
        video.pause();
        video.removeAttribute('src');
        video.load();
        video.remove();
      }
    });
  expect(native).toMatchObject({ width: 160, height: 90, duration: 1 });
  expect(Math.abs((native.pixel[2] ?? -255) - 204)).toBeLessThan(8);
});

test('H.264 video-only profile is exercised or reported unsupported', async ({ page }) => {
  await page.goto('/qualification.html');
  await page.getByRole('button', { name: 'Try H.264 test fixture' }).click();
  await expect(page.getByRole('button', { name: 'Try H.264 test fixture' })).toBeEnabled({
    timeout: 20_000,
  });
  const message = await page.locator('#status').innerText();
  test.skip(message.includes('unavailable'), `Actual H.264 qualification unavailable: ${message}`);
  await expect(page.locator('#status')).toContainText('resources released');
  const report = JSON.parse(await page.locator('#report').innerText()) as Record<string, unknown>;
  expect(report.mime).toMatch(/^video\/mp4/);
  expect(report.width).toBe(160);
});

test('oversized fixture is rejected with a byte-budget explanation', async ({ page }) => {
  await page.goto('/qualification.html');
  await page.getByLabel('Choose qualification video').setInputFiles({
    name: 'oversized.webm',
    mimeType: 'video/webm',
    buffer: Buffer.alloc(10 * 1024 * 1024 + 1),
  });
  await expect(page.locator('#status')).toContainText('no larger than 10 MiB');
  await expect(page.locator('#report')).toBeEmpty();
});

test('cancel terminates a deliberately stalled test worker and allows real retry', async ({
  page,
}) => {
  // Explicit test double for the cancellation branch; other tests exercise actual decoding.
  await page.route('**/*decode.worker*', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: 'setInterval(() => {}, 1000);' }),
  );
  await page.goto('/qualification.html');
  await page.getByLabel('Choose qualification video').setInputFiles(fixture);
  await expect(page.getByRole('button', { name: 'Cancel qualification' })).toBeEnabled();
  await page.getByRole('button', { name: 'Cancel qualification' }).click();
  await expect(page.locator('#status')).toContainText('cancelled');
  await expect(page.locator('#report')).toBeEmpty();
  await page.unroute('**/*decode.worker*');
  await page.getByLabel('Choose qualification video').setInputFiles(fixture);
  await expect(page.locator('#status')).toContainText('resources released');
});
