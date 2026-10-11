import { test, expect } from '@playwright/test';
import { resolve } from 'node:path';
import { readFile, mkdtemp, writeFile, truncate, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import type { Page } from '@playwright/test';
let fixtureDirectory: string, largePath: string;
test.beforeAll(async () => {
  fixtureDirectory = await mkdtemp(resolve(tmpdir(), 'clipcraft-import-tests-'));
  largePath = resolve(fixtureDirectory, 'large.mp4');
  const original = await readFile(resolve('tests/fixtures/colors-avc.mp4'));
  const totalBytes = 16 * 1024 ** 2;
  const free = Buffer.alloc(8);
  free.writeUInt32BE(totalBytes - original.length);
  free.write('free', 4);
  await writeFile(largePath, Buffer.concat([original, free]));
  await truncate(largePath, totalBytes);
});
test.afterAll(async () => {
  await rm(fixtureDirectory, { recursive: true, force: true });
});
async function byteState(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const r = indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    const counts = await Promise.all(
      ['bindings', 'staging'].map(
        (name) =>
          new Promise<number>((resolve) => {
            const r = db.transaction(name).objectStore(name).count();
            r.onsuccess = () => resolve(r.result);
          }),
      ),
    );
    db.close();
    let files = 0;
    try {
      const dir = await (
        await navigator.storage.getDirectory()
      ).getDirectoryHandle('clipcraft-assets');
      for await (const _handle of (
        dir as unknown as { values(): AsyncIterable<FileSystemHandle> }
      ).values()) {
        void _handle;
        files++;
      }
    } catch (error) {
      if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error;
    }
    return { bindings: counts[0], staging: counts[1], files };
  });
}
async function importFile(page: Page, name: string) {
  await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
  await expect(page.getByRole('button', { name: `Add ${name} at playhead` })).toBeVisible();
}
async function stored(page: Page) {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const r = indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    const id = sessionStorage.getItem('clipcraft-active-project')!;
    const row = await new Promise<{ current: string }>((resolve) => {
      const r = db.transaction('projects').objectStore('projects').get(id);
      r.onsuccess = () => resolve(r.result);
    });
    db.close();
    return JSON.parse(row.current) as {
      assets: { streams: { kind: string }[] }[];
      sequences: { clips: { kind: string }[] }[];
    };
  });
}
test('PAL-tagged SDR video imports, decodes both ends, plays and reopens', async ({ page }) => {
  await page.goto('/');
  await importFile(page, 'pal-sdr-avc.mp4');
  await page.getByRole('button', { name: 'Add pal-sdr-avc.mp4 at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  for (const [frame, dominant] of [
    [0, 0],
    [89, 2],
  ] as const) {
    await page.getByLabel('Seek frame').fill(String(frame));
    const canvas = page.locator('.preview-frame canvas');
    await expect(canvas).toHaveAttribute('data-frame', String(frame));
    const rgb = await canvas.evaluate((element) =>
      Array.from((element as HTMLCanvasElement).getContext('2d')!.getImageData(50, 50, 1, 1).data),
    );
    expect(rgb[dominant]).toBeGreaterThan(150);
    expect(rgb[(dominant + 1) % 3]).toBeLessThan(100);
  }
  await page.getByLabel('Seek frame').fill('0');
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
  await expect
    .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
    .toBeGreaterThan(10);
  await page.getByRole('button', { name: 'Pause', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.getByLabel('Seek frame').fill('89');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '89');
});
for (const name of ['av-h264-aac.mp4', 'tone.mp3']) {
  test(`${name} imports, plays, seeks, trims, changes gain/mute, undoes and reopens`, async ({
    page,
  }) => {
    await page.goto('/');
    await importFile(page, name);
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    await page.getByRole('button', { name: 'Play', exact: true }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('playing');
    await expect
      .poll(async () => Number(await page.getByLabel('Seek frame').inputValue()))
      .toBeGreaterThan(10);
    await page.getByRole('button', { name: 'Pause', exact: true }).click();
    await page.getByLabel('Seek frame').fill('45');
    await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '45');
    await page.getByRole('button', { name: `Select ${name} audio clip` }).click();
    await page.getByLabel('Volume (dB)', { exact: true }).fill('-6');
    await page.getByLabel('Volume (dB)', { exact: true }).press('Tab');
    await page.getByLabel('Mute clip', { exact: true }).check();
    await page.getByLabel('Mute clip', { exact: true }).uncheck();
    await page.getByLabel('Clip end frame', { exact: true }).fill('60');
    await page.getByLabel('Clip end frame', { exact: true }).press('Tab');
    await page.keyboard.press('Control+z');
    await page.keyboard.press('Control+Shift+z');
    await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
    const before = await stored(page);
    expect(before.assets[0]!.streams.some((s) => s.kind === 'audio')).toBe(true);
    await page.reload();
    await expect(page.getByTestId('timeline-clip')).toHaveCount(name.endsWith('.mp3') ? 1 : 2);
    expect(await stored(page)).toEqual(before);
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  });
  test(`${name} real PCM seek/chunk/gain/mute and native resource cleanup`, async ({ page }) => {
    const bytes = Array.from(await readFile(resolve('tests/fixtures', name)));
    await page.goto('/qualification.html');
    const pcm = await page.evaluate(
      ({ bytes, name }) => window.clipcraftMediaLab.verifyPcm(bytes, name),
      { bytes, name },
    );
    expect(Math.abs(pcm.onsetOffsetMs)).toBeLessThan(33.34);
    if (name.endsWith('.mp4')) expect(Math.abs(pcm.linkedOnsetOffsetMs!)).toBeLessThan(1);
    expect(pcm.chunkParityError).toBeLessThan(0.0001);
    expect(pcm.gainError).toBeLessThan(0.00001);
    expect(pcm.mutedPeak).toBe(0);
    expect(pcm.webAudioError).toBe(0);
    expect(pcm.stats.openedSamples).toBe(pcm.stats.closedSamples);
    expect(pcm.stats.inputs).toBe(0);
    const resources = await page.evaluate(
      ({ bytes, name }) => window.clipcraftMediaLab.verifyResources(bytes, name),
      { bytes, name },
    );
    expect(resources.audioOpened).toBeGreaterThan(0);
    expect(resources.audioClosed).toBe(resources.audioOpened);
    expect(resources.videoClosed).toBe(resources.videoOpened);
  });
}
test('a >10 MiB original imports, persists, reopens, seeks and relinks', async ({ page }) => {
  test.setTimeout(60_000); // Two verified 16-MiB imports and multiple cold generations.
  await page.goto('/');
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await page.getByRole('button', { name: 'Add large.mp4 at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  expect(await byteState(page)).toEqual({ bindings: 1, staging: 0, files: 1 });
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.getByLabel('Seek frame').fill('60');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '60');
  await page.evaluate(async () => {
    await (
      await navigator.storage.getDirectory()
    ).removeEntry('clipcraft-assets', { recursive: true });
  });
  await page.reload();
  await expect(page.getByLabel('Relink large.mp4')).toBeEnabled();
  await page.getByLabel('Relink large.mp4').setInputFiles(largePath);
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0, {
    timeout: 15_000,
  });
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
});
test('AAC common-origin priming preserves exact H.264 frame markers at edit-grid boundaries', async ({
  page,
}) => {
  test.setTimeout(60_000); // Eighteen real seeks restart dev worker/native decoder generations.
  await page.goto('/');
  await importFile(page, 'av-h264-aac.mp4');
  await page.getByRole('button', { name: 'Add av-h264-aac.mp4 at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  for (const frame of [0, 1, 3, 6, 7, 14, 15, 28, 29, 30, 31, 45, 58, 59, 60, 61, 75, 89]) {
    await page.getByLabel('Seek frame').fill(String(frame));
    await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
      'data-frame',
      String(frame),
    );
    const marker = await page
      .locator('.preview-frame canvas')
      .evaluate((canvas: HTMLCanvasElement, frame) => {
        const x = (4 + (frame % 12) * 10 + 3) / 320;
        const y = (180 - 14 + 3) / 180;
        return Array.from(
          canvas
            .getContext('2d')!
            .getImageData(Math.floor(canvas.width * x), Math.floor(canvas.height * y), 1, 1).data,
        ).slice(0, 3);
      }, frame);
    for (const channel of marker) expect(channel, `frame ${frame} marker`).toBeGreaterThan(200);
  }
});
test('quota preflight and failed partial writes preserve the project and clean staged bytes', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const estimate = navigator.storage.estimate.bind(navigator.storage);
    navigator.storage.estimate = () =>
      (window as unknown as { lowQuota: boolean }).lowQuota
        ? Promise.resolve({ quota: 100, usage: 0 })
        : estimate();
    (window as unknown as { lowQuota: boolean }).lowQuota = true;
    const write = FileSystemWritableFileStream.prototype.write;
    let count = 0;
    FileSystemWritableFileStream.prototype.write = function (data) {
      if (++count === 2)
        return Promise.reject(
          new DOMException('Injected disk quota failure', 'QuotaExceededError'),
        );
      return write.call(this, data);
    };
  });
  await page.goto('/');
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await expect(page.getByRole('alert')).toContainText('Insufficient browser storage');
  expect(await byteState(page)).toEqual({ bindings: 0, staging: 0, files: 0 });
  await page.evaluate(() => {
    (window as unknown as { lowQuota: boolean }).lowQuota = false;
  });
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await expect(page.getByRole('alert')).toContainText('quota or disk capacity');
  await expect(page.locator('.asset-card')).toHaveCount(0);
  expect(await byteState(page)).toEqual({ bindings: 0, staging: 0, files: 0 });
  await importFile(page, 'colors-avc.mp4');
  expect(await byteState(page)).toEqual({ bindings: 1, staging: 0, files: 1 });
});
test('repeated cancellation during real writes cleans bytes and an interrupted import recovers on reload', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const write = FileSystemWritableFileStream.prototype.write;
    FileSystemWritableFileStream.prototype.write = async function (data) {
      await new Promise((resolve) => setTimeout(resolve, 40));
      return write.call(this, data);
    };
  });
  await page.goto('/');
  for (let i = 0; i < 2; i++) {
    await page.getByLabel('Choose media file').setInputFiles(largePath);
    await expect(page.getByRole('status', { name: 'Import progress' })).toContainText('writing');
    await page.getByRole('button', { name: 'Cancel import', exact: true }).click();
    await expect(page.getByRole('alert')).toContainText('cancelled');
    expect(await byteState(page)).toEqual({ bindings: 0, staging: 0, files: 0 });
  }
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await expect(page.getByRole('status', { name: 'Import progress' })).toContainText('writing');
  await page.reload();
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  expect(await byteState(page)).toEqual({ bindings: 0, staging: 0, files: 0 });
  await expect(page.locator('.asset-card')).toHaveCount(0);
  await importFile(page, 'colors-avc.mp4');
});
test('startup in another live tab leaves a locked import intact', async ({ page, context }) => {
  await page.addInitScript(() => {
    const write = FileSystemWritableFileStream.prototype.write;
    let writes = 0;
    FileSystemWritableFileStream.prototype.write = async function (data) {
      if (++writes === 2)
        await new Promise<void>((resolve) => {
          (window as unknown as { releaseImportWrite: () => void }).releaseImportWrite = resolve;
        });
      return write.call(this, data);
    };
  });
  await page.goto('/');
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await expect(page.getByRole('status', { name: 'Import progress' })).toContainText('writing');
  const other = await context.newPage();
  await other.goto('/');
  await expect(other.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  expect((await byteState(other)).staging).toBe(1);
  await page.evaluate(() =>
    (window as unknown as { releaseImportWrite: () => void }).releaseImportWrite(),
  );
  await expect(page.getByRole('button', { name: 'Add large.mp4 at playhead' })).toBeVisible();
  expect(await byteState(other)).toEqual({ bindings: 1, staging: 0, files: 1 });
  await other.close();
});
test('stored-byte verification mismatch removes the stage before committing any binding', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const getFile = FileSystemFileHandle.prototype.getFile;
    FileSystemFileHandle.prototype.getFile = async function () {
      const file = await getFile.call(this);
      return new File([file.slice(0, -1), new Uint8Array([137])], file.name);
    };
  });
  await page.goto('/');
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/colors-avc.mp4'));
  await expect(page.getByRole('alert')).toContainText('Stored asset hash verification failed');
  await expect(page.locator('.asset-card')).toHaveCount(0);
  expect(await byteState(page)).toEqual({ bindings: 0, staging: 0, files: 0 });
});
test('without OPFS small media uses durable Blob storage and large files receive guidance', async ({
  page,
}) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator.storage, 'getDirectory', { value: undefined });
  });
  await page.goto('/');
  await page.getByLabel('Choose media file').setInputFiles(largePath);
  await expect(page.getByRole('alert')).toContainText('need OPFS storage');
  await expect(page.locator('.asset-card')).toHaveCount(0);
  await importFile(page, 'colors-avc.mp4');
  await page.getByRole('button', { name: 'Add colors-avc.mp4 at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
});
test('version-1 storage upgrades without losing snapshots or original byte bindings', async ({
  page,
}) => {
  await page.goto('/');
  await importFile(page, 'colors-avc.mp4');
  await page.getByRole('button', { name: 'Add colors-avc.mp4 at playhead' }).click();
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await page.goto('/qualification.html');
  await page.evaluate(async () => {
    const open = (version?: number) =>
      new Promise<IDBDatabase>((resolve) => {
        const r =
          version === undefined
            ? indexedDB.open('clipcraft-v1')
            : indexedDB.open('clipcraft-v1', version);
        r.onupgradeneeded = () => {
          r.result.createObjectStore('projects', { keyPath: 'id' });
          r.result.createObjectStore('bindings', { keyPath: 'id' });
        };
        r.onsuccess = () => resolve(r.result);
      });
    const db = await open();
    const [projects, bindings] = await Promise.all(
      ['projects', 'bindings'].map(
        (name) =>
          new Promise<unknown[]>((resolve) => {
            const r = db.transaction(name).objectStore(name).getAll();
            r.onsuccess = () => resolve(r.result);
          }),
      ),
    );
    db.close();
    await new Promise<void>((resolve) => {
      const r = indexedDB.deleteDatabase('clipcraft-v1');
      r.onsuccess = () => resolve();
    });
    const legacy = await open(1),
      tx = legacy.transaction(['projects', 'bindings'], 'readwrite');
    for (const row of projects!) tx.objectStore('projects').put(row);
    for (const row of bindings!) tx.objectStore('bindings').put(row);
    await new Promise<void>((resolve) => {
      tx.oncomplete = () => resolve();
    });
    legacy.close();
  });
  await page.goto('/');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect(await byteState(page)).toEqual({ bindings: 1, staging: 0, files: 1 });
});
test('unsupported optional audio offers a deliberate video-only asset that survives reopening and relink', async ({
  page,
}) => {
  await page.goto('/');
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/av-h264-alac.mp4'));
  await expect(page.getByRole('alert', { name: 'Unsupported audio' })).toContainText(
    'Unknown audio codec',
  );
  await expect(page.locator('.asset-card')).toHaveCount(0);
  await page.getByRole('button', { name: 'Cancel video-only import' }).click();
  await expect(page.locator('.asset-card')).toHaveCount(0);
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/av-h264-alac.mp4'));
  await page.getByRole('button', { name: 'Import video only', exact: true }).click();
  await page.getByRole('button', { name: 'Add av-h264-alac.mp4 at playhead' }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  expect((await stored(page)).assets[0]!.streams.map((s) => s.kind)).toEqual(['video']);
  await page.evaluate(async () => {
    const root = await navigator.storage.getDirectory();
    await root.removeEntry('clipcraft-assets', { recursive: true });
  });
  await page.reload();
  await expect(page.getByText('Missing media · edits preserved')).toBeVisible();
  await page
    .getByLabel('Relink av-h264-alac.mp4')
    .setInputFiles(resolve('tests/fixtures/av-h264-alac.mp4'));
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
});
for (const name of ['red-4k.mp4', 'long-601s.mp4']) {
  test(`${name} retains original metadata and supports bounded first/last preview seeks`, async ({
    page,
  }) => {
    await page.goto('/');
    await importFile(page, name);
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    const frame = name === 'red-4k.mp4' ? 29 : 18029;
    await page.getByLabel('Seek frame').fill(String(frame));
    await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
      'data-frame',
      String(frame),
    );
    const stats = JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!);
    expect(stats.media.decoder.peakCachedVideoBytes).toBeLessThanOrEqual(64 * 1024 ** 2);
  });
}
