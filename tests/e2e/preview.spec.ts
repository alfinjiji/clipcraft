import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { resolve } from 'node:path';
import { readFile } from 'node:fs/promises';
import type { Project } from '@clipcraft/project-schema';
import type { PlaybackController } from '@clipcraft/rendering';
declare global {
  interface Window {
    clipcraftTestAudio: AudioContext | null;
    clipcraftVideoStalls: number;
    clipcraftHoldPreviewResize: boolean;
    clipcraftReleasePreviewResize: (() => void) | null;
  }
}
async function importClip(page: Page, name: string) {
  await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
  await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
}
async function delayVideoRequests(page: Page, stallRequest: number | null = null) {
  // Explicit FIFO latency injection; production worker decoding/pixels/PCM remain real.
  await page.addInitScript((stallRequest) => {
    window.clipcraftVideoStalls = 0;
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      private queue = Promise.resolve();
      private videoRequests = 0;
      postMessage(message: unknown, options?: Transferable[] | StructuredSerializeOptions) {
        const video =
          message && typeof message === 'object' && 'kind' in message && message.kind === 'video';
        const stall = video && ++this.videoRequests === stallRequest;
        if (stall) window.clipcraftVideoStalls++;
        this.queue = this.queue.then(async () => {
          if (video) await new Promise((resolve) => setTimeout(resolve, stall ? 1200 : 80));
          if (Array.isArray(options)) super.postMessage(message, options);
          else super.postMessage(message, options);
        });
      }
    };
  }, stallRequest);
}
async function setup(page: Page, name = 'av-vp8-opus.webm') {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  await importClip(page, name);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
}
async function seek(page: Page, frame: number) {
  await page.getByLabel('Seek frame').fill(String(frame));
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', String(frame));
}
async function pixel(page: Page, x = 0.5, y = 0.5) {
  return page
    .locator('.preview-frame canvas')
    .evaluate(
      (canvas: HTMLCanvasElement, [x, y]) =>
        Array.from(
          canvas
            .getContext('2d')!
            .getImageData(Math.floor(canvas.width * x!), Math.floor(canvas.height * y!), 1, 1).data,
        ),
      [x, y],
    );
}
async function diagnostics(page: Page) {
  return JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!) as ReturnType<
    PlaybackController['diagnostics']
  >;
}
async function documentOf(page: Page): Promise<Project> {
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const r = indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    const id = sessionStorage.getItem('clipcraft-active-project')!;
    const current = await new Promise<string>((resolve) => {
      const r = db.transaction('projects').objectStore('projects').get(id);
      r.onsuccess = () => resolve(r.result.current);
    });
    db.close();
    return JSON.parse(current);
  });
}
async function property(page: Page, label: string, value: string) {
  const input = page.getByLabel(label, { exact: true });
  await input.fill(value);
  await input.press('Tab');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
}
test('real linked A/V seeks, steps, plays, pauses, resumes and ends without document edits', async ({
  page,
}) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await setup(page);
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await seek(page, 30);
  expect((await pixel(page))[1]).toBeGreaterThan(190);
  await page.getByRole('button', { name: 'Previous frame' }).click();
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '29');
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await page.getByRole('button', { name: 'Next frame' }).click();
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '30');
  const before = await documentOf(page);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await expect
    .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
    .toBeGreaterThan(40);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  const paused = await page.getByLabel('Seek frame').inputValue();
  expect((await diagnostics(page)).sources).toBe(0);
  await page.waitForTimeout(100);
  expect(await page.getByLabel('Seek frame').inputValue()).toBe(paused);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
    timeout: 10000,
  });
  await expect(page.getByLabel('Seek frame')).toHaveValue('90');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '90');
  expect((await pixel(page)).slice(0, 3)).toEqual([0, 0, 0]);
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '0');
  const stats = await diagnostics(page);
  expect(stats.media.pending).toBe(0);
  expect(stats.media.decoder!.openedSamples).toBe(stats.media.decoder!.closedSamples);
  expect(stats.bitmapsOpened).toBe(stats.bitmapsClosed);
  expect(stats.bitmapsHeld).toBe(0);
  expect(stats.compositionsOpened).toBe(stats.compositionsClosed);
  expect(stats.compositionsHeld).toBe(0);
  expect(stats.peakCompositionsHeld).toBeLessThanOrEqual(6);
  expect(stats.peakBitmapsHeld).toBeLessThanOrEqual(2);
  expect(await documentOf(page)).toEqual(before);
  expect(errors).toEqual([]);
});
test('H.264 variable-rate MP4 uses presentation intervals and ambiguous WebM duration is rejected', async ({
  page,
}) => {
  await setup(page, 'colors-vfr.mp4');
  await seek(page, 27);
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  // At .9 s the .75 s frame is index 6, not frame 27 from an invented source FPS.
  expect((await pixel(page, 67 / 160, 79 / 90))[0]).toBeGreaterThan(230);
  await seek(page, 30);
  expect((await pixel(page))[1]).toBeGreaterThan(190);
  await seek(page, 60);
  expect((await pixel(page))[2]).toBeGreaterThan(210);
  const before = await documentOf(page);
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/colors-vfr.webm'));
  await expect(page.getByRole('alert')).toContainText('ambiguous frame duration');
  expect(await documentOf(page)).toEqual(before);
});
test('two real layers honor trim mapping, opacity, scale, position, crop, order and persisted output aspect', async ({
  page,
}) => {
  test.setTimeout(60_000); // Two real imports and many persisted property/layer changes.
  await setup(page, 'colors-avc.mp4');
  await seek(page, 1);
  const exactCfrMarker = await pixel(page, 17 / 320, 169 / 180);
  expect(Math.min(...exactCfrMarker.slice(0, 3))).toBeGreaterThan(220);
  await seek(page, 0);
  await importClip(page, 'av-vp8-opus.webm');
  await page.getByRole('button', { name: 'Select av-vp8-opus.webm video clip' }).click();
  await property(page, 'Trim start to frame', '30');
  await property(page, 'Clip start frame', '0');
  await seek(page, 0);
  expect((await pixel(page))[1]).toBeGreaterThan(190);
  await page.getByRole('button', { name: 'Lower Video 2' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await page.getByRole('button', { name: 'Raise Video 2' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page))[1]).toBeGreaterThan(190);
  await page.getByRole('button', { name: 'Hide Video 2' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await page.getByRole('button', { name: 'Show Video 2' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await property(page, 'Opacity', '0.5');
  const blend = await pixel(page);
  expect(blend[0]).toBeGreaterThan(120);
  expect(blend[0]).toBeLessThan(155);
  expect(blend[1]).toBeGreaterThan(115);
  await property(page, 'Opacity', '1');
  await property(page, 'Scale X', '0.5');
  await property(page, 'Scale Y', '0.5');
  expect((await pixel(page, 0.1, 0.1))[0]).toBeGreaterThan(210);
  await property(page, 'Position X', '600');
  expect((await pixel(page, 0.3, 0.5))[0]).toBeGreaterThan(210);
  expect((await pixel(page, 0.8, 0.5))[1]).toBeGreaterThan(190);
  await property(page, 'Position X', '0');
  await property(page, 'Crop left', '0.25');
  await page.getByLabel('Preview aspect ratio').selectOption('9:16');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page, 0.5, 0.05)).slice(0, 3)).toEqual([0, 0, 0]);
  const project = await documentOf(page);
  expect(project.sequences[0]!.width).toBe(1080);
  expect(project.sequences[0]!.height).toBe(1920);
  await page.reload();
  await expect(page.getByLabel('Preview aspect ratio')).toHaveValue('9:16');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page))[1]).toBeGreaterThan(190);
});
for (const name of ['mono-44100.wav', 'stereo-48000.wav', 'av-vp8-opus.webm']) {
  test(`real ${name} PCM maps channels, resamples, mixes, mutes and schedules through Web Audio`, async ({
    page,
  }) => {
    const bytes = Array.from(await readFile(resolve('tests/fixtures', name)));
    await page.goto('/qualification.html');
    const result = await page.evaluate(
      ({ bytes, name }) => window.clipcraftMediaLab.verifyPcm(bytes, name),
      { bytes, name },
    );
    expect(result.outputRate).toBe(48000);
    expect(Math.abs(result.onsetOffsetMs)).toBeLessThan(1000 / 30);
    expect(result.peak).toBeGreaterThan(0.08);
    expect(result.mutedPeak).toBe(0);
    expect(result.clippedSamples).toBeGreaterThan(0);
    expect(result.mixedPeak).toBe(1);
    expect(result.chunkParityError).toBeLessThan(0.00001);
    expect(result.gainError).toBeLessThan(0.000001);
    expect(result.webAudioError).toBe(0);
    if (name.startsWith('mono')) expect(result.stereoDifference).toBe(0);
    else expect(result.stereoDifference).toBeGreaterThan(0.05);
    expect(result.stats.openedSamples).toBe(result.stats.closedSamples);
    expect(result.stats.openedInputs).toBe(result.stats.disposedInputs);
    expect(result.stats.inputs).toBe(0);
  });
}
test('native video/audio decoders close after repeated real retrievals and explicit disposal', async ({
  page,
}) => {
  const bytes = Array.from(await readFile(resolve('tests/fixtures/av-vp8-opus.webm')));
  await page.goto('/qualification.html');
  const result = await page.evaluate(
    (bytes) => window.clipcraftMediaLab.verifyResources(bytes, 'av-vp8-opus.webm'),
    bytes,
  );
  expect(result.videoOpened).toBeGreaterThan(0);
  expect(result.audioOpened).toBeGreaterThan(0);
  expect(result.videoOpened).toBe(result.videoClosed);
  expect(result.audioOpened).toBe(result.audioClosed);
  expect(result.stats.inputs).toBe(0);
  expect(result.stats.activeOperations).toBe(0);
  expect(result.stats.openedSamples).toBe(result.stats.closedSamples);
  expect(result.stats.cacheBitmapsOpened).toBe(result.stats.cacheBitmapsClosed);
  expect(result.stats.cachedVideoBytes).toBe(0);
});
test('forward playback decodes each owned frame accurately with one native decoder and two overlapping source positions', async ({
  page,
}) => {
  test.setTimeout(60000);
  const bytes = Array.from(await readFile(resolve('tests/fixtures/av-h264-aac.mp4')));
  await page.goto('/qualification.html');
  const result = await page.evaluate(
    (bytes) => window.clipcraftMediaLab.verifyForwardVideo(bytes, 'av-h264-aac.mp4'),
    bytes,
  );
  expect(result.frames).toHaveLength(94);
  expect(result.twinFrames).toHaveLength(60);
  expect(result.jumpFrames).toHaveLength(3);
  for (const { frame, field, marker } of [
    ...result.frames,
    ...result.twinFrames,
    ...result.jumpFrames,
  ]) {
    const dominant = Math.floor(frame / 30);
    expect(field[dominant]).toBeGreaterThan(150);
    expect(field[(dominant + 1) % 3]).toBeLessThan(100);
    for (const channel of marker.slice(0, 3)) expect(channel).toBeGreaterThan(190);
  }
  expect(result.forwardNativeStarts).toBe(1);
  expect(result.withinGopStarts).toBe(1);
  expect(result.nearerKeyStarts).toBe(2);
  expect(result.twinStarts).toBe(2);
  expect(result.forwardStats.videoCursors).toBeLessThanOrEqual(2);
  expect(result.videoOpened).toBe(result.videoClosed);
  expect(result.stats.videoCursors).toBe(0);
  expect(result.stats.videoCursorStarts).toBe(result.stats.videoCursorCloses);
  expect(result.stats.openedSamples).toBe(result.stats.closedSamples);
  expect(result.stats.cacheBitmapsOpened).toBe(result.stats.cacheBitmapsClosed);
});
test('slow real video requests recover presentation instead of chasing expired frames', async ({
  page,
}) => {
  await delayVideoRequests(page);
  await setup(page, 'av-h264-aac.mp4');
  const before = await diagnostics(page);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('loading');
  await page.setViewportSize({ width: 1280, height: 800 });
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await page.waitForFunction(() => {
    const d = JSON.parse(
      document.querySelector('[data-testid="preview-diagnostics"]')!.textContent!,
    );
    return d.masterTime >= 2 || d.status !== 'playing';
  });
  const during = await diagnostics(page);
  expect(during.status).toBe('playing');
  expect(during.renderedFrames - before.renderedFrames).toBeGreaterThan(10);
  expect(during.maxFrameHoldPastIntervalMs).toBeLessThan(1000);
  expect(during.maxAvOffsetMs).toBeLessThan(40);
  expect(during.underruns).toBe(0);
  expect(during.peakCompositionsHeld).toBeLessThanOrEqual(6);
  expect(during.revision).toBe(before.revision);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  const pausedTime = (await diagnostics(page)).masterTime;
  expect(pausedTime).toBeGreaterThanOrEqual(2);
  expect(pausedTime).toBeLessThan(3);
  await expect.poll(async () => (await diagnostics(page)).bitmapsHeld).toBe(0);
  expect((await diagnostics(page)).masterTime).toBe(pausedTime);
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '0');
  expect((await pixel(page))[0]).toBeGreaterThan(150);
  const stopped = await diagnostics(page);
  expect(stopped.sources).toBe(0);
  expect(stopped.compositionsHeld).toBe(0);
  expect(stopped.masterTime).toBe(0);
  expect(stopped.bufferedAudioSeconds).toBe(0);
});
test('bounded audio headroom survives a transient video FIFO stall with real PCM', async ({
  page,
}) => {
  await delayVideoRequests(page, 12);
  await setup(page, 'av-h264-aac.mp4');
  // Continue past the stalled three-second source into another real clip. This checks
  // ongoing audio refill/recovery, rather than only the initially buffered source tail.
  await seek(page, 90);
  await page.getByRole('button', { name: 'Add av-h264-aac.mp4 at playhead' }).click();
  await seek(page, 0);
  const before = await diagnostics(page);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
    timeout: 10000,
  });
  expect(await page.evaluate(() => window.clipcraftVideoStalls)).toBe(1);
  const ended = await diagnostics(page);
  expect(ended.underruns).toBe(0);
  expect(ended.renderedFrames - before.renderedFrames).toBeGreaterThan(15);
  expect(ended.masterTime).toBe(6);
  expect(ended.maxAvOffsetMs).toBeLessThan(40);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '180');
  expect((await pixel(page)).slice(0, 3)).toEqual([0, 0, 0]);
  expect(ended.revision).toBe(before.revision);
  expect(ended.sources).toBe(0);
  expect(ended.peakCompositionsHeld).toBeLessThanOrEqual(6);
  expect(ended.media.workers).toBe(0);
  expect(ended.bufferedAudioSeconds).toBe(0);
  await seek(page, 179);
  expect((await pixel(page))[2]).toBeGreaterThan(150);
});
test('a frame expiring during Canvas acquisition is dropped before presentation', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const getContext = HTMLCanvasElement.prototype.getContext;
    let injected = false;
    Object.defineProperty(HTMLCanvasElement.prototype, 'getContext', {
      value: function (this: HTMLCanvasElement, ...args: Parameters<typeof getContext>) {
        const context = getContext.apply(this, args);
        if (
          !injected &&
          this.matches('.preview-frame canvas') &&
          this.dataset.playing === 'true' &&
          Number(this.dataset.frame) >= 5
        ) {
          injected = true;
          this.dataset.timingStall = 'injected';
          // A finite synchronous Canvas/subscriber cost, not a playback sleep or retry.
          // The real audio rendering thread keeps advancing during this main-thread work.
          const until = performance.now() + 50;
          while (performance.now() < until) {
            /* explicit scheduling fault injection */
          }
        }
        return context;
      },
    });
  });
  await setup(page, 'av-h264-aac.mp4');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('ended', {
    timeout: 10000,
  });
  const ended = await diagnostics(page);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
    'data-timing-stall',
    'injected',
  );
  expect(ended.maxAvOffsetMs).toBeLessThan(40);
  expect(ended.underruns).toBe(0);
  expect(ended.renderedFrames).toBeGreaterThan(15);
  expect(ended.media.workers).toBe(0);
  expect(ended.compositionsOpened).toBe(ended.compositionsClosed);
  expect(ended.expiredCompositions).toBeGreaterThan(0);
  await seek(page, 89);
  expect((await pixel(page))[2]).toBeGreaterThan(150);
});
test('oversized container dimensions reject before any native video decoder opens', async ({
  page,
}) => {
  const bytes = await readFile(resolve('tests/fixtures/av-vp8-opus.webm'));
  // Preserve EBML field length but change PixelWidth from 320 to 8192.
  // This is a deliberate malformed-metadata case, not a supported media fixture.
  const widthField = bytes.indexOf(Buffer.from([0xb0, 0x82, 0x01, 0x40]));
  expect(widthField).toBeGreaterThan(0);
  bytes[widthField + 2] = 0x20;
  bytes[widthField + 3] = 0x00;
  await page.goto('/qualification.html');
  const result = await page.evaluate(
    (bytes) => window.clipcraftMediaLab.verifyImportBudget(bytes),
    Array.from(bytes),
  );
  expect(result.error).toContain('4K pixel budget');
  expect(result.decodersOpened).toBe(0);
});

