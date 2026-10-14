import { FrameLane } from '@clipcraft/media-engine';
import type { DecodedImage, DecoderStats } from '@clipcraft/media-engine';
import type { Asset, Stream, Rational } from '@clipcraft/project-schema';
export interface EffectSourceRelease {
  lane: FrameLane<DecodedImage>['stats'];
  worker: { produced: number; transferred: number; closed: number; decoder: DecoderStats | null };
}
type Reply = {
  version: 1;
  id: number;
  error?: string;
  frame?: number;
  generation?: number;
  image?: DecodedImage;
  decoder?: DecoderStats;
  released?: EffectSourceRelease['worker'];
};
/** Source/context is immutable; lane generations invalidate delivery, not valid original-file cache entries. */
export class EffectSourcePort {
  private worker: Worker;
  private serial = 0;
  private pending = new Map<
    number,
    {
      resolve: (r: Reply) => void;
      reject: (e: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  readonly lane: FrameLane<DecodedImage>;
  decoderStats: DecoderStats | null = null;
  private prefetchedTimes = new Map<number, Rational>();
  constructor(
    readonly reservationBytes: number,
    private timeAt: (frame: number) => Rational,
  ) {
    if (
      !Number.isSafeInteger(reservationBytes) ||
      reservationBytes < 1 ||
      reservationBytes > 4 * 1024 ** 2
    )
      throw new Error('Invalid effect source reservation.');
    this.worker = new Worker(new URL('./effect-source.worker.ts', import.meta.url), {
      type: 'module',
    });
    this.lane = new FrameLane(
      async (frame, generation) => {
        const reply = await this.request({
          kind: 'frame',
          frame,
          generation,
          time: this.prefetchedTimes.get(frame) ?? this.timeAt(frame),
        });
        if (!reply.image) throw new Error('Missing effect source bitmap.');
        if (reply.frame !== frame || reply.generation !== generation) {
          reply.image.bitmap.close();
          throw new Error('Effect source frame identity mismatch.');
        }
        return reply.image;
      },
      (image) => image.bitmap.close(),
      (image) => image.width * image.height * 4,
      reservationBytes,
      (generation) => this.worker.postMessage({ version: 1, id: 0, kind: 'reset', generation }),
    );
    this.worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const task = this.pending.get(data.id);
      if (data.version !== 1 || !task) {
        data.image?.bitmap.close();
        return;
      }
      clearTimeout(task.timer);
      this.pending.delete(data.id);
      if (data.decoder) this.decoderStats = data.decoder;
      if (data.error) task.reject(new Error(data.error));
      else task.resolve(data);
    };
    this.worker.onerror = ({ message }) => {
      for (const p of this.pending.values()) {
        clearTimeout(p.timer);
        p.reject(new Error(message));
      }
      this.pending.clear();
    };
  }
  private request(payload: object) {
    return new Promise<Reply>((resolve, reject) => {
      const id = ++this.serial,
        timer = setTimeout(() => {
          this.pending.delete(id);
          reject(new Error('Effect source decode timed out.'));
        }, 15000);
      this.pending.set(id, { resolve, reject, timer });
      try {
        this.worker.postMessage({ version: 1, ...payload, id });
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }
  async prepare(asset: Asset, stream: Stream, blob: Blob, axis: number) {
    await this.request({ kind: 'prepare', asset, stream, blob, axis });
  }
  remap(timeAt: (frame: number) => Rational, frame: number) {
    // Original-file/stream/raster identity is unchanged. Retain a bounded anticipated
    // frame only when its recorded exact time equals the new mapping; otherwise invalidate.
    const anticipated = this.prefetchedTimes.get(frame),
      expected = timeAt(frame);
    if (!anticipated || anticipated.num !== expected.num || anticipated.den !== expected.den) {
      this.lane.invalidate();
      this.prefetchedTimes.clear();
    }
    this.timeAt = timeAt;
  }
  prefetch(frame: number, time: Rational) {
    this.prefetchedTimes.set(frame, time);
    if (this.prefetchedTimes.size > 2)
      this.prefetchedTimes.delete(this.prefetchedTimes.keys().next().value!);
    this.lane.prefetch(frame);
  }
  async dispose() {
    try {
      await this.lane.dispose();
      const r = await this.request({ kind: 'dispose' });
      if (!r.released) throw new Error('Missing source-worker release acknowledgement.');
      return { lane: { ...this.lane.stats }, worker: r.released };
    } finally {
      this.worker.terminate();
      for (const p of this.pending.values()) {
        clearTimeout(p.timer);
        p.reject(new Error('Effect source disposed.'));
      }
      this.pending.clear();
    }
  }
}
