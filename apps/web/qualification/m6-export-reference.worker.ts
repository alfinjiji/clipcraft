/** Lab-only full-grid composition witnesses. Independent scalar/alpha/tent oracles live separately. */
import { LocalRepository, MediaDecoder } from '@clipcraft/media-engine';
import type { FontSetPort, PreviewMedia } from '@clipcraft/media-engine';
import type { EffectVisualSource } from '@clipcraft/rendering';
import { EffectRenderer, StaticVisuals, audioChunk } from '@clipcraft/rendering';
import { validateProject, sequenceOf, rational } from '@clipcraft/project-schema';
import regular from '../src/assets/fonts/NotoSans-Regular.ttf?url';
import bold from '../src/assets/fonts/NotoSans-Bold.ttf?url';
import type { M6ReferenceRequest, M6ReferenceReply } from './m6-export-reference';
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((event: MessageEvent<M6ReferenceRequest>) => void) | null;
  postMessage(value: M6ReferenceReply, transfer?: Transferable[]): void;
};
scope.onmessage = async ({ data }) => {
  const repository = new LocalRepository(),
    decoder = new MediaDecoder('original', 960, 32 * 1024 ** 2);
  let renderer: EffectRenderer | null = null,
    statics: StaticVisuals | null = null;
  try {
    const project = validateProject(data.project),
      s = sequenceOf(project);
    if (
      data.frames.length > 12 ||
      !Number.isSafeInteger(data.width) ||
      data.width < 1 ||
      data.width > 160 ||
      !Number.isSafeInteger(data.height) ||
      data.height < 1 ||
      data.height > 160 ||
      s.clips.length > 32 ||
      project.assets.length > 12 ||
      data.width * data.height > 160 * 160 ||
      data.samples > 48000 * 6 ||
      data.frames.some((f) => !Number.isSafeInteger(f) || f < 0 || f > 180) ||
      !Number.isSafeInteger(data.samples) ||
      data.samples < 0
    )
      throw new Error('M6 reference fixture exceeds lab bounds.');
    const blobs = new Map<string, Blob>();
    for (const a of project.assets) {
      const blob = await repository.resolveAsset(a);
      if (!blob) throw new Error('Reference original missing.');
      blobs.set(a.id, blob);
    }
    renderer = new EffectRenderer(project, 'full');
    statics = new StaticVisuals(
      { 'noto-sans-regular': regular, 'noto-sans-bold': bold },
      scope.fonts,
      async (a) => blobs.get(a.id) ?? null,
      Math.max(s.width, s.height),
      true,
    );
    const source: EffectVisualSource = {
      prepare: async () => statics!.prepare(renderer!.project),
      visual: async (layer) => {
        const image =
          layer.kind === 'video'
            ? await decoder.video(layer.asset, layer.stream, blobs.get(layer.asset.id)!, layer.time)
            : await statics!.visual(renderer!.project, layer.clip.id);
        return { image, release: () => image.bitmap.close() };
      },
    };
    const small = new OffscreenCanvas(data.width, data.height),
      c = small.getContext('2d')!;
    const frames = [];
    for (const frame of data.frames) {
      const canvas = await renderer.render(rational(frame, 30), source);
      const full = canvas.getContext('2d')!.getImageData(0, 0, canvas.width, canvas.height);
      const digest = await crypto.subtle.digest('SHA-256', new Uint8Array(full.data));
      c.drawImage(canvas, 0, 0, data.width, data.height);
      frames.push({
        frame,
        sha256: [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join(''),
        rgba: c.getImageData(0, 0, data.width, data.height).data,
      });
    }
    const pcm = new Float32Array(data.samples * 2);
    const media: PreviewMedia = {
      video: (a, stream, t) => decoder.video(a, stream, blobs.get(a.id)!, t),
      audio: (a, stream, start, end) => decoder.audio(a, stream, blobs.get(a.id)!, start, end),
      reset: () => decoder.dispose(),
      dispose: () => decoder.dispose(),
      diagnostics: () => ({ workers: 1, pending: 0, generation: 0, decoder: decoder.stats }),
    };
    for (let start = 0; start < data.samples; start += 10000) {
      const block = await audioChunk(
        project,
        start,
        Math.min(10000, data.samples - start),
        media,
        () => true,
      );
      for (let i = 0; i < block.left.length; i++) {
        pcm[(start + i) * 2] = block.left[i]!;
        pcm[(start + i) * 2 + 1] = block.right[i]!;
      }
    }
    renderer.dispose();
    statics.dispose();
    decoder.dispose();
    small.width = 1;
    small.height = 1;
    scope.postMessage(
      {
        ok: true,
        frames,
        pcm,
        renderer: renderer.diagnostics(),
        decoder: { ...decoder.stats },
        static: { ...statics.stats },
      },
      [pcm.buffer, ...frames.map((f) => f.rgba.buffer)],
    );
  } catch (error) {
    scope.postMessage({ ok: false, error: String(error) });
  } finally {
    renderer?.dispose();
    statics?.dispose();
    decoder.dispose();
    repository.close();
  }
};