test('latest seek cancels stalled work; a decoder failure clears stale content and real retry succeeds', async ({
  page,
}) => {
  await setup(page);
  // Deliberately stalled test worker only exercises cancellation; retry uses the emitted real decoder.
  await page.route('**/*preview.worker*', (route) =>
    route.fulfill({ contentType: 'text/javascript', body: 'self.onmessage = () => {};' }),
  );
  await page.getByLabel('Seek frame').fill('30');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('loading');
  await page.unroute('**/*preview.worker*');
  await seek(page, 60);
  expect((await pixel(page))[2]).toBeGreaterThan(210);
  await page.waitForTimeout(150);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '60');
  await page.route('**/*preview.worker*', (route) =>
    route.fulfill({
      contentType: 'text/javascript',
      body: `self.onmessage = ({ data: r }) => self.postMessage({ version: 1, id: r.id, generation: r.generation, revision: r.revision, ok: false, error: 'Injected decoder failure. Relink or retry.' });`,
    }),
  );
  await page.getByLabel('Seek frame').fill('30');
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'Injected decoder failure',
  );
  await expect(page.locator('.preview-frame canvas')).not.toHaveAttribute('data-frame');
  expect((await diagnostics(page)).sources).toBe(0);
  expect((await diagnostics(page)).media.pending).toBe(0);
  await page.unroute('**/*preview.worker*');
  await seek(page, 31);
  expect((await pixel(page))[1]).toBeGreaterThan(190);
});
test('missing media blocks actual preview with relink feedback and restores the same edits', async ({
  page,
}) => {
  await setup(page);
  const before = await documentOf(page);
  await page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const r = indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    await new Promise<void>((resolve) => {
      const tx = db.transaction('bindings', 'readwrite');
      tx.objectStore('bindings').clear();
      tx.oncomplete = () => resolve();
    });
    db.close();
  });
  await page.reload();
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'Relink the original',
  );
  await expect(page.getByTestId('timeline-clip')).toHaveCount(2);
  expect(await documentOf(page)).toEqual(before);
  await page
    .getByLabel('Relink av-vp8-opus.webm')
    .setInputFiles(resolve('tests/fixtures/av-vp8-opus.webm'));
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  expect(await documentOf(page)).toEqual(before);
});
test('gaps, adjacent split clips, source movement and edits during playback invalidate audio and frames', async ({
  page,
}) => {
  await setup(page);
  await page.getByRole('button', { name: 'Select av-vp8-opus.webm video clip' }).click();
  await property(page, 'Clip start frame', '15');
  await seek(page, 0);
  expect((await pixel(page)).slice(0, 3)).toEqual([0, 0, 0]);
  await seek(page, 15);
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await seek(page, 45);
  await page.getByRole('button', { name: 'Split', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(4);
  await seek(page, 44);
  expect((await pixel(page))[0]).toBeGreaterThan(210);
  await seek(page, 45);
  expect((await pixel(page))[1]).toBeGreaterThan(190);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await page.getByRole('button', { name: 'Hide Video 1' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await diagnostics(page)).sources).toBe(0);
  expect((await pixel(page)).slice(0, 3)).toEqual([0, 0, 0]);
});
test('audio-only preview honors volume/mute and repeated play/switch never accumulates workers or sources', async ({
  page,
}) => {
  await setup(page, 'mono-44100.wav');
  expect((await pixel(page)).slice(0, 3)).toEqual([0, 0, 0]);
  await page.getByRole('button', { name: 'Select mono-44100.wav audio clip' }).click();
  await property(page, 'Volume (dB)', '-6');
  await page.getByLabel('Mute clip', { exact: true }).check();
  expect((await documentOf(page)).sequences[0]!.clips[0]!.enabled).toBe(false);
  await page.getByLabel('Mute clip', { exact: true }).uncheck();
  await page.getByRole('button', { name: 'Mute Audio 1', exact: true }).click();
  expect((await documentOf(page)).sequences[0]!.tracks[0]!.muted).toBe(true);
  await page.getByRole('button', { name: 'Unmute Audio 1', exact: true }).click();
  const before = await documentOf(page);
  for (let cycle = 0; cycle < 3; cycle++) {
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    await expect
      .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
      .toBeGreaterThan(5);
    // Two seconds of half-second buffers replace the former one-second/three-node budget.
    expect((await diagnostics(page)).sources).toBeLessThanOrEqual(5);
    expect((await diagnostics(page)).bufferedAudioSeconds).toBeLessThanOrEqual(2.1);
    expect((await diagnostics(page)).audioState).toBe('running');
    await page.getByRole('button', { name: 'Stop', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    expect((await diagnostics(page)).sources).toBe(0);
  }
  expect(await documentOf(page)).toEqual(before);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await page.locator('.project-menu summary').click();
  await page.getByRole('button', { name: 'New project', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(0);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('Empty timeline');
  await expect.poll(async () => (await diagnostics(page)).media.workers).toBe(0);
  expect((await diagnostics(page)).sources).toBe(0);
  expect((await diagnostics(page)).audioState).toBe('suspended');
});
test('real audio-context suspension pauses playback and a gesture resumes after preview resize', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const Native = window.AudioContext;
    window.AudioContext = class extends Native {
      constructor(options?: AudioContextOptions) {
        super(options);
        window.clipcraftTestAudio = this;
      }
    };
    const NativeResizeObserver = window.ResizeObserver;
    window.clipcraftHoldPreviewResize = false;
    window.clipcraftReleasePreviewResize = null;
    window.ResizeObserver = class extends NativeResizeObserver {
      constructor(callback: ResizeObserverCallback) {
        super((entries, observer) => {
          if (
            window.clipcraftHoldPreviewResize &&
            entries.some((entry) => entry.target.matches('.preview-frame canvas'))
          ) {
            window.clipcraftReleasePreviewResize = () => {
              window.clipcraftHoldPreviewResize = false;
              window.clipcraftReleasePreviewResize = null;
              callback(entries, observer);
            };
          } else callback(entries, observer);
        });
      }
    };
  });
  await setup(page);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  const originalWidth = await page
    .locator('.preview-frame canvas')
    .evaluate((c: HTMLCanvasElement) => c.width);
  // Deliver the real resize notification after suspension, reproducing the CI
  // ordering without a sleep, retry, or weakened playback assertion.
  await page.evaluate(() => {
    window.clipcraftHoldPreviewResize = true;
  });
  await page.getByLabel('Preview size').selectOption('50');
  await expect.poll(() => page.evaluate(() => !!window.clipcraftReleasePreviewResize)).toBe(true);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await page.evaluate(() => window.clipcraftTestAudio!.suspend());
  await expect(page.getByRole('status', { name: 'Playback status' })).toContainText(
    'Audio context suspended',
  );
  const suspendedFrame = Number(await page.getByLabel('Seek frame').inputValue());
  await page.evaluate(() => window.clipcraftReleasePreviewResize!());
  await expect
    .poll(() => page.locator('.preview-frame canvas').evaluate((c: HTMLCanvasElement) => c.width))
    .toBeLessThan(originalWidth);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
    'data-frame',
    String(suspendedFrame),
  );
  await expect(page.getByRole('status', { name: 'Playback status' })).toContainText(
    'Audio context suspended',
  );
  await expect(page.getByLabel('Seek frame')).toHaveValue(String(suspendedFrame));
  expect((await diagnostics(page)).sources).toBe(0);
  const paused = Number(await page.getByLabel('Seek frame').inputValue());
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await expect
    .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
    .toBeGreaterThan(paused);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
});
test('excess video/audio concurrency is rejected visibly and reducing it enables real retry', async ({
  page,
}) => {
  test.setTimeout(60_000);
  await setup(page);
  await page.getByRole('button', { name: 'Add av-vp8-opus.webm at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await page.getByRole('button', { name: 'Add av-vp8-opus.webm at playhead' }).click();
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'two simultaneous video layers',
  );
  await expect(page.getByTestId('timeline-clip')).toHaveCount(6);
  await page.getByRole('button', { name: 'Hide Video 3' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await importClip(page, 'mono-44100.wav');
  await page.getByRole('button', { name: 'Add mono-44100.wav at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'four simultaneous audio sources',
  );
  expect((await diagnostics(page)).sources).toBe(0);
  await page.getByRole('button', { name: 'Mute Audio 5' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
});
