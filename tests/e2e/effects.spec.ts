import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { resolve } from 'node:path';
import { extent, sequenceOf } from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';
async function project(page: Page): Promise<Project> {
  return page.evaluate(
    () =>
      new Promise((resolve, reject) => {
        const r = indexedDB.open('clipcraft-v1', 2);
        r.onerror = () => reject(r.error);
        r.onsuccess = () => {
          const db = r.result,
            tx = db.transaction('projects', 'readonly'),
            q = tx.objectStore('projects').getAll();
          q.onsuccess = () => {
            db.close();
            resolve(JSON.parse(q.result[0].current));
          };
          q.onerror = () => reject(q.error);
        };
      }),
  );
}
async function settled(page: Page, frame = 0) {
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  const p = await project(page);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', String(frame));
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
    'data-revision',
    String(p.revision),
  );
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText(
    frame >= extent(sequenceOf(p)) ? 'ended' : 'paused',
  );
}
async function seek(page: Page, frame: number) {
  await page.getByLabel('Seek frame').fill(String(frame));
  await settled(page, frame);
}
async function value(page: Page, label: string, n: number) {
  await page.getByLabel(label, { exact: true }).fill(String(n));
  await page.getByLabel(label, { exact: true }).press('Tab');
}
async function image(page: Page) {
  await page.goto('/');
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/overlay-alpha.png'));
  await page
    .getByRole('button', { name: 'Add overlay-alpha.png at playhead', exact: true })
    .click();
  await page
    .getByRole('button', { name: 'Select overlay-alpha.png image clip', exact: true })
    .click();
  await settled(page);
}
async function pixel(page: Page, x = 0.25, y = 0.5) {
  return page
    .locator('.preview-frame canvas')
    .evaluate(
      (c: HTMLCanvasElement, { x, y }) =>
        Array.from(
          c.getContext('2d')!.getImageData(Math.floor(c.width * x), Math.floor(c.height * y), 1, 1)
            .data,
        ),
      { x, y },
    );
}
test('an unavailable effect worker Canvas2D reports a capability error and disabling the effect recovers original pixels', async ({
  page,
}) => {
  // Deliberately inject only the missing effect-worker capability. Ordinary media
  // and the legacy compositor keep their real browser implementations.
  await page.route('**/*effect-preview.worker*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      body:
        'Object.defineProperty(globalThis, "OffscreenCanvas", {value: undefined, configurable: true});\n' +
        (await response.text()),
    });
  });
  await image(page);
  const before = await project(page),
    original = await pixel(page);
  await value(page, 'Brightness value', 35);
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'OffscreenCanvas',
  );
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  expect((await project(page)).assets).toEqual(before.assets);
  await page.getByLabel('Enable Brightness', { exact: true }).uncheck();
  await settled(page);
  expect(await pixel(page)).toEqual(original);
});
test('a seek during a real context release retains the cooperative cleanup acknowledgment', async ({
  page,
  context,
}) => {
  await context.addInitScript(() => {
    const Native = window.Worker;
    window.Worker = class extends Native {
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        if (!String(url).includes('effect-preview')) return;
        const forwarded = new WeakSet<Event>();
        this.addEventListener('message', (event: MessageEvent) => {
          if (!event.data?.released || forwarded.has(event)) return;
          // The worker really releases resources; only delivery of its proof is
          // delayed to reproduce a second seek while cooperative cleanup is pending.
          event.stopImmediatePropagation();
          const reply = new MessageEvent('message', { data: event.data });
          forwarded.add(reply);
          setTimeout(() => this.dispatchEvent(reply), 300);
        });
      }
    };
  });
  await image(page);
  await value(page, 'Brightness value', 35);
  await settled(page);
  await page.getByLabel('Enable Brightness', { exact: true }).uncheck();
  await page.getByLabel('Seek frame').fill('30');
  await settled(page, 30);
  const effects = JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!).media
    .effects;
  expect(effects.outputs.contextsReleased).toBeGreaterThan(0);
  expect(effects.outputs.forcedReleases).toBe(0);
  expect(effects.workers).toBe(0);
  expect(effects.pending).toBe(0);
  expect(effects.released.renderer.cpu.disposed).toBe(true);
  expect(effects.released.media.stats.releasedSources).toBe(
    effects.released.media.stats.balancedReleases,
  );
  expect(effects.released.media.static.opened).toBe(effects.released.media.static.closed);
});
test('cancelling a real maximum-blur export removes its durable stage and preserves the effect document', async ({
  page,
}) => {
  await image(page);
  await value(page, 'Blur value', 24);
  await settled(page);
  const before = await project(page);
  await page.getByRole('button', { name: 'Export video', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({ timeout: 60000 });
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
  await page.getByRole('button', { name: 'Cancel export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
  await expect(page.getByRole('link', { name: 'Download video' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Close export' }).click();
  await expect
    .poll(
      () =>
        page.evaluate(async () => {
          const root = await navigator.storage.getDirectory();
          const stages = await root.getDirectoryHandle('clipcraft-exports-v1');
          const names = [];
          for await (const name of stages.keys()) names.push(name);
          return names;
        }),
      { timeout: 10000 },
    )
    .toEqual([]);
  expect(await project(page)).toEqual(before);
  await seek(page, 30);
});
test('adjustments/presets toggle, reset, undo/redo and reopen without changing originals', async ({
  page,
}) => {
  await image(page);
  const original = await pixel(page),
    before = await project(page),
    id = before.sequences[0]!.clips[0]!.id;
  await value(page, 'Brightness value', 35);
  await settled(page);
  expect((await pixel(page))[1]).toBeGreaterThan(original[1]! + 20);
  await page.getByLabel('Enable Brightness', { exact: true }).uncheck();
  await settled(page);
  expect(await pixel(page)).toEqual(original);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await settled(page);
  expect((await pixel(page))[1]).toBeGreaterThan(20);
  await page.getByLabel('Color preset', { exact: true }).selectOption('mono');
  await settled(page);
  const mono = await pixel(page);
  expect(Math.abs(mono[0]! - mono[1]!)).toBeLessThanOrEqual(1);
  await page.getByLabel('Enable preset', { exact: true }).uncheck();
  await settled(page);
  const stored = await project(page);
  expect(stored.schemaVersion).toBe(3);
  expect(stored.assets).toEqual(before.assets);
  expect(stored.sequences[0]!.clips.find((c) => c.id === id)!.visualEffects!.preset).toMatchObject({
    enabled: false,
    preset: 'mono',
    intensity: 100,
  });
  await page.reload();
  await settled(page);
  expect((await project(page)).sequences[0]!.clips).toEqual(stored.sequences[0]!.clips);
  await page
    .getByRole('button', { name: 'Select overlay-alpha.png image clip', exact: true })
    .click();
  await page.getByRole('button', { name: 'Reset visual effects to original', exact: true }).click();
  await settled(page);
  expect(await pixel(page)).toEqual(original);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await settled(page);
  expect((await pixel(page))[1]).toBeGreaterThan(20);
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  await settled(page);
  expect(await pixel(page)).toEqual(original);
});
test('live effect intent changes real pixels without saving; Escape cancels and confirmation is one undo step', async ({
  page,
}) => {
  await image(page);
  const original = await pixel(page),
    before = await project(page);
  const input = page.getByLabel('Brightness value', { exact: true });
  await input.fill('35');
  await expect(page.getByLabel('Temporary effect preview')).toBeVisible();
  await expect.poll(async () => (await pixel(page))[1]!).toBeGreaterThan(original[1]! + 20);
  expect(await project(page)).toEqual(before);
  await input.press('Escape');
  await expect(page.getByLabel('Temporary effect preview')).toHaveCount(0);
  await expect.poll(() => pixel(page)).toEqual(original);
  expect(await project(page)).toEqual(before);
  await input.fill('50');
  await expect(page.getByLabel('Temporary effect preview')).toBeVisible();
  await input.press('Tab');
  await settled(page);
  const committed = await project(page);
  expect(committed.revision).toBe(before.revision + 1);
  expect(committed.assets).toEqual(before.assets);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await settled(page);
  expect((await project(page)).sequences).toEqual(before.sequences);
  expect(await pixel(page)).toEqual(original);
});
test('a stored M5 version-2 image/title/caption document opens without writing and saves neutral version 3 explicitly', async ({
  page,
}) => {
  await image(page);
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  await page.getByLabel('New title text').fill('Owned Café');
  await page.getByRole('button', { name: 'Add title at playhead' }).click();
  await page.getByRole('tab', { name: 'Captions', exact: true }).click();
  await page.getByLabel('New caption text').fill('Owned caption');
  await page.getByRole('button', { name: 'Add caption at playhead' }).click();
  await settled(page);
  const current = await project(page);
  const legacyBytes = await page.evaluate(
    () =>
      new Promise<string>((resolve, reject) => {
        const r = indexedDB.open('clipcraft-v1', 2);
        r.onerror = () => reject(r.error);
        r.onsuccess = () => {
          const db = r.result,
            tx = db.transaction('projects', 'readwrite'),
            rows = tx.objectStore('projects'),
            q = rows.getAll();
          let bytes = '';
          q.onsuccess = () => {
            const row = q.result[0],
              p = JSON.parse(row.current);
            p.schemaVersion = 2;
            delete p.sequences[0].transitions;
            for (const clip of p.sequences[0].clips) delete clip.visualEffects;
            bytes = JSON.stringify(p);
            rows.put({ ...row, current: bytes });
          };
          tx.onerror = () => reject(tx.error);
          tx.oncomplete = () => {
            db.close();
            resolve(bytes);
          };
        };
      }),
  );
  await page.reload();
  await expect(page.getByRole('alert')).toContainText('upgraded in memory');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '0');
  expect(JSON.stringify(await project(page))).toBe(legacyBytes);
  await page.getByText('Projects', { exact: true }).click();
  await page.getByRole('button', { name: 'Save project', exact: true }).click();
  await expect.poll(async () => (await project(page)).schemaVersion).toBe(3);
  const saved = await project(page);
  expect(saved.revision).toBe(current.revision + 1);
  expect(saved.assets).toEqual(current.assets);
  expect(saved.sequences).toEqual(current.sequences);
  await page.reload();
  await settled(page);
  expect((await project(page)).sequences).toEqual(current.sequences);
});
test('removing the last pixel effect releases the actual worker, scratch, fonts and original caches before legacy rendering', async ({
  page,
}) => {
  await image(page);
  await value(page, 'Brightness value', 35);
  await settled(page);
  const original = await project(page);
  await page.getByRole('button', { name: 'Reset visual effects to original', exact: true }).click();
  await settled(page);
  const diagnostics = JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!);
  const effects = diagnostics.media.effects;
  expect(effects.workers).toBe(0);
  expect(effects.pending).toBe(0);
  expect(effects.outputs.contextsReleased).toBeGreaterThan(0);
  expect(effects.outputs.forcedReleases).toBe(0);
  expect(effects.released.renderer.cpu.disposed).toBe(true);
  expect(effects.released.renderer.cpu.portsClosed).toBe(2);
  expect(effects.released.renderer.cpu.cacheBytes).toBe(0);
  expect(effects.released.renderer.stats.imagesOpened).toBe(
    effects.released.renderer.stats.imagesReleased,
  );
  expect(effects.released.media.static.cachedBytes).toBe(0);
  expect(effects.released.media.static.fontFaces).toBe(0);
  expect(effects.released.media.static.opened).toBe(effects.released.media.static.closed);
  expect(effects.released.media.aggregateCachedVideoBytes).toBe(0);
  expect(effects.released.media.ports).toEqual([]);
  expect((await project(page)).assets).toEqual(original.assets);
});
test('a seek cancels in-flight Auto qualification and an old frame cannot replace the requested real image', async ({
  page,
}) => {
  await page.addInitScript(() => {
    const Native = window.Worker;
    window.Worker = class extends Native {
      private effect: boolean;
      constructor(url: string | URL, options?: WorkerOptions) {
        super(url, options);
        this.effect = String(url).includes('effect-preview');
      }
      postMessage(data: unknown, options?: StructuredSerializeOptions | Transferable[]) {
        const request = data as { kind?: string; tier?: number };
        if (this.effect && request.kind === 'frame' && request.tier === 540)
          setTimeout(() => super.postMessage(data, options as StructuredSerializeOptions), 1000);
        else super.postMessage(data, options as StructuredSerializeOptions);
      }
    };
  });
  await image(page);
  await value(page, 'Blur value', 24);
  await settled(page);
  await page.getByRole('button', { name: 'Play', exact: true }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('loading');
  await seek(page, 75);
  await expect
    .poll(
      async () =>
        JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!).media.effects
          .measuring,
    )
    .toBe(false);
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '75');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  await expect
    .poll(
      async () =>
        JSON.parse((await page.getByTestId('preview-diagnostics').textContent())!).media.effects
          .pending,
    )
    .toBe(0);
});
test('visual fades are frame-exact, preserve split phase and leave audio properties unchanged', async ({
  page,
}) => {
  await image(page);
  const before = await project(page),
    clip = before.sequences[0]!.clips[0]!;
  await value(page, 'Clip fade-in duration', 10);
  await page.getByRole('button', { name: 'Add Clip fade-in', exact: true }).click();
  await settled(page);
  expect((await pixel(page))[0]).toBe(0);
  await seek(page, 5);
  const half = (await pixel(page))[0]!;
  expect(half).toBeGreaterThan(55);
  expect(half).toBeLessThan(75);
  await seek(page, 10);
  expect((await pixel(page))[0]).toBeGreaterThan(110);
  await seek(page, 5);
  await page.getByRole('button', { name: 'Split', exact: true }).click();
  await settled(page, 5);
  expect((await pixel(page))[0]).toBe(half);
  const after = await project(page);
  expect(after.sequences[0]!.clips.find((c) => c.id === clip.id)!.audio).toEqual(clip.audio);
  expect(
    after.sequences[0]!.clips.find((c) => c.id !== clip.id)!.visualEffects!.fadeIn!.startFrame,
  ).toBe(-5);
});
test('cut-centered transitions preserve timeline intervals, show exact black and support selection/history', async ({
  page,
}) => {
  await image(page);
  await seek(page, 150);
  await page
    .getByRole('button', { name: 'Add overlay-alpha.png at playhead', exact: true })
    .click();
  await settled(page, 150);
  await page
    .getByRole('button', { name: 'Select overlay-alpha.png image clip', exact: true })
    .first()
    .click();
  await page.getByLabel('New transition kind').selectOption('fade-to-black');
  await value(page, 'New transition duration', 15);
  const before = await project(page);
  await page.getByRole('button', { name: 'Add transition', exact: true }).click();
  await settled(page, 150);
  expect(await pixel(page)).toEqual([0, 0, 0, 255]);
  const withEdge = await project(page);
  expect(withEdge.sequences[0]!.clips).toEqual(before.sequences[0]!.clips);
  expect(withEdge.sequences[0]!.transitions).toHaveLength(1);
  await expect(page.getByLabel('Transition duration', { exact: true })).toHaveValue('15');
  await value(page, 'Transition duration', 19);
  await settled(page, 150);
  expect(await pixel(page)).toEqual([0, 0, 0, 255]);
  await page.getByLabel('Enable transition', { exact: true }).uncheck();
  await settled(page, 150);
  expect((await pixel(page))[0]).toBeGreaterThan(110);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await settled(page, 150);
  expect(await pixel(page)).toEqual([0, 0, 0, 255]);
  await page.getByLabel('Transition kind', { exact: true }).selectOption('dissolve');
  await settled(page, 150);
  await expect(
    page.getByRole('button', { name: 'Select dissolve transition at frame 150', exact: true }),
  ).toHaveAttribute('aria-pressed', 'true');
  await page.getByRole('button', { name: 'Remove transition', exact: true }).click();
  await settled(page, 150);
  expect((await project(page)).sequences[0]!.transitions).toEqual([]);
});
test('video handles are rejected explicitly without ripple or history loss', async ({ page }) => {
  await page.goto('/');
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/colors-avc.mp4'));
  await page.getByRole('button', { name: 'Add colors-avc.mp4 at playhead', exact: true }).click();
  await settled(page);
  const first = (await project(page)).sequences[0]!.clips.find((c) => c.kind === 'video')!;
  await seek(page, first.durationFrames);
  await page.getByRole('button', { name: 'Add colors-avc.mp4 at playhead', exact: true }).click();
  await settled(page, first.durationFrames);
  await page
    .getByRole('button', { name: 'Select colors-avc.mp4 video clip', exact: true })
    .first()
    .click();
  const before = await project(page);
  await page.getByRole('button', { name: 'Add transition', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('handle');
  expect(await project(page)).toEqual(before);
});
