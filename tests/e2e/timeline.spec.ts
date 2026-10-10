import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { fileURLToPath } from 'node:url';
import { createHash } from 'node:crypto';
import type { Project } from '@clipcraft/project-schema';
const fixture = fileURLToPath(new URL('../fixtures/blue-vp8.webm', import.meta.url));
async function saved(page: Page) {
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
}
async function projectsMenu(page: Page) {
  const summary = page.locator('.project-menu summary');
  if (!(await page.locator('.project-menu').evaluate((el) => el.hasAttribute('open'))))
    await summary.click();
}
async function documentOf(page: Page): Promise<Project> {
  return page.evaluate(async () => {
    const db = await new Promise<IDBDatabase>((resolve, reject) => {
      const r = indexedDB.open('clipcraft-v1', 1);
      r.onsuccess = () => resolve(r.result);
      r.onerror = () => reject(r.error);
    });
    const rows = await new Promise<{ current: string; updatedAt: string }[]>((resolve, reject) => {
      const r = db.transaction('projects').objectStore('projects').getAll();
      r.onsuccess = () => resolve(r.result);
      r.onerror = () => reject(r.error);
    });
    db.close();
    rows.sort((a, b) => b.updatedAt.localeCompare(a.updatedAt));
    return JSON.parse(rows[0]!.current) as Project;
  });
}
async function rename(page: Page, name: string) {
  await page.getByRole('textbox', { name: 'Project name' }).fill(name);
  await page.getByRole('textbox', { name: 'Project name' }).press('Enter');
}
async function setupClip(page: Page) {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  await page.getByLabel('Choose media file').setInputFiles(fixture);
  // Actual configuration probing/first-frame decoding may exceed the default
  // five-second assertion budget during a full native-media suite.
  await expect(page.getByRole('button', { name: 'Add blue-vp8.webm at playhead' })).toBeVisible({
    timeout: 15_000,
  });
  await page.getByRole('button', { name: 'Add blue-vp8.webm at playhead' }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await saved(page);
}
async function editStored(page: Page, action: 'corrupt' | 'missing') {
  await page.evaluate(async (action) => {
    const db = await new Promise<IDBDatabase>((resolve) => {
      const r = indexedDB.open('clipcraft-v1');
      r.onsuccess = () => resolve(r.result);
    });
    await new Promise<void>((resolve, reject) => {
      const tx = db.transaction(action === 'missing' ? 'bindings' : 'projects', 'readwrite');
      tx.oncomplete = () => resolve();
      tx.onabort = () => reject(tx.error);
      const store = tx.objectStore(action === 'missing' ? 'bindings' : 'projects');
      if (action === 'missing') store.clear();
      else {
        const r = store.getAll();
        r.onsuccess = () => {
          const row = r.result[0];
          store.put({ ...row, current: '{"schemaVersion":900}' });
        };
      }
    });
    db.close();
  }, action);
}
test('real import, tracks, edits, history and save/reopen preserve a valid timeline', async ({
  page,
}) => {
  await setupClip(page);
  await rename(page, 'Durable film');
  await page.getByRole('button', { name: 'Select blue-vp8.webm video clip' }).click();
  await page.getByLabel('Seek frame').fill('10');
  await page.getByRole('button', { name: 'Split', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(2);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(2);
  await page.getByRole('button', { name: 'Select blue-vp8.webm video clip' }).nth(1).click();
  await page.getByRole('button', { name: 'Duplicate', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(3);
  await saved(page);
  const before = await documentOf(page);
  await page.reload();
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue('Durable film');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(3);
  expect(await documentOf(page)).toEqual(before);
  await expect(page.getByRole('button', { name: 'Undo', exact: true })).toBeDisabled();
  await expect(page.getByRole('button', { name: 'Play', exact: true })).toBeEnabled();
  await expect(page.getByRole('button', { name: 'Export video' })).toBeDisabled();
});
test('pointer move commits once, Escape cancels, snapping is visible and trim persists', async ({
  page,
}) => {
  await setupClip(page);
  const initial = await documentOf(page);
  const body = page.getByRole('button', { name: 'Select blue-vp8.webm video clip' });
  let box = (await body.boundingBox())!;
  await page.mouse.move(box.x + 25, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 85, box.y + 20, { steps: 5 });
  await page.keyboard.press('Escape');
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '0');
  expect((await documentOf(page)).revision).toBe(initial.revision);
  box = (await body.boundingBox())!;
  await page.mouse.move(box.x + 25, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 115, box.y + 20, { steps: 5 });
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '30');
  await saved(page);
  expect((await documentOf(page)).revision).toBe(initial.revision + 1);
  box = (await body.boundingBox())!;
  await page.mouse.move(box.x + 25, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x - 63, box.y + 20, { steps: 5 });
  await expect(page.getByRole('status').filter({ hasText: 'Snap 0f' })).toBeVisible();
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '0');
  const trim = page.getByRole('button', { name: 'Trim start blue-vp8.webm video' });
  box = (await trim.boundingBox())!;
  await page.mouse.move(box.x + 3, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 18, box.y + 20, { steps: 3 });
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '5');
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-duration', '25');
  await saved(page);
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '5');
});
test('keyboard and numeric edits use command semantics including locks and undo', async ({
  page,
}) => {
  await setupClip(page);
  const body = page.getByRole('button', { name: 'Select blue-vp8.webm video clip' });
  await body.click();
  await page.keyboard.press('Shift+ArrowRight');
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '10');
  await page.getByLabel('Clip start frame').fill('40');
  await page.getByLabel('Clip start frame').press('Tab');
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '40');
  await page.getByRole('button', { name: 'Lock Video 1', exact: true }).click();
  await body.focus();
  await page.keyboard.press('Delete');
  await expect(page.getByRole('alert')).toContainText('locked');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.getByRole('button', { name: 'Unlock Video 1' }).click();
  await body.focus();
  await page.keyboard.press('Control+d');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(2);
  await page.keyboard.press('Delete');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.keyboard.press('Control+z');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(2);
  await page.getByRole('button', { name: 'Add audio track' }).click();
  await expect(page.getByRole('button', { name: 'Mute Audio 1' })).toBeVisible();
  await page.getByRole('button', { name: 'Mute Audio 1' }).click();
  await saved(page);
  expect((await documentOf(page)).sequences[0]!.tracks.find((t) => t.kind === 'audio')!.muted).toBe(
    true,
  );
});
test('new/create, project list and manifest backup/restore keep projects separate', async ({
  page,
}) => {
  await setupClip(page);
  await rename(page, 'First film');
  await saved(page);
  const first = await documentOf(page);
  await projectsMenu(page);
  const download = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download manifest' }).click();
  const path = await (await download).path();
  if (!path) throw new Error('No manifest download.');
  await page.getByRole('button', { name: 'New project', exact: true }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(0);
  await rename(page, 'Second film');
  await saved(page);
  await page.getByLabel('Stored project').selectOption(first.id);
  await page.getByRole('button', { name: 'Open project', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue('First film');
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await page.reload();
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue('First film');
  await projectsMenu(page);
  await page.getByLabel('Restore manifest').setInputFiles(path);
  await saved(page);
  await expect
    .poll(async () => await page.getByLabel('Stored project').locator('option').count())
    .toBe(4);
});
test('invalid manifests fail safely without replacing the document', async ({ page }) => {
  await setupClip(page);
  const before = await documentOf(page);
  await projectsMenu(page);
  for (const text of ['{', '{"format":"clipcraft","schemaVersion":90}', '{"__proto__":{}}']) {
    await page.getByLabel('Restore manifest').setInputFiles({
      name: 'bad.clipcraft.json',
      mimeType: 'application/json',
      buffer: Buffer.from(text),
    });
    await expect(page.getByRole('alert')).toBeVisible();
    expect(await documentOf(page)).toEqual(before);
    await page.getByRole('button', { name: 'Dismiss error' }).click();
  }
});
test('corrupt current snapshot preserves bytes and offers explicit valid prior recovery', async ({
  page,
}) => {
  await setupClip(page);
  await rename(page, 'Latest name');
  await saved(page);
  await editStored(page, 'corrupt');
  await page.reload();
  await expect(page.getByRole('alert')).toContainText('Current snapshot is invalid');
  await projectsMenu(page);
  await page.getByLabel('Stored project').selectOption({ index: 1 });
  await page.getByRole('button', { name: 'Recover prior snapshot' }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await expect(page.getByRole('alert')).toContainText('Recovered prior');
  await saved(page);
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
});
test('missing byte bindings preserve clips; hash/metadata relink restores availability', async ({
  page,
}) => {
  await setupClip(page);
  const before = await documentOf(page);
  await editStored(page, 'missing');
  await page.reload();
  await expect(page.getByText('Missing media · edits preserved')).toBeVisible();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  expect(await documentOf(page)).toEqual(before);
  await page.getByLabel('Relink blue-vp8.webm').setInputFiles(fixture);
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
  await page.reload();
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
});
test('quota failure keeps prior snapshot and exposes unsaved state; manual retry succeeds', async ({
  page,
}) => {
  await setupClip(page);
  const before = await documentOf(page);
  await page.evaluate(() => {
    const put = IDBObjectStore.prototype.put;
    Object.defineProperty(window, 'restoreStoragePut', {
      configurable: true,
      value: () => {
        IDBObjectStore.prototype.put = put;
      },
    });
    IDBObjectStore.prototype.put = function (...args: Parameters<IDBObjectStore['put']>) {
      if (this.name === 'projects')
        throw new DOMException('Injected quota exhaustion', 'QuotaExceededError');
      return put.apply(this, args);
    };
  });
  await rename(page, 'Unsaved quota edit');
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Save failed');
  await expect(page.getByRole('alert')).toContainText('Download a manifest');
  expect(await documentOf(page)).toEqual(before);
  await page.evaluate(() => {
    const restore = Reflect.get(window, 'restoreStoragePut') as () => void;
    restore();
  });
  await projectsMenu(page);
  await page.getByRole('button', { name: 'Save project', exact: true }).click();
  await saved(page);
  expect((await documentOf(page)).name).toBe('Unsaved quota edit');
  await page.reload();
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue(
    'Unsaved quota edit',
  );
});
test('revision CAS prevents a second tab silently overwriting a saved project', async ({
  page,
  context,
}) => {
  await setupClip(page);
  const other = await context.newPage();
  await other.goto('/');
  await expect(other.getByTestId('timeline-clip')).toHaveCount(1);
  await rename(page, 'Winning tab');
  await saved(page);
  await rename(other, 'Stale tab');
  await expect(other.getByRole('alert')).toContainText('Another tab changed');
  await expect(other.getByRole('status', { name: 'Save status' })).toHaveText('Save failed');
  expect((await documentOf(page)).name).toBe('Winning tab');
  await projectsMenu(other);
  other.once('dialog', (dialog) => void dialog.accept());
  await other.getByRole('button', { name: 'Discard unsaved and reopen' }).click();
  await expect(other.getByRole('textbox', { name: 'Project name' })).toHaveValue('Winning tab');
  await saved(other);
});
test('invalid/oversized media never creates a fake asset or timeline clip', async ({ page }) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  for (const [name, buffer] of [
    ['bad.webm', Buffer.from('bad')],
    ['big.webm', Buffer.alloc(10 * 1024 * 1024 + 1)],
  ] as const) {
    await page
      .getByLabel('Choose media file')
      .setInputFiles({ name, mimeType: 'video/webm', buffer });
    await expect(page.getByRole('alert')).toBeVisible();
    await expect(page.getByTestId('timeline-clip')).toHaveCount(0);
    await expect(page.getByRole('button', { name: /Add .* at playhead/ })).toHaveCount(0);
    await page.getByRole('button', { name: 'Dismiss error' }).click();
  }
});
function waveFixture() {
  const data = Buffer.alloc(44 + 48000 * 2);
  data.write('RIFF', 0);
  data.writeUInt32LE(data.length - 8, 4);
  data.write('WAVEfmt ', 8);
  data.writeUInt32LE(16, 16);
  data.writeUInt16LE(1, 20);
  data.writeUInt16LE(1, 22);
  data.writeUInt32LE(48000, 24);
  data.writeUInt32LE(96000, 28);
  data.writeUInt16LE(2, 32);
  data.writeUInt16LE(16, 34);
  data.write('data', 36);
  data.writeUInt32LE(96000, 40);
  for (let i = 0; i < 48000; i++)
    data.writeInt16LE(Math.round(Math.sin((i * 2 * Math.PI * 440) / 48000) * 4000), 44 + i * 2);
  return data;
}
test('real PCM audio metadata creates a compatible audio clip with durable original bytes', async ({
  page,
}) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  await page
    .getByLabel('Choose media file')
    .setInputFiles({ name: 'owned-tone.wav', mimeType: 'audio/wav', buffer: waveFixture() });
  await page.getByRole('button', { name: 'Add owned-tone.wav at playhead' }).click();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await saved(page);
  const p = await documentOf(page);
  expect(p.assets[0]!.streams[0]!.kind).toBe('audio');
  expect(p.sequences[0]!.clips[0]!.durationFrames).toBe(30);
  expect(p.sequences[0]!.tracks[0]!.kind).toBe('audio');
  await page.reload();
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
});
test('bounded IndexedDB Blob fallback works when OPFS is unavailable', async ({ page }) => {
  await page.addInitScript(() => {
    Object.defineProperty(navigator.storage, 'getDirectory', {
      configurable: true,
      value: undefined,
    });
  });
  await setupClip(page);
  expect(
    await page.evaluate(async () => {
      const db = await new Promise<IDBDatabase>((resolve) => {
        const r = indexedDB.open('clipcraft-v1');
        r.onsuccess = () => resolve(r.result);
      });
      const rows = await new Promise<{ blob: Blob; path: string | null }[]>((resolve) => {
        const r = db.transaction('bindings').objectStore('bindings').getAll();
        r.onsuccess = () => resolve(r.result);
      });
      db.close();
      return rows[0]?.blob instanceof Blob && rows[0]?.path === null;
    }),
  ).toBe(true);
  await page.reload();
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
});
test('pointer cancellation discards the preview and cross-track drop preserves source mapping', async ({
  page,
}) => {
  await setupClip(page);
  await page.getByRole('button', { name: 'Add video track' }).click();
  await saved(page);
  const before = await documentOf(page);
  const body = page.getByRole('button', { name: 'Select blue-vp8.webm video clip' });
  const box = (await body.boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 80, box.y + 20);
  await body.dispatchEvent('pointercancel', { pointerId: 1 });
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '0');
  expect((await documentOf(page)).revision).toBe(before.revision);
  const target = page.locator('[data-track-id]').first();
  const lane = (await target.boundingBox())!;
  await page.mouse.move(box.x + 20, box.y + 20);
  await page.mouse.down();
  await page.mouse.move(box.x + 80, lane.y + 25);
  await page.mouse.up();
  await expect(page.getByTestId('timeline-clip')).toHaveAttribute('data-start', '20');
  await saved(page);
  const after = await documentOf(page);
  expect(after.sequences[0]!.clips[0]!.trackId).not.toBe(before.sequences[0]!.clips[0]!.trackId);
  expect(after.sequences[0]!.clips[0]!.sourceIn).toEqual(before.sequences[0]!.clips[0]!.sourceIn);
});

test('asset ID reuse with a different hash cannot replace another project original', async ({
  page,
}) => {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  const bytes = waveFixture();
  await page
    .getByLabel('Choose media file')
    .setInputFiles({ name: 'owned-tone.wav', mimeType: 'audio/wav', buffer: bytes });
  await page.getByRole('button', { name: 'Add owned-tone.wav at playhead' }).click();
  await saved(page);
  const first = await documentOf(page);
  const changed = Buffer.from(bytes);
  changed.writeInt16LE(1, 44);
  const altered = {
    ...first,
    name: 'Second content hash',
    assets: first.assets.map((a) => ({
      ...a,
      hash: createHash('sha256').update(changed).digest('hex'),
    })),
  };
  await projectsMenu(page);
  await page.getByLabel('Restore manifest').setInputFiles({
    name: 'second.clipcraft.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(altered)),
  });
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue(
    'Second content hash',
  );
  await expect(page.getByText('Missing media · edits preserved')).toBeVisible();
  await page
    .getByLabel('Relink owned-tone.wav')
    .setInputFiles({ name: 'owned-tone.wav', mimeType: 'audio/wav', buffer: changed });
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
  await saved(page);
  await page.getByLabel('Stored project').selectOption(first.id);
  await page.getByRole('button', { name: 'Open project', exact: true }).click();
  await expect(page.getByRole('textbox', { name: 'Project name' })).toHaveValue(first.name);
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
  await expect(page.getByTestId('timeline-clip')).toHaveCount(1);
});
