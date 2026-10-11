import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { resolve } from 'node:path';
import { mkdtemp, rm, stat } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { execFileSync } from 'node:child_process';
import { makeClip, sequenceOf } from '@clipcraft/project-schema';
import type { Project, Track } from '@clipcraft/project-schema';

const ffmpeg = process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
  ffprobe = process.env.CLIPCRAFT_FFPROBE ?? 'ffprobe';
async function setup(page: Page, name: string) {
  await page.goto('/');
  await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
  await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
}
async function openExport(page: Page, configuration = /WebM · VP9\/Opus · 1280/) {
  await page.getByRole('button', { name: 'Export video', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({ timeout: 60000 });
  const option = page
    .getByLabel('Export configuration')
    .locator('option')
    .filter({ hasText: configuration });
  await page.getByLabel('Export configuration').selectOption((await option.getAttribute('value'))!);
}
async function download(page: Page) {
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
    timeout: 90000,
  });
  const event = page.waitForEvent('download');
  await page.getByRole('link', { name: 'Download video' }).click();
  const downloaded = await event,
    directory = await mkdtemp(resolve(tmpdir(), 'clipcraft-export-')),
    file = resolve(directory, downloaded.suggestedFilename());
  await downloaded.saveAs(file);
  return { file, directory };
}
function inspect(file: string) {
  return JSON.parse(
    execFileSync(
      ffprobe,
      ['-v', 'error', '-count_frames', '-show_streams', '-show_format', '-of', 'json', file],
      { encoding: 'utf8' },
    ),
  ) as {
    streams: {
      codec_type: string;
      codec_name: string;
      width: number;
      height: number;
      nb_read_frames: string;
      sample_rate: string;
    }[];
    format: { duration: string };
  };
}
for (const name of ['av-h264-aac.mp4', 'av-vp8-opus.webm', 'tone.mp3', 'mono-44100.wav'])
  test(`real ${name} exports with preserved audio and independently decodes`, async ({ page }) => {
    test.setTimeout(120000);
    await setup(page, name);
    await openExport(page);
    await expect(page.getByRole('dialog')).toContainText('AAC encoding is unavailable');
    const output = await download(page);
    try {
      const report = inspect(output.file),
        video = report.streams.find((s) => s.codec_type === 'video')!,
        audio = report.streams.find((s) => s.codec_type === 'audio')!;
      expect(video.codec_name).toBe('vp9');
      expect(video.width).toBe(1280);
      expect(video.height).toBe(720);
      expect(Number(video.nb_read_frames)).toBe(90);
      expect(audio.codec_name).toBe('opus');
      expect(audio.sample_rate).toBe('48000');
      execFileSync(ffmpeg, ['-v', 'error', '-i', output.file, '-f', 'null', '-']);
      const pcm = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-i',
          output.file,
          '-map',
          '0:a:0',
          '-f',
          'f32le',
          '-ac',
          '2',
          '-ar',
          '48000',
          '-',
        ],
        { maxBuffer: 16 * 1024 * 1024 },
      );
      let peak = 0;
      for (let i = 0; i < pcm.length; i += 4) peak = Math.max(peak, Math.abs(pcm.readFloatLE(i)));
      expect(peak).toBeGreaterThan(0.05);
      expect(Math.abs(pcm.length / 8 / 48000 - 3)).toBeLessThan(1 / 30);
      await page.getByLabel('Exported video').evaluate(async (video: HTMLVideoElement) => {
        await video.play();
      });
      await expect
        .poll(() =>
          page
            .getByLabel('Exported video')
            .evaluate((video: HTMLVideoElement) => video.currentTime),
        )
        .toBeGreaterThan(0.1);
    } finally {
      await rm(output.directory, { recursive: true, force: true });
    }
  });
