import { LocalRepository, MediaDecoder } from '@clipcraft/media-engine';
import type { PreviewMedia } from '@clipcraft/media-engine';
import { compose, visualPlanAt, audioChunk } from '@clipcraft/rendering';
import { validateProject, sequenceOf, rational } from '@clipcraft/project-schema';
const scope = self as unknown as {
  onmessage:
    | ((
        event: MessageEvent<{
          project: unknown;
          frames: number[];
          width: number;
          height: number;
          samples: number;
        }>,
      ) => void)
    | null;
  postMessage(value: unknown, transfer?: Transferable[]): void;
};
scope.onmessage = async ({ data }) => {
  const repository = new LocalRepository(),
    decoder = new MediaDecoder('original');
  try {
    if (data.frames.length > 12 || data.width * data.height > 160 * 160 || data.samples > 48000 * 6)
      throw new Error('Reference fixture exceeds lab bounds.');
    const project = validateProject(data.project),
      seq = sequenceOf(project),
      blobs = new Map<string, Blob>();
    for (const asset of project.assets) {
      const blob = await repository.resolveAsset(asset);
      if (!blob) throw new Error('Reference media missing');
      blobs.set(asset.id, blob);
    }
    const media: PreviewMedia = {
      video: (a, s, t) => decoder.video(a, s, blobs.get(a.id)!, t),
      audio: (a, s, start, end) => decoder.audio(a, s, blobs.get(a.id)!, start, end),
      reset: () => decoder.dispose(),
      dispose: () => decoder.dispose(),
      diagnostics: () => ({ workers: 1, pending: 0, generation: 0, decoder: decoder.stats }),
    };
    const canvas = new OffscreenCanvas(data.width, data.height),
      ctx = canvas.getContext('2d')!;
    const frames = [];
    for (const frame of data.frames) {
      const layers = [];
      try {
        for (const layer of visualPlanAt(project, rational(frame, 30)))
          layers.push({
            clip: layer.clip,
            image: await media.video(layer.asset, layer.stream, layer.time, project.revision),
          });
        compose(ctx, data.width, data.height, seq, layers);
        frames.push({ frame, rgba: ctx.getImageData(0, 0, data.width, data.height).data });
      } finally {
        for (const layer of layers) layer.image.bitmap.close();
      }
    }
    const pcm = new Float32Array(data.samples * 2);
    for (let start = 0; start < data.samples; start += 10000) {
      const chunk = await audioChunk(
        project,
        start,
        Math.min(10000, data.samples - start),
        media,
        () => true,
      );
      for (let i = 0; i < chunk.left.length; i++) {
        pcm[(start + i) * 2] = chunk.left[i]!;
        pcm[(start + i) * 2 + 1] = chunk.right[i]!;
      }
    }
    decoder.dispose();
    scope.postMessage({ ok: true, frames, pcm, stats: { ...decoder.stats } }, [
      pcm.buffer,
      ...frames.map((f) => f.rgba.buffer),
    ]);
  } catch (error) {
    scope.postMessage({ ok: false, error: String(error) });
  } finally {
    decoder.dispose();
    repository.close();
  }
};
