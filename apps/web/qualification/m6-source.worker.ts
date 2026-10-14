import { MediaDecoder, videoRasterDimensions } from '@clipcraft/media-engine';
import { rational } from '@clipcraft/project-schema';
import type { Asset, Stream } from '@clipcraft/project-schema';
import { installDecodeProfile, decodeProfile } from './m6-decode-profile';

type Request = { id: number } & (
  | {
      kind: 'prepare';
      asset: Asset;
      stream: Stream;
      file: File;
      offset: number;
      previewAxis?: number;
    }
  | { kind: 'frame'; frame: number; generation: number }
  | { kind: 'reset'; generation: number }
  | { kind: 'dispose' }
);
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<Request>) => void) | null;
  postMessage(data: unknown, transfer?: Transferable[]): void;
};
installDecodeProfile();
let decoder: MediaDecoder | null = null,
  asset: Asset,
  stream: Stream,
  file: File,
  offset = 0,
  previewAxis = 960;
let generation = 0,
  busy = false,
  resetPending = false;
const stats = { produced: 0, transferred: 0, closed: 0, resets: 0, peakCachedVideoBytes: 0 };
const disposedDecoders: object[] = [];
function clearDecoder() {
  if (decoder) {
    stats.peakCachedVideoBytes = Math.max(
      stats.peakCachedVideoBytes,
      decoder.stats.peakCachedVideoBytes,
    );
    decoder.dispose();
    disposedDecoders.push({ ...decoder.stats });
    decoder = null;
  }
}
scope.onmessage = async ({ data }) => {
  if (data.kind === 'reset') {
    generation = data.generation;
    resetPending = true;
    return;
  }
  if (busy) {
    scope.postMessage({ id: data.id, error: 'One in-flight decode is permitted.' });
    return;
  }
  busy = true;
  try {
    if (data.kind === 'prepare') {
      clearDecoder();
      asset = data.asset;
      stream = data.stream;
      file = data.file;
      offset = data.offset;
      previewAxis = data.previewAxis ?? 960;
      generation = 0;
      decoder = new MediaDecoder('preview', previewAxis);
      scope.postMessage({ id: data.id, prepared: true });
    } else if (data.kind === 'dispose') {
      clearDecoder();
      scope.postMessage({ id: data.id, released: { ...stats, decoders: disposedDecoders } });
    } else {
      if (
        !Number.isSafeInteger(data.frame) ||
        data.frame < 0 ||
        data.frame + offset >= 90 ||
        data.generation !== generation
      )
        throw new Error('Invalid or stale source request.');
      if (resetPending) {
        clearDecoder();
        decoder = new MediaDecoder('preview', previewAxis);
        resetPending = false;
        stats.resets++;
      }
      if (!decoder) throw new Error('Source is not prepared.');
      const before = { ...decodeProfile },
        started = performance.now();
      const image = await decoder.video(asset, stream, file, rational(data.frame + offset, 30));
      stats.produced++;
      try {
        const expected = videoRasterDimensions(stream.width, stream.height, 'preview', previewAxis);
        if (image.width !== expected.width || image.height !== expected.height)
          throw new Error('Source dimensions changed outside the prepared generation.');
        if (data.generation !== generation) throw new Error('Stale decoded frame.');
        scope.postMessage(
          {
            id: data.id,
            frame: data.frame,
            generation,
            image,
            timing: {
              totalMs: performance.now() - started,
              ...Object.fromEntries(
                Object.entries(decodeProfile).map(([key, value]) => [
                  key,
                  value - before[key as keyof typeof before],
                ]),
              ),
              sentAt: performance.timeOrigin + performance.now(),
            },
          },
          [image.bitmap],
        );
        stats.transferred++;
      } catch (error) {
        image.bitmap.close();
        stats.closed++;
        throw error;
      }
    }
  } catch (error) {
    scope.postMessage({ id: data.id, error: String(error) });
  } finally {
    busy = false;
  }
};