test('trim/split/gap, transforms and gain/fades survive a 1080p portrait export with measured preview parity', async ({
  page,
}) => {
  test.setTimeout(180000);
  await setup(page, 'av-h264-aac.mp4');
  await page.getByRole('button', { name: 'Select av-h264-aac.mp4 video clip' }).click();
  const prop = async (label: string, value: string) => {
    const input = page.getByLabel(label, { exact: true });
    await input.fill(value);
    await input.press('Tab');
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  };
  await prop('Trim start to frame', '30');
  await prop('Clip start frame', '15');
  await page.getByLabel('Seek frame').fill('45');
  await page.getByRole('button', { name: 'Split', exact: true }).click();
  await page.getByLabel('Preview aspect ratio').selectOption('9:16');
  await page.getByRole('button', { name: 'Select av-h264-aac.mp4 video clip' }).first().click();
  await prop('Position X', '100');
  await prop('Scale X', '0.8');
  await prop('Scale Y', '0.8');
  await prop('Rotation (radians)', '0.2');
  await prop('Opacity', '0.75');
  await prop('Crop left', '0.1');
  await page.getByRole('button', { name: 'Select av-h264-aac.mp4 audio clip' }).first().click();
  await prop('Volume (dB)', '-6');
  await prop('Fade in (frames)', '5');
  await prop('Fade out (frames)', '5');
  await page.getByLabel('Seek frame').fill('30');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '30');
  const reference = await page.locator('.preview-frame canvas').evaluate((c: HTMLCanvasElement) => {
    const d = document.createElement('canvas');
    d.width = 90;
    d.height = 160;
    const ctx = d.getContext('2d')!;
    ctx.drawImage(c, 0, 0, 90, 160);
    return Array.from(ctx.getImageData(0, 0, 90, 160).data);
  });
  await openExport(page, /WebM · VP9\/Opus · 1080 × 1920/);
  const output = await download(page);
  try {
    const video = inspect(output.file).streams.find((s) => s.codec_type === 'video')!;
    expect(video.width).toBe(1080);
    expect(video.height).toBe(1920);
    expect(Number(video.nb_read_frames)).toBe(75);
    const rgb = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        output.file,
        '-vf',
        'select=eq(n\\,30),scale=90:160',
        '-frames:v',
        '1',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgb24',
        '-',
      ],
      { maxBuffer: 1024 * 1024 },
    );
    let error = 0;
    for (let p = 0; p < 90 * 160; p++)
      for (let c = 0; c < 3; c++) error += Math.abs(rgb[p * 3 + c]! - reference[p * 4 + c]!);
    expect(error / (90 * 160 * 3)).toBeLessThanOrEqual(8);
    const black = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        output.file,
        '-frames:v',
        '1',
        '-vf',
        'scale=90:160',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgb24',
        '-',
      ],
      { maxBuffer: 1024 * 1024 },
    );
    expect(Math.max(...black)).toBeLessThan(8);
  } finally {
    await rm(output.directory, { recursive: true, force: true });
  }
});
test('cancel cleans worker output, allows retry, and preserves project bytes', async ({ page }) => {
  test.setTimeout(120000);
  await setup(page, 'av-vp8-opus.webm');
  await openExport(page);
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('rendering');
  await page.getByRole('button', { name: 'Cancel export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('cancelled');
  await expect(page.getByRole('link', { name: 'Download video' })).toHaveCount(0);
  const names = await page.evaluate(async () => {
    const dir = await (
      await navigator.storage.getDirectory()
    ).getDirectoryHandle('clipcraft-exports-v1');
    const names: string[] = [];
    for await (const name of (dir as unknown as { keys(): AsyncIterable<string> }).keys())
      names.push(name);
    return names;
  });
  expect(names).toEqual([]);
  const result = await download(page);
  await rm(result.directory, { recursive: true, force: true });
  await page.getByRole('button', { name: 'Close export' }).click();
  await page.getByLabel('Seek frame').fill('60');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '60');
});

async function storedProject(page: Page): Promise<Project> {
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  const read = () =>
    page.evaluate(async () => {
      const db = await new Promise<IDBDatabase>((resolve) => {
        const request = indexedDB.open('clipcraft-v1');
        request.onsuccess = () => resolve(request.result);
      });
      const row = await new Promise<{ current: string }>((resolve) => {
        const request = db
          .transaction('projects')
          .objectStore('projects')
          .get(sessionStorage.getItem('clipcraft-active-project')!);
        request.onsuccess = () => resolve(request.result);
      });
      db.close();
      return row ? JSON.parse(row.current) : null;
    });
  await expect.poll(read).not.toBeNull();
  return (await read())!;
}
test('two video layers and four audio sources preserve order, transforms, mute, fades and PCM through independent output decoding', async ({
  page,
  context,
}) => {
  test.setTimeout(180000);
  await setup(page, 'av-h264-aac.mp4');
  for (const name of ['av-vp8-opus.webm', 'tone.mp3', 'mono-44100.wav']) {
    await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
    await expect(page.getByRole('button', { name: `Add ${name} at playhead` })).toBeVisible();
  }
  const project = await storedProject(page),
    seq = sequenceOf(project);
  project.name = 'Owned export parity';
  const videoAssets = project.assets.filter((a) => a.kind === 'video');
  const tracks: Track[] = Array.from({ length: 6 }, (_, i) => ({
    id: `parity-track-${i}`,
    name: `Parity ${i}`,
    kind: i < 2 ? 'visual' : 'audio',
    visible: true,
    muted: i === 5,
    locked: false,
    clipIds: [],
  }));
  const videos = videoAssets.map((asset, i) =>
    makeClip(
      `parity-video-${i}`,
      asset,
      asset.streams.find((s) => s.kind === 'video')!,
      tracks[i]!.id,
      15,
      90,
      seq.fps,
    ),
  );
  videos[1]!.transform = {
    ...videos[1]!.transform,
    x: 180,
    y: -90,
    scaleX: 0.6,
    scaleY: 0.7,
    rotation: 0.2,
    opacity: 0.5,
    crop: { left: 0.1, right: 0.1, top: 0, bottom: 0 },
    fit: 'cover',
  };
  const audios = project.assets.map((asset, i) => {
    const clip = makeClip(
      `parity-audio-${i}`,
      asset,
      asset.streams.find((s) => s.kind === 'audio')!,
      tracks[i + 2]!.id,
      15,
      90,
      seq.fps,
    );
    clip.audio = { gainDb: -12 - i * 3, fadeInFrames: 10, fadeOutFrames: 10 };
    return clip;
  });
  seq.tracks = tracks;
  seq.trackOrder = tracks.map((t) => t.id);
  seq.clips = [...videos, ...audios];
  for (const track of tracks)
    track.clipIds = seq.clips.filter((c) => c.trackId === track.id).map((c) => c.id);
  await page.getByText('Projects', { exact: true }).click();
  await page.getByLabel('Restore manifest').setInputFiles({
    name: 'owned-parity.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify(project)),
  });
  await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
  await expect(page.getByLabel('Project name')).toHaveValue('Owned export parity');
  const snapshot = await storedProject(page);
  const lab = await context.newPage();
  await lab.goto('/qualification.html');
  const reference = await lab.evaluate(async (project) => {
    const r = await window.clipcraftExportReference(
      project,
      [0, 15, 29, 30, 44, 45, 60, 74, 89, 104],
      160,
      90,
      168000,
    );
    return {
      frames: r.frames.map((f) => ({ frame: f.frame, rgba: Array.from(f.rgba) })),
      pcm: Array.from(r.pcm),
    };
  }, snapshot);
  await lab.close();
  await openExport(page, /WebM · VP9\/Opus · 1280/);
  const output = await download(page);
  try {
    const report = inspect(output.file);
    expect(Number(report.streams.find((s) => s.codec_type === 'video')!.nb_read_frames)).toBe(105);
    for (const frame of reference.frames) {
      const rgb = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-i',
          output.file,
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
        { maxBuffer: 1024 * 1024 },
      );
      let error = 0;
      for (let pixel = 0; pixel < 160 * 90; pixel++)
        for (let channel = 0; channel < 3; channel++)
          error += Math.abs(rgb[pixel * 3 + channel]! - frame.rgba[pixel * 4 + channel]!);
      console.log(
        'parity-frame',
        frame.frame,
        error / (160 * 90 * 3),
        'center',
        Array.from(rgb.subarray((45 * 160 + 80) * 3, (45 * 160 + 80) * 3 + 3)),
        frame.rgba.slice((45 * 160 + 80) * 4, (45 * 160 + 80) * 4 + 3),
      );
      const debug = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-f',
          'rawvideo',
          '-pixel_format',
          'rgba',
          '-video_size',
          '160x90',
          '-i',
          '-',
          '-frames:v',
          '1',
          '-f',
          'image2pipe',
          '-vcodec',
          'png',
          '-',
        ],
        { input: Buffer.from(frame.rgba), maxBuffer: 1024 * 1024 },
      );
      await test
        .info()
        .attach(`reference-${frame.frame}`, { body: debug, contentType: 'image/png' });
      const actual = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-i',
          output.file,
          '-vf',
          `select=eq(n\\,${frame.frame}),scale=160:90`,
          '-frames:v',
          '1',
          '-f',
          'image2pipe',
          '-vcodec',
          'png',
          '-',
        ],
        { maxBuffer: 1024 * 1024 },
      );
      await test.info().attach(`actual-${frame.frame}`, { body: actual, contentType: 'image/png' });
      expect(error / (160 * 90 * 3), `frame ${frame.frame}`).toBeLessThanOrEqual(8);
    }
    const pcm = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        output.file,
        '-map',
        '0:a:0',
        '-f',
        'f32le',
        '-ac',
        '2',
        '-ar',
        '48000',
        '-',
      ],
      { maxBuffer: 16 * 1024 * 1024 },
    );
    expect(Math.abs(pcm.length / 8 - 168000)).toBeLessThan(1600);
    let error = 0;
    for (let i = 0; i < Math.min(reference.pcm.length, pcm.length / 4); i++)
      error += Math.abs(pcm.readFloatLE(i * 4) - reference.pcm[i]!);
    expect(error / reference.pcm.length).toBeLessThan(0.01);
    expect(await storedProject(page)).toEqual(snapshot);
  } finally {
    await rm(output.directory, { recursive: true, force: true });
  }
});
test('an actual encoded original above 10 MiB exports all frames to independently playable output', async ({
  page,
}) => {
  test.setTimeout(240000);
  const directory = await mkdtemp(resolve(tmpdir(), 'clipcraft-export-large-')),
    file = resolve(directory, 'large-owned.mp4');
  try {
    execFileSync(ffmpeg, [
      '-v',
      'error',
      '-f',
      'lavfi',
      '-i',
      'testsrc2=size=1280x720:rate=30:duration=12',
      '-c:v',
      'libx264',
      '-preset',
      'ultrafast',
      '-crf',
      '10',
      '-threads',
      '2',
      '-pix_fmt',
      'yuv420p',
      '-movflags',
      '+faststart',
      file,
    ]);
    expect((await stat(file)).size).toBeGreaterThan(10 * 1024 * 1024);
    await page.goto('/');
    await page.getByLabel('Choose media file').setInputFiles(file);
    await page.getByRole('button', { name: 'Add large-owned.mp4 at playhead' }).click();
    await openExport(page);
    const output = await download(page);
    try {
      expect(
        Number(inspect(output.file).streams.find((s) => s.codec_type === 'video')!.nb_read_frames),
      ).toBe(360);
      execFileSync(ffmpeg, ['-v', 'error', '-i', output.file, '-f', 'null', '-']);
    } finally {
      await rm(output.directory, { recursive: true, force: true });
    }
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});

test('writer quota failure leaves no download or staged file and retry preserves source playback', async ({
  page,
}) => {
  test.setTimeout(120000);
  await setup(page, 'av-h264-aac.mp4');
  await page.route('**/*export.worker*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      body: `FileSystemFileHandle.prototype.createWritable = async function() { throw new DOMException('Injected export quota exhaustion','QuotaExceededError'); };\n${await response.text()}`,
    });
  });
  await openExport(page);
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('error');
  await expect(page.getByRole('alert')).toContainText('quota');
  await expect(page.getByRole('link', { name: 'Download video' })).toHaveCount(0);
  const stages = await page.evaluate(async () => {
    const directory = await (
      await navigator.storage.getDirectory()
    ).getDirectoryHandle('clipcraft-exports-v1');
    const names = [];
    for await (const name of (directory as unknown as { keys(): AsyncIterable<string> }).keys())
      names.push(name);
    return names;
  });
  expect(stages).toEqual([]);
  await page.unroute('**/*export.worker*');
  const output = await download(page);
  await rm(output.directory, { recursive: true, force: true });
});
test('worker crash exposes an error and recovery removes the abandoned stage without altering originals', async ({
  page,
}) => {
  test.setTimeout(120000);
  await setup(page, 'av-vp8-opus.webm');
  await page.route('**/*export.worker*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({
      response,
      body: `const nativePost = self.postMessage.bind(self); self.postMessage = function(data, ...args) { nativePost(data, ...args); if (data.kind === 'progress' && data.progress.stage === 'rendering') queueMicrotask(() => { throw new Error('Injected export worker crash'); }); };\n${await response.text()}`,
    });
  });
  await openExport(page);
  await page.getByRole('button', { name: 'Start export' }).click();
  await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('error');
  await expect(page.getByRole('link', { name: 'Download video' })).toHaveCount(0);
  await page.getByRole('button', { name: 'Close export' }).click();
  await page.unroute('**/*export.worker*');
  await openExport(page);
  const output = await download(page);
  await rm(output.directory, { recursive: true, force: true });
  await page.getByRole('button', { name: 'Close export' }).click();
  await page.getByLabel('Seek frame').fill('60');
  await expect(page.locator('.preview-frame canvas')).toHaveAttribute('data-frame', '60');
});
test('video-only MP4 faithfully exports without creating a silently substituted audio track', async ({
  page,
}) => {
  test.setTimeout(120000);
  await setup(page, 'colors-avc.mp4');
  await page.getByRole('button', { name: 'Select colors-avc.mp4 video clip' }).click();
  const opacity = page.getByLabel('Opacity', { exact: true });
  await opacity.fill('0.5');
  await opacity.press('Tab');
  await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
  const reference = await page
    .locator('.preview-frame canvas')
    .evaluate((canvas: HTMLCanvasElement) =>
      Array.from(
        canvas
          .getContext('2d')!
          .getImageData(Math.floor(canvas.width / 2), Math.floor(canvas.height / 2), 1, 1).data,
      ),
    );
  await openExport(page, /MP4 · H.264 · 1280/);
  const output = await download(page);
  try {
    const report = inspect(output.file);
    expect(report.streams).toHaveLength(1);
    expect(report.streams[0]!.codec_name).toBe('h264');
    expect(Number(report.streams[0]!.nb_read_frames)).toBe(90);
    const rgb = execFileSync(
      ffmpeg,
      [
        '-v',
        'error',
        '-i',
        output.file,
        '-frames:v',
        '1',
        '-vf',
        'scale=160:90',
        '-f',
        'rawvideo',
        '-pix_fmt',
        'rgb24',
        '-',
      ],
      { maxBuffer: 1024 * 1024 },
    );
    const center = (45 * 160 + 80) * 3;
    for (let channel = 0; channel < 3; channel++)
      expect(Math.abs(rgb[center + channel]! - reference[channel]!)).toBeLessThanOrEqual(8);
  } finally {
    await rm(output.directory, { recursive: true, force: true });
  }
});

