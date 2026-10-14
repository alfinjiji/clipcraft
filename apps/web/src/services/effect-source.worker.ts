import { MediaDecoder, videoRasterDimensions } from '@clipcraft/media-engine';
import type { Asset, Stream, Rational } from '@clipcraft/project-schema';
import { rational, compare, ZERO } from '@clipcraft/project-schema';
type Request = { version: 1; id: number } & (
  | { kind: 'prepare'; asset: Asset; stream: Stream; blob: Blob; axis: number }
  | { kind: 'frame'; frame: number; generation: number; time: Rational }
  | { kind: 'reset'; generation: number }
  | { kind: 'dispose' }
);
const scope = self as unknown as {
  onmessage: ((e: MessageEvent<Request>) => void) | null;
  postMessage(data: unknown, transfer?: Transferable[]): void;
};
let decoder: MediaDecoder | null = null,
  asset: Asset,
  stream: Stream,
  blob: Blob,
  axis = 960,
  generation = 0,
  busy = false;
const stats = { produced: 0, transferred: 0, closed: 0 };
scope.onmessage = async ({ data }) => {
  if (data?.version !== 1 || !Number.isSafeInteger(data.id)) return;
  if (data.kind === 'reset') {
    if (Number.isSafeInteger(data.generation) && data.generation >= 0) generation = data.generation;
    return;
  }
  if (busy) {
    scope.postMessage({
      version: 1,
      id: data.id,
      error: 'One in-flight source decode is permitted.',
    });
    return;
  }
  busy = true;
  try {
    if (data.kind === 'prepare') {
      if (
        !(data.blob instanceof Blob) ||
        data.stream.kind !== 'video' ||
        data.blob.size !== data.asset.byteLength
      )
        throw new Error('Invalid effect video source.');
      videoRasterDimensions(data.stream.width, data.stream.height, 'preview', data.axis);
      decoder?.dispose();
      decoder = new MediaDecoder('preview', data.axis, 16 * 1024 ** 2);
      asset = data.asset;
      stream = data.stream;
      blob = data.blob;
      axis = data.axis;
      generation = 0;
      scope.postMessage({ version: 1, id: data.id, prepared: true });
    } else if (data.kind === 'dispose') {
      decoder?.dispose();
      scope.postMessage({
        version: 1,
        id: data.id,
        released: { ...stats, decoder: decoder ? { ...decoder.stats } : null },
      });
      decoder = null;
    } else if (data.kind === 'frame') {
      const time = rational(data.time.num, data.time.den);
      if (
        !decoder ||
        !Number.isSafeInteger(data.frame) ||
        data.frame < 0 ||
        data.generation !== generation ||
        time.num !== data.time.num ||
        time.den !== data.time.den ||
        compare(time, ZERO) < 0
      )
        throw new Error('Invalid/stale effect source request.');
      const image = await decoder.video(asset, stream, blob, time);
      stats.produced++;
      try {
        const dimensions = videoRasterDimensions(stream.width, stream.height, 'preview', axis);
        if (image.width !== dimensions.width || image.height !== dimensions.height)
          throw new Error('Source aspect/dimensions changed outside the prepared preview bound.');
        if (data.generation !== generation) throw new Error('Stale effect source generation.');
        scope.postMessage(
          {
            version: 1,
            id: data.id,
            frame: data.frame,
            generation,
            image,
            decoder: { ...decoder.stats },
          },
          [image.bitmap],
        );
        stats.transferred++;
      } catch (error) {
        image.bitmap.close();
        stats.closed++;
        throw error;
      }
    } else throw new Error('Unknown effect source operation.');
  } catch (error) {
    scope.postMessage({ version: 1, id: data.id, error: String(error) });
  } finally {
    busy = false;
  }
};
