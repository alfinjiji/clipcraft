import { test, expect } from '@playwright/test';
import type { Page } from '@playwright/test';
import { resolve } from 'node:path';
import { execFileSync } from 'node:child_process';
import { Buffer } from 'node:buffer';
import { sequenceOf, add, rational, frameTime, validateProject } from '@clipcraft/project-schema';
import type { Project, MediaClip, TransitionKind } from '@clipcraft/project-schema';
import type { DecodedImage } from '@clipcraft/media-engine';
declare global {
  interface Window {
    m6FullHashes: Record<number, string>;
    m6HashError: string | null;
  }
}
const ffmpeg = process.env.CLIPCRAFT_FFMPEG ?? 'ffmpeg',
  ffprobe = process.env.CLIPCRAFT_FFPROBE ?? 'ffprobe';
async function stored(page: Page): Promise<Project> {
  return page.evaluate(
    () =>
      new Promise((resolve, reject) => {
        const r = indexedDB.open('clipcraft-v1', 2);
        r.onerror = () => reject(r.error);
        r.onsuccess = () => {
          const db = r.result,
            q = db
              .transaction('projects')
              .objectStore('projects')
              .get(sessionStorage.getItem('clipcraft-active-project')!);
          q.onsuccess = () => {
            db.close();
            resolve(JSON.parse(q.result.current));
          };
          q.onerror = () => reject(q.error);
        };
      }),
  );
}
for (const { width, height, kind } of [
  { width: 1280, height: 720, kind: 'crossfade' },
  { width: 720, height: 1280, kind: 'dissolve' },
  { width: 1920, height: 1080, kind: 'fade-to-black' },
  { width: 1080, height: 1920, kind: 'crossfade' },
] as const)
  test(`M6 ${kind} ${width}x${height} original-grid preview/export, overlays and real PCM`, async ({
    page,
    context,
  }) => {
    test.setTimeout(300000);
    await context.addInitScript(() => {
      window.m6FullHashes = {};
      window.m6HashError = null;
      const Native = window.Worker;
      window.Worker = class extends Native {
        constructor(url: string | URL, options?: WorkerOptions) {
          super(url, options);
          if (!String(url).includes('effect-preview')) return;
          this.addEventListener('message', ({ data }: MessageEvent<{ image?: DecodedImage }>) => {
            const image = data.image;
            if (!image || image.width * image.height < 1280 * 720) return;
            try {
              const canvas = new OffscreenCanvas(image.width, image.height),
                c = canvas.getContext('2d')!;
              c.drawImage(image.bitmap, 0, 0);
              const bytes = new Uint8Array(c.getImageData(0, 0, image.width, image.height).data);
              canvas.width = 1;
              canvas.height = 1;
              void crypto.subtle
                .digest('SHA-256', bytes)
                .then((digest) => {
                  window.m6FullHashes[Math.round(image.timestamp * 30)] = [
                    ...new Uint8Array(digest),
                  ]
                    .map((b) => b.toString(16).padStart(2, '0'))
                    .join('');
                })
                .catch((e) => {
                  window.m6HashError = String(e);
                });
            } catch (e) {
              window.m6HashError = String(e);
            }
          });
        }
      };
    });
    await page.goto('/');
    for (const name of ['av-h264-aac.mp4', 'av-vp8-opus.webm', 'overlay-alpha.png']) {
      await page.getByLabel('Choose media file').setInputFiles(resolve('tests/fixtures', name));
      await page.getByRole('button', { name: `Add ${name} at playhead` }).click();
      await expect(page.getByRole('status', { name: 'Playback status' })).toHaveText('paused');
    }
    await page.getByRole('tab', { name: 'Text', exact: true }).click();
    await page.getByLabel('New title text').fill('Owned Café');
    await page.getByRole('button', { name: 'Add title at playhead' }).click();
    await page.getByRole('tab', { name: 'Captions', exact: true }).click();
    await page.getByLabel('New caption text').fill('Owned caption');
    await page.getByRole('button', { name: 'Add caption at playhead' }).click();
    await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
    const p = await stored(page),
      s = sequenceOf(p);
    p.name = `Owned M6 ${kind} ${width}x${height}`;
    s.width = width;
    s.height = height;
    const videos = s.clips.filter((c): c is MediaClip => c.kind === 'video'),
      audio = s.clips.filter((c) => c.kind === 'audio'),
      statics = s.clips.filter((c) => c.kind !== 'video' && c.kind !== 'audio');
    expect(videos).toHaveLength(2);
    expect(audio).toHaveLength(2);
    expect(statics).toHaveLength(3);
    for (const c of s.clips) c.linkGroupId = null;
    const pairId = 'm6-pair';
    for (const [i, c] of videos.entries()) {
      c.trackId = pairId;
      c.startFrame = i * 45;
      c.durationFrames = 45;
      const stream = p.assets
        .find((a) => a.id === c.assetId)!
        .streams.find((st) => st.id === c.streamId)!;
      c.sourceIn = add(stream.start, rational(1, 2));
      c.sourceOut = add(c.sourceIn, frameTime(45, s.fps));
      c.transform.opacity = i ? 1 : 0.8;
    }
    for (const c of statics) {
      c.startFrame = 0;
      c.durationFrames = 90;
      if (c.kind === 'image') c.sourceOut = rational(3);
      if (c.kind === 'text') c.transform.y = -height * 0.3;
      if (c.kind === 'caption') c.transform.y = height * 0.3;
    }
    s.tracks = s.tracks.filter(
      (t) => t.kind === 'audio' || statics.some((c) => c.trackId === t.id),
    );
    s.tracks.push({
      id: pairId,
      name: 'Transition pair',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: videos.map((c) => c.id),
    });
    s.trackOrder = [
      statics.find((c) => c.kind === 'image')!.trackId,
      pairId,
      ...statics.filter((c) => c.kind !== 'image').map((c) => c.trackId),
      ...s.tracks.filter((t) => t.kind === 'audio').map((t) => t.id),
    ];
    for (const t of s.tracks)
      t.clipIds = s.clips.filter((c) => c.trackId === t.id).map((c) => c.id);
    s.transitions = [
      {
        id: 'm6-edge',
        version: 1,
        enabled: true,
        trackId: pairId,
        fromClipId: videos[0]!.id,
        toClipId: videos[1]!.id,
        kind: kind as TransitionKind,
        durationFrames: 15,
      },
    ];
    for (const [i, c] of [...videos, ...statics].entries()) {
      c.visualEffects!.brightness = { version: 1, enabled: true, amount: 13 };
      c.visualEffects!.contrast = { version: 1, enabled: true, amount: 17 };
      c.visualEffects!.saturation = { version: 1, enabled: true, amount: 123 };
      c.visualEffects!.blur = { version: 1, enabled: true, amount: 24 };
      c.visualEffects!.preset = {
        version: 1,
        enabled: true,
        preset: (['warm', 'cool', 'mono', 'vivid'] as const)[i % 4]!,
        intensity: 37,
      };
    }
    videos[0]!.visualEffects!.fadeIn = {
      version: 1,
      enabled: true,
      startFrame: 0,
      durationFrames: 5,
    };
    videos[1]!.visualEffects!.fadeOut = {
      version: 1,
      enabled: true,
      startFrame: 40,
      durationFrames: 5,
    };
    const identifierControl = width === 1280 ? structuredClone(p) : null;
    if (identifierControl) {
      // Opaque IDs can contain colons. These valid IDs intentionally collided in
      // the former delimiter-concatenated native cache key; pixels must be invariant.
      const assets = videos.map((c) => p.assets.find((a) => a.id === c.assetId)!);
      const oldAssetIds = assets.map((a) => a.id);
      const oldVideoIds = videos.map((c) => c.streamId);
      const assetIds = [`b:${assets[1]!.hash}:z-other`, 'b'];
      const videoIds = ['z-end', `z-other:${assets[0]!.hash}:z-end`];
      for (const [i, asset] of assets.entries()) {
        asset.id = assetIds[i]!;
        asset.streams.find((st) => st.id === oldVideoIds[i])!.id = videoIds[i]!;
        for (const c of s.clips)
          if (c.assetId === oldAssetIds[i]) {
            c.assetId = asset.id;
            if (c.streamId === oldVideoIds[i]) c.streamId = videoIds[i]!;
          }
      }
      // Bind the aliases to the already imported/verified owned bytes. Original
      // bindings stay intact for the control; no decoder, output or pixel is mocked.
      await page.evaluate(
        async (aliases) => {
          const db = await new Promise<IDBDatabase>((resolve, reject) => {
            const r = indexedDB.open('clipcraft-v1', 2);
            r.onsuccess = () => resolve(r.result);
            r.onerror = () => reject(r.error);
          });
          const tx = db.transaction('bindings', 'readwrite');
          const done = new Promise<void>((resolve, reject) => {
            tx.oncomplete = () => resolve();
            tx.onerror = () => reject(tx.error);
            tx.onabort = () => reject(tx.error);
          });
          const store = tx.objectStore('bindings');
          for (const alias of aliases) {
            const binding = await new Promise<Record<string, unknown>>((resolve, reject) => {
              const r = store.get(alias.originalKey);
              r.onsuccess = () => resolve(r.result);
              r.onerror = () => reject(r.error);
            });
            if (!binding) throw new Error('Owned original binding missing.');
            store.put({
              ...binding,
              id: `${alias.asset.id}:${alias.asset.hash}`,
              asset: alias.asset,
            });
          }
          await done;
          db.close();
        },
        assets.map((asset, i) => ({ asset, originalKey: `${oldAssetIds[i]}:${asset.hash}` })),
      );
    }
    validateProject(p);
    await page.getByText('Projects', { exact: true }).click();
    await page.getByLabel('Restore manifest').setInputFiles({
      name: 'owned-m6.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(p)),
    });
    await expect(page.getByLabel('Project name')).toHaveValue(p.name);
    await expect(page.getByRole('status', { name: 'Save status' })).toHaveText('Saved locally');
    const snapshot = await stored(page),
      frames = [0, 4, 5, 37, 38, 44, 45, 52, 53, 84, 85, 89];
    const small = width > height ? { width: 160, height: 90 } : { width: 90, height: 160 };
    const lab = await context.newPage();
    await lab.goto('/qualification.html');
    const reference = await lab.evaluate(
      async (request) => {
        const r = await window.clipcraftM6ExportReference(request);
        return {
          frames: r.frames.map((f) => ({ ...f, rgba: Array.from(f.rgba) })),
          pcm: Array.from(r.pcm),
          renderer: r.renderer,
          decoder: r.decoder,
          static: r.static,
        };
      },
      { project: snapshot, frames, ...small, samples: 144000 },
    );
    if (identifierControl) {
      const ordinaryIds = await lab.evaluate(async (project) => {
        const r = await window.clipcraftM6ExportReference({
          project,
          frames: [0, 45, 89],
          width: 160,
          height: 90,
          samples: 1,
        });
        return r.frames.map(({ frame, sha256 }) => ({ frame, sha256 }));
      }, identifierControl);
      for (const ordinary of ordinaryIds)
        expect(reference.frames.find((f) => f.frame === ordinary.frame)!.sha256).toBe(
          ordinary.sha256,
        );
    }
    await lab.close();
    expect(reference.renderer.cpu.disposed).toBe(true);
    expect(reference.renderer.cpu.cacheBytes).toBe(0);
    expect(reference.renderer.stats.imagesOpened).toBe(reference.renderer.stats.imagesReleased);
    expect(reference.decoder.inputs).toBe(0);
    expect(reference.decoder.openedSamples).toBe(reference.decoder.closedSamples);
    expect(reference.static.cachedBytes).toBe(0);
    expect(reference.static.fontFaces).toBe(0);
    await page.getByRole('button', { name: 'Inspect full quality', exact: true }).click();
    for (const frame of reference.frames) {
      await page.getByLabel('Seek frame').fill(String(frame.frame));
      await expect(page.locator('.preview-frame canvas')).toHaveAttribute(
        'data-frame',
        String(frame.frame),
      );
      await expect
        .poll(() => page.evaluate((n) => window.m6FullHashes[n], frame.frame))
        .toBe(frame.sha256);
    }
    expect(await page.evaluate(() => window.m6HashError)).toBeNull();
    await page.getByRole('button', { name: 'Export video', exact: true }).click();
    await expect(page.getByRole('button', { name: 'Start export' })).toBeEnabled({
      timeout: 60000,
    });
    const option = page
      .getByLabel('Export configuration')
      .locator('option')
      .filter({ hasText: `WebM · VP9/Opus · ${width} × ${height}` });
    await page
      .getByLabel('Export configuration')
      .selectOption((await option.getAttribute('value'))!);
    await page.getByRole('button', { name: 'Start export' }).click();
    await expect(page.getByRole('status', { name: 'Export status' })).toHaveText('complete', {
      timeout: 180000,
    });
    const download = page.waitForEvent('download');
    await page.getByRole('link', { name: 'Download video' }).click();
    const file = (await (await download).path())!;
    const probe = JSON.parse(
      execFileSync(
        ffprobe,
        ['-v', 'error', '-count_frames', '-show_streams', '-of', 'json', file],
        { encoding: 'utf8' },
      ),
    );
    const video = probe.streams.find((st: { codec_type: string }) => st.codec_type === 'video'),
      outAudio = probe.streams.find((st: { codec_type: string }) => st.codec_type === 'audio');
    expect([video.width, video.height, Number(video.nb_read_frames), video.codec_name]).toEqual([
      width,
      height,
      90,
      'vp9',
    ]);
    expect([outAudio.codec_name, Number(outAudio.sample_rate), outAudio.channels]).toEqual([
      'opus',
      48000,
      2,
    ]);
    for (const frame of reference.frames) {
      const rgb = execFileSync(
        ffmpeg,
        [
          '-v',
          'error',
          '-i',
          file,
          '-vf',
          `select=eq(n\\,${frame.frame}),scale=${small.width}:${small.height}`,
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
      for (let pixel = 0; pixel < small.width * small.height; pixel++)
        for (let channel = 0; channel < 3; channel++)
          error += Math.abs(rgb[pixel * 3 + channel]! - frame.rgba[pixel * 4 + channel]!);
      const mean = error / (small.width * small.height * 3);
      console.log('m6-actual-export-parity', width, height, kind, frame.frame, mean);
      expect(mean).toBeLessThanOrEqual(8);
    }
    const pcm = execFileSync(
      ffmpeg,
      ['-v', 'error', '-i', file, '-map', '0:a:0', '-f', 'f32le', '-ac', '2', '-ar', '48000', '-'],
      { maxBuffer: 16 * 1024 ** 2 },
    );
    expect(Math.abs(pcm.length / 8 / 48000 - 3)).toBeLessThan(1 / 30);
    let squared = 0,
      peak = 0;
    const count = Math.min(pcm.length / 4, reference.pcm.length);
    for (let i = 0; i < count; i++) {
      const value = pcm.readFloatLE(i * 4);
      peak = Math.max(peak, Math.abs(value));
      squared += (value - reference.pcm[i]!) ** 2;
    }
    expect(peak).toBeGreaterThan(0.05);
    const rmse = Math.sqrt(squared / count);
    console.log('m6-actual-export-pcm', width, height, rmse);
    expect(rmse).toBeLessThan(0.025);
    await page.getByRole('button', { name: 'Close export' }).click();
    expect((await stored(page)).sequences[0]!.clips.filter((c) => c.kind === 'audio')).toEqual(
      audio,
    );
  });