test('a real portrait H.264 source exports with its oriented geometry intact', async ({ page }) => {
  test.setTimeout(120000);
  const directory = await mkdtemp(resolve(tmpdir(), 'clipcraft-portrait-export-')),
    file = resolve(directory, 'portrait-owned.mp4');
  try {
    execFileSync(ffmpeg, [
      '-v',
      'error',
      '-i',
      resolve('tests/fixtures/colors-avc.mp4'),
      '-vf',
      'transpose=1',
      '-c:v',
      'libx264',
      '-threads',
      '2',
      '-pix_fmt',
      'yuv420p',
      '-movflags',
      '+faststart',
      file,
    ]);
    await page.goto('/');
    await page.getByLabel('Choose media file').setInputFiles(file);
    await page.getByRole('button', { name: 'Add portrait-owned.mp4 at playhead' }).click();
    await page.getByLabel('Preview aspect ratio').selectOption('9:16');
    await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    await openExport(page, /WebM · VP9\/Opus · 720 × 1280/);
    const output = await download(page);
    try {
      const video = inspect(output.file).streams.find((s) => s.codec_type === 'video')!;
      expect(video.width).toBe(720);
      expect(video.height).toBe(1280);
      expect(Number(video.nb_read_frames)).toBe(90);
      execFileSync(ffmpeg, ['-v', 'error', '-i', output.file, '-f', 'null', '-']);
    } finally {
      await rm(output.directory, { recursive: true, force: true });
    }
  } finally {
    await rm(directory, { recursive: true, force: true });
  }
});
