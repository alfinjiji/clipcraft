import type { DecodedImage } from '@clipcraft/media-engine';
import type { Asset, Stream } from '@clipcraft/project-schema';
import { FrameLane } from './m6-frame-lane';

type Reply = {
  id: number;
  error?: string;
  frame?: number;
  generation?: number;
  image?: DecodedImage;
  timing?: Record<string, number>;
  released?: unknown;
};
export class SourcePort {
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
  readonly timings: Record<string, number>[] = [];
  readonly lane: FrameLane<DecodedImage>;
  constructor(readonly reservationBytes = 960 * 540 * 4) {
    if (
      !Number.isSafeInteger(reservationBytes) ||
      reservationBytes < 1 ||
      reservationBytes > 4 * 1024 ** 2
    )
      throw new Error('Invalid source transfer reservation.');
    this.worker = new Worker(new URL('./m6-source.worker.ts', import.meta.url), { type: 'module' });
    this.lane = new FrameLane<DecodedImage>(
      async (frame, generation) => {
        const result = await this.request({ kind: 'frame', frame, generation });
        if (!result.image) throw new Error('Missing source bitmap.');
        if (result.frame !== frame || result.generation !== generation) {
          result.image.bitmap.close();
          throw new Error('Source frame identity mismatch.');
        }
        this.timings.push({
          ...result.timing,
          transferMs: performance.timeOrigin + performance.now() - result.timing!.sentAt!,
        });
        return result.image;
      },
      (image) => image.bitmap.close(),
      (image) => image.width * image.height * 4,
      reservationBytes,
      (generation) => this.worker.postMessage({ id: 0, kind: 'reset', generation }),
    );

    this.worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const task = this.pending.get(data.id);
      if (!task) {
        data.image?.bitmap.close();
        return;
      }
      clearTimeout(task.timer);
      this.pending.delete(data.id);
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
      const id = ++this.serial;
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error('Source worker timeout.'));
      }, 60000);
      this.pending.set(id, { resolve, reject, timer });
      this.worker.postMessage({ ...payload, id });
    });
  }
  async prepare(asset: Asset, stream: Stream, file: File, offset: number, previewAxis = 960) {
    await this.request({ kind: 'prepare', asset, stream, file, offset, previewAxis });
  }
  async dispose() {
    try {
      await this.lane.dispose();
      const result = await this.request({ kind: 'dispose' });
      return { lane: { ...this.lane.stats }, worker: result.released, timings: this.timings };
    } finally {
      this.worker.terminate();
      for (const p of this.pending.values()) {
        clearTimeout(p.timer);
        p.reject(new Error('Source worker disposed.'));
      }
      this.pending.clear();
    }
  }
}
