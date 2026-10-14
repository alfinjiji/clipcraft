import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { resolve } from 'node:path';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { execFileSync } from 'node:child_process';
import type { Project } from '@clipcraft/project-schema';
const ffmpeg = process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg';
async function stored(page: Page): Promise<Project> {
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
            resolve(JSON.parse(q.result[0].current));
            db.close();
          };
          q.onerror = () => reject(q.error);
        };
      }),
  );
}
async function prop(page: Page, label: string, value: string) {
  const input = page.getByLabel(label, { exact: true });
  await input.fill(value);
  await input.press('Tab');
}
async function seek(page: Page, frame: number) {
  await page.getByLabel('Seek frame').fill(String(frame));
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  const revision = (await stored(page)).revision;
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', String(frame));
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
    'data-revision',
    String(revision),
  );
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
}
async function pixel(page: Page, x: number, y: number) {
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
    'data-revision',
    String((await stored(page)).revision),
  );
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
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
async function image(page: Page, name: string) {
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
  await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
  await seek(page, 0);
}
test('real transparent PNG composition, transform/history, persistence and missing-image relink', async ({
  page,
}) => {
  await image(page, 'overlay-alpha.png');
  let p = await pixel(page, 0.25, 0.5);
  expect(p[0]).toBeGreaterThan(110);
  expect(p[0]).toBeLessThan(130);
  expect((await pixel(page, 0.05, 0.5))[0]).toBeLessThan(3);
  await page
    .getByRole('button', { name: 'Select overlay-alpha.png image clip', exact: true })
    .click();
  await prop(page, 'Opacity', '0.5');
  p = await pixel(page, 0.25, 0.5);
  expect(p[0]).toBeLessThan(70);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await seek(page, 0);
  expect((await pixel(page, 0.25, 0.5))[0]).toBeGreaterThan(110);
  await expect.poll(async () => (await stored(page)).schemaVersion).toBe(3);
  await page.reload();
  await seek(page, 0);
  expect((await pixel(page, 0.25, 0.5))[0]).toBeGreaterThan(110);
  await page.evaluate(
    () =>
      new Promise<void>((resolve, reject) => {
        const r = indexedDB.open('clipcraft-v1', 2);
        r.onsuccess = () => {
          const db = r.result,
            tx = db.transaction('bindings', 'readwrite');
          tx.objectStore('bindings').clear();
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => reject(tx.error);
        };
      }),
  );
  await page.reload();
  await expect(page.getByText('Missing media · edits preserved')).toBeVisible();
  await page
    .getByLabel('Relink overlay-alpha.png')
    .setInputFiles(resolve('tests/fixtures/overlay-alpha.png'));
  await expect(page.getByText('Missing media · edits preserved')).toHaveCount(0);
  await seek(page, 0);
  expect((await pixel(page, 0.25, 0.5))[0]).toBeGreaterThan(110);
});
test('EXIF JPEG orientation is applied exactly once before dimensions/storage/composition', async ({
  page,
}) => {
  await image(page, 'oriented.jpg');
  await expect(page.locator('.asset-card')).toContainText('40 × 80');
  expect((await pixel(page, 0.5, 0.25))[0]).toBeGreaterThan(200);
  expect((await pixel(page, 0.5, 0.75))[2]).toBeGreaterThan(200);
  await page.reload();
  await seek(page, 0);
  expect((await pixel(page, 0.5, 0.25))[0]).toBeGreaterThan(200);
});
test('titles and imported captions survive edits/history/reload and sidecar export with exact cue boundaries', async ({
  page,
}) => {
  await page.goto('/');
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  await page.getByLabel('New title text').fill('ClipCraft Café');
  await page.getByRole('button', { name: 'Add title at playhead' }).click();
  await seek(page, 0);
  await page.getByLabel('Text font').selectOption('noto-sans-bold');
  await prop(page, 'Text box height', '350');
  await page.getByLabel('Clip text').fill('Owned title');
  await page.getByLabel('Clip text').press('Tab');
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await expect(page.getByLabel('Clip text')).toHaveValue('ClipCraft Café');
  await page.getByRole('button', { name: 'Redo', exact: true }).click();
  await page.getByRole('tab', { name: 'Captions', exact: true }).click();
  await page
    .getByLabel('Choose caption file')
    .setInputFiles(resolve('tests/fixtures/manual-captions.srt'));
  await expect(page.getByRole('dialog', { name: 'Confirm caption import' })).toContainText(
    '2 cues, 0 rounded',
  );
  await page.getByRole('button', { name: 'Confirm caption import' }).click();
  await seek(page, 15);
  await expect.poll(async () => (await stored(page)).sequences[0]!.clips.length).toBe(3);
  const p = await stored(page);
  expect(
    p.sequences[0]!.clips.filter((c) => c.kind === 'caption').map((c) => [
      c.startFrame,
      c.durationFrames,
    ]),
  ).toEqual([
    [15, 30],
    [45, 45],
  ]);
  const event = page.waitForEvent('download');
  await page.getByRole('button', { name: 'Download WebVTT' }).click();
  const download = await event;
  const path = await download.path();
  expect(path).not.toBeNull();
  const { readFile } = await import('node:fs/promises');
  expect(await readFile(path!, 'utf8')).toContain('00:00:00.500 --> 00:00:01.500');
  await page.reload();
  await seek(page, 45);
  await expect.poll(async () => (await stored(page)).sequences[0]!.clips.length).toBe(3);
  await page
    .getByRole('button', { name: 'Select Caption caption clip', exact: true })
    .first()
    .click();
  await page.getByLabel('Clip text').fill('😀');
  await page.getByLabel('Clip text').press('Tab');
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'Unqualified text character U+1F600',
  );
});
test('actual title/image/caption burn-in exports and independently decodes with preview parity', async ({
  page,
  context,
}, testInfo) => {
  test.setTimeout(180000);
  await page.goto('/');
  await expect(page.getByRole('button', { name: 'Import media', exact: true })).toBeEnabled();
  for (const name of ['av-h264-aac.mp4', 'av-vp8-opus.webm', 'tone.mp3', 'mono-44100.wav']) {
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  }
  await expect(page.getByTestId('timeline-clip')).toHaveCount(6);
  await page
    .getByLabel('Choose media file')
    .setInputFiles(resolve('tests/fixtures/overlay-alpha.png'));
  await page.getByRole('button', { name: 'Add overlay-alpha.png at playhead' }).click();
  await page
    .getByRole('button', { name: 'Select overlay-alpha.png image clip', exact: true })
    .click();
  await prop(page, 'Clip end frame', '90');
  await prop(page, 'Opacity', '0.65');
  await prop(page, 'Scale X', '0.7');
  await prop(page, 'Scale Y', '0.7');
  await prop(page, 'Rotation (radians)', '0.12');
  await prop(page, 'Crop left', '0.05');
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  await page.getByLabel('New title text').fill('ClipCraft Café');
  await page.getByRole('button', { name: 'Add title at playhead' }).click();
  await page.getByRole('tab', { name: 'Captions', exact: true }).click();
  await page
    .getByLabel('Choose caption file')
    .setInputFiles(resolve('tests/fixtures/manual-captions.srt'));
  await page.getByRole('button', { name: 'Confirm caption import' }).click();
  await seek(page, 30);
  const snapshot = await stored(page);
  expect(snapshot.sequences[0]!.clips.filter((c) => c.kind === 'video')).toHaveLength(2);
  expect(snapshot.sequences[0]!.clips.filter((c) => c.kind === 'audio')).toHaveLength(4);
  expect(snapshot.sequences[0]!.clips).toHaveLength(10);
  const lab = await context.newPage();
  let independent;
  try {
    await lab.goto('/qualification.html');
    independent = await lab.evaluate(async (project) => {
      const result = await window.clipcraftExportReference(
        project,
        [0, 14, 15, 29, 30, 44, 45, 89],
        160,
        90,
        144000,
      );
      return {
        frames: result.frames.map((f) => ({ frame: f.frame, rgba: Array.from(f.rgba) })),
        pcm: Array.from(result.pcm),
      };
    }, snapshot);
  } finally {
    await lab.close();
  }
  const reference = await page.locator('.preview-frame canvas').evaluate((c: HTMLCanvasElement) => {
    const d = document.createElement('canvas');
    d.width = 160;
    d.height = 90;
    const x = d.getContext('2d')!;
    x.drawImage(c, 0, 0, 160, 90);
    return Array.from(x.getImageData(0, 0, 160, 90).data);
  });
  await page.screenshot({ path: testInfo.outputPath('m5-static-workspace.png') });
  await page.getByRole('button', { name: 'Export video', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({ timeout: 60000 });
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
    timeout: 90000,
  });
  const event = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download video' }).click();
  const download = await event,
    directory = await mkdtemp(resolve(tmpdir(), 'clipcraft-m5-output-')),
    file = resolve(directory, 'output.webm');
  await download.saveAs(file);
  try {
    const rgb = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        file,
        '-vf',
        'select=eq(n\\,30),scale=160:90',
        '-frames:v',
        '1',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgb24',
        '-',
      ],
      { maxBuffer: 1024 ** 2 },
    );
    let sum = 0;
    for (let i = 0; i < 160 * 90; i++)
      for (let c = 0; c < 3; c++) sum += Math.abs(rgb[i * 3 + c]! - reference[i * 4 + c]!);
    expect(sum / (160 * 90 * 3)).toBeLessThanOrEqual(8);
    execFileSync(ffmpeg, ['-v', 'error', '-i', file, '-f', 'null', '-']);
    for (const frame of independent.frames) {
      const output = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-i',
          file,
          '-vf',
          `select=eq(n\\,${frame.frame}),scale=160:90`,
          '-frames:v',
          '1',
          '-f',
          'rawvideo',
          '-pix_fmt',
          'rgb24',
          '-',
        ],
        { maxBuffer: 1024 ** 2 },
      );
      let error = 0;
      for (let pixel = 0; pixel < 160 * 90; pixel++)
        for (let channel = 0; channel < 3; channel++)
          error += Math.abs(output[pixel * 3 + channel]! - frame.rgba[pixel * 4 + channel]!);
      console.log('m5-independent-frame', frame.frame, error / (160 * 90 * 3));
      expect(error / (160 * 90 * 3)).toBeLessThanOrEqual(8);
    }
    const pcm = execFileSync(
      ffmpeg,
      ['-v', 'error', '-i', file, '-map', '0:a:0', '-f', 'f32le', '-ac', '2', '-ar', '48000', '-'],
      { maxBuffer: 16 * 1024 ** 2 },
    );
    expect(Math.abs(pcm.length / 8 - 144000)).toBeLessThan(1600);
    let audioError = 0;
    for (let i = 0; i < Math.min(independent.pcm.length, pcm.length / 4); i++)
      audioError += Math.abs(pcm.readFloatLE(i * 4) - independent.pcm[i]!);
    console.log('m5-independent-pcm', audioError / independent.pcm.length);
    expect(audioError / independent.pcm.length).toBeLessThan(0.01);
    await testInfo.attach('owned-workspace', {
      path: testInfo.outputPath('m5-static-workspace.png'),
      contentType: 'image/png',
    });
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
test('version-1 stored snapshots migrate in memory and persist version 3 only after explicit save', async ({
  page,
}) => {
  await page.goto('/');
  await image(page, 'oriented.jpg');
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await page.evaluate(
    () =>
      new Promise<void>((resolve, reject) => {
        const r = indexedDB.open('clipcraft-v1', 2);
        r.onsuccess = () => {
          const db = r.result,
            tx = db.transaction('projects', 'readwrite'),
            store = tx.objectStore('projects'),
            q = store.getAll();
          q.onsuccess = () => {
            const row = q.result[0],
              project = JSON.parse(row.current);
            project.schemaVersion = 1;
            delete project.sequences[0].captionStyles;
            delete project.sequences[0].transitions;
            for (const clip of project.sequences[0].clips) delete clip.visualEffects;
            store.put({ ...row, current: JSON.stringify(project) });
          };
          tx.oncomplete = () => {
            db.close();
            resolve();
          };
          tx.onerror = () => reject(tx.error);
        };
      }),
  );
  const legacy = await stored(page);
  expect(legacy.schemaVersion).toBe(1);
  await page.reload();
  await expect(page.getByRole('alert')).toContainText('upgraded in memory');
  await seekLegacy(page);
  expect((await stored(page)).schemaVersion).toBe(1);
  expect((await stored(page)).revision).toBe(legacy.revision);
  await page.getByText('Projects', { exact: true }).click();
  await page.getByRole('button', { name: 'Save project', exact: true }).click();
  await expect.poll(async () => (await stored(page)).schemaVersion).toBe(3);
  const current = await stored(page);
  expect(current.assets).toEqual(legacy.assets);
  expect(current.revision).toBe(legacy.revision + 1);
  expect(
    current.sequences[0]!.clips.map(({ visualEffects, ...clip }) => {
      expect(visualEffects).toEqual({
        preset: null,
        brightness: null,
        contrast: null,
        saturation: null,
        blur: null,
        fadeIn: null,
        fadeOut: null,
      });
      return clip;
    }),
  ).toEqual(legacy.sequences[0]!.clips);
  expect(current.sequences[0]!.transitions).toEqual([]);
});
async function seekLegacy(page: Page) {
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '0');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
}
test('a bundled font failure blocks text preview without substituting a system font', async ({
  page,
  context,
}) => {
  await context.route('**/*NotoSans-Regular*.ttf*', (route) =>
    route.request().resourceType() === 'fetch'
      ? route.fulfill({ status: 200, body: 'corrupted owned qualification response' })
      : route.continue(),
  );
  await page.goto('/');
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  await page.getByLabel('New title text').fill('Owned text');
  await page.getByRole('button', { name: 'Add title at playhead' }).click();
  await expect(page.getByRole('alert', { name: 'Playback status' })).toContainText(
    'identity verification',
  );
  await page.getByRole('button', { name: 'Export video', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({ timeout: 60000 });
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('error', {
    timeout: 60000,
  });
  await expect(page.getByRole('link', { name: 'Download video' })).toHaveCount(0);
});
test('title glyph geometry agrees with an independent loaded-font Canvas reference', async ({
  page,
}) => {
  let fontUrl = '';
  page.on('request', (request) => {
    if (request.url().includes('NotoSans-Regular') && request.url().includes('.ttf'))
      fontUrl = request.url();
  });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  await page.getByLabel('New title text').fill('ClipCraft Café');
  await page.getByRole('button', { name: 'Add title at playhead' }).click();
  await seek(page, 0);
  expect(fontUrl).not.toBe('');
  const result = await page
    .locator('.preview-frame canvas')
    .evaluate(async (c: HTMLCanvasElement, url: string) => {
      const font = await new FontFace(
        'OwnedIndependent',
        await (await fetch(url)).arrayBuffer(),
      ).load();
      document.fonts.add(font);
      const reference = document.createElement('canvas');
      reference.width = c.width;
      reference.height = c.height;
      const x = reference.getContext('2d')!;
      // Independent sequence-space glyph layout, rasterized at the same native
      // bitmap boundary. Direct opaque-canvas text uses a different antialias path.
      const glyphs = document.createElement('canvas');
      const axis = Math.max(c.width, c.height);
      glyphs.width = Math.round((1920 * axis) / 1920);
      glyphs.height = Math.round((1080 * axis) / 1920);
      const glyph = glyphs.getContext('2d')!;
      glyph.scale(glyphs.width / 1920, glyphs.height / 1080);
      glyph.font = '68px OwnedIndependent';
      glyph.textAlign = 'center';
      glyph.textBaseline = 'top';
      glyph.fillStyle = '#ffffff';
      glyph.fillText('ClipCraft Café', 960, 378);
      x.fillStyle = '#000000';
      x.fillRect(0, 0, c.width, c.height);
      const scale = Math.min(c.width / 1920, c.height / 1080);
      x.drawImage(
        glyphs,
        (c.width - 1920 * scale) / 2,
        (c.height - 1080 * scale) / 2,
        1920 * scale,
        1080 * scale,
      );
      const bounds = (data: Uint8ClampedArray) => {
        let left = c.width,
          top = c.height,
          right = 0,
          bottom = 0,
          count = 0;
        for (let y = 0; y < c.height; y++)
          for (let px = 0; px < c.width; px++)
            if (data[(y * c.width + px) * 4]! > 180) {
              left = Math.min(left, px);
              right = Math.max(right, px);
              top = Math.min(top, y);
              bottom = Math.max(bottom, y);
              count++;
            }
        return { left, right, top, bottom, count };
      };
      const actual = bounds(c.getContext('2d')!.getImageData(0, 0, c.width, c.height).data),
        expected = bounds(x.getImageData(0, 0, c.width, c.height).data);
      document.fonts.delete(font);
      return { actual, expected, width: c.width, height: c.height };
    }, fontUrl);
  console.log('independent-glyph-reference', JSON.stringify(result));
  expect(result.expected.count).toBeGreaterThan(0);
  expect(
    Math.abs(result.actual.count - result.expected.count) / result.expected.count,
  ).toBeLessThan(0.05);
  for (const key of ['left', 'right', 'top', 'bottom'] as const)
    expect(Math.abs(result.actual[key] - result.expected[key])).toBeLessThanOrEqual(3);
});
for (const { ratio, format } of [
  { ratio: '9:16', format: 'WebM · VP9/Opus · 1080 × 1920' },
  { ratio: '1:1', format: 'WebM · VP9/Opus · 1080 × 1080' },
  { ratio: '16:9', format: 'MP4 · H.264 · 1280 × 720' },
] as const)
  test(`static title/image exports ${ratio} ${format} with independent pixel parity`, async ({
    page,
  }) => {
    test.setTimeout(180000);
    await image(page, 'oriented.jpg');
    await page.getByRole('button', { name: 'Select oriented.jpg image clip', exact: true }).click();
    await prop(page, 'Clip end frame', '30');
    await page.getByLabel('Preview aspect ratio').selectOption(ratio);
    await page.getByRole('tab', { name: 'Text', exact: true }).click();
    await page.getByLabel('New title text').fill('Owned title');
    await page.getByRole('button', { name: 'Add title at playhead' }).click();
    await prop(page, 'Clip end frame', '30');
    await seek(page, 0);
    const dimensions =
      ratio === '9:16'
        ? { width: 90, height: 160 }
        : ratio === '1:1'
          ? { width: 100, height: 100 }
          : { width: 160, height: 90 };
    const reference = await page
      .locator('.preview-frame canvas')
      .evaluate((c: HTMLCanvasElement, { width, height }) => {
        const d = document.createElement('canvas');
        d.width = width;
        d.height = height;
        const x = d.getContext('2d')!;
        x.drawImage(c, 0, 0, width, height);
        return Array.from(x.getImageData(0, 0, width, height).data);
      }, dimensions);
    await page.getByRole('button', { name: 'Export video', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
      timeout: 60000,
    });
    const option = page.getByLabel('Export configuration').locator('option').filter({
      hasText: format,
    });
    await page
      .getByLabel('Export configuration')
      .selectOption((await option.getAttribute('value'))!);
    await page.getByRole('button', { name: 'Start export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
      timeout: 90000,
    });
    const event = page.waitForEvent('download');
    await page.getByRole('link', { name: 'Download video' }).click();
    const file = await (await event).path();
    const rgb = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        file!,
        '-vf',
        `scale=${dimensions.width}:${dimensions.height}`,
        '-frames:v',
        '1',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgb24',
        '-',
      ],
      { maxBuffer: 1024 ** 2 },
    );
    let sum = 0;
    for (let i = 0; i < dimensions.width * dimensions.height; i++)
      for (let c = 0; c < 3; c++) sum += Math.abs(rgb[i * 3 + c]! - reference[i * 4 + c]!);
    expect(sum / (dimensions.width * dimensions.height * 3)).toBeLessThanOrEqual(8);
  });
test('title controls support narrow layouts and keep editing shortcuts inside text inputs', async ({
  page,
}) => {
  await page.setViewportSize({ width: 700, height: 900 });
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/');
  await page.getByRole('tab', { name: 'Text', exact: true }).click();
  const draft = page.getByLabel('New title text');
  await draft.fill('Owned\nMultiline title');
  await draft.press('Tab');
  await expect(page.getByRole('button', { name: 'Add title at playhead' })).toBeFocused();
  await page.keyboard.press('Enter');
  await seek(page, 0);
  const content = page.getByLabel('Clip text');
  await content.scrollIntoViewIfNeeded();
  await expect(content).toBeVisible();
  await content.focus();
  await content.press('End');
  await content.press('Space');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  expect((await stored(page)).sequences[0]!.clips).toHaveLength(1);
  await content.press('Tab');
  await seek(page, 0);
  await expect(page.getByLabel('Text font')).toBeVisible();
  await page.getByLabel('Text font').selectOption('noto-sans-bold');
  await seek(page, 0);
});
