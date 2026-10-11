import type { Project } from '@clipcraft/project-schema';
import type { DecodedImage } from '@clipcraft/media-engine';
import type { StaticRequest } from './static.worker';
interface Reply {
  id: number;
  generation: number;
  ok: boolean;
  image?: DecodedImage;
  error?: string;
  stats?: { cachedBytes: number; opened: number; closed: number; fontFaces: number };
}
export class WorkerStaticMedia {
  private worker: Worker | null = null;
  private generation = 0;
  private serial = 0;
  private revision = '';
  private prepared = '';
  private preparing: { key: string; promise: Promise<void> } | null = null;
  private pending = new Map<
    number,
    {
      resolve: (image: DecodedImage) => void;
      reject: (error: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  private stats: Reply['stats'];
  async visual(project: Project, clipId: string, maxAxis = 960): Promise<DecodedImage> {
    if (!this.worker) {
      this.worker = new Worker(new URL('./static.worker.ts', import.meta.url), { type: 'module' });
      this.worker.onmessage = ({ data }: MessageEvent<Reply>) => {
        const job = this.pending.get(data.id);
        if (!job || data.generation !== this.generation) {
          data.image?.bitmap.close();
          return;
        }
        clearTimeout(job.timer);
        this.pending.delete(data.id);
        this.stats = data.stats;
        if (data.ok && data.image) job.resolve(data.image);
        else {
          this.revision = '';
          this.prepared = '';
          job.reject(new Error(data.error ?? 'Static render failed.'));
        }
      };
      this.worker.onerror = () => this.reset();
    }
    if (this.pending.size >= 8) throw new Error('Static render queue is full.');
    const id = ++this.serial,
      key = `${project.id}:${project.revision}`,
      request: StaticRequest = {
        id,
        generation: this.generation,
        clipId,
        maxAxis: Math.max(1, Math.min(960, Math.round(maxAxis))),
        ...(this.revision === key ? {} : { project }),
      };
    this.revision = key;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => this.reset(), 15000);
      this.pending.set(id, { resolve, reject, timer });
      try {
        this.worker!.postMessage(request);
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        this.revision = '';
        reject(error);
      }
    });
  }
  async prepare(project: Project, maxAxis = 960) {
    const key = `${project.id}:${project.revision}:${Math.max(1, Math.min(960, Math.round(maxAxis)))}`;
    if (this.prepared === key) return;
    if (this.preparing?.key === key) return this.preparing.promise;
    const generation = this.generation;
    const promise = (async () => {
      const seq = project.sequences[0]!,
        clip = seq.clips.find(
          (c) =>
            ['image', 'text', 'caption'].includes(c.kind) &&
            c.enabled &&
            seq.tracks.find((t) => t.id === c.trackId)!.visible,
        );
      if (clip) {
        const image = await this.visual(project, clip.id, maxAxis);
        image.bitmap.close();
      }
      if (generation === this.generation) this.prepared = key;
    })();
    this.preparing = { key, promise };
    try {
      await promise;
    } finally {
      if (this.preparing?.promise === promise) this.preparing = null;
    }
  }
  reset() {
    this.generation++;
    this.worker?.terminate();
    this.worker = null;
    this.revision = '';
    this.prepared = '';
    this.preparing = null;
    this.stats = undefined;
    for (const job of this.pending.values()) {
      clearTimeout(job.timer);
      job.reject(new Error('Static rendering cancelled or worker failed.'));
    }
    this.pending.clear();
  }
  diagnostics() {
    return { workers: this.worker ? 1 : 0, pending: this.pending.size, stats: this.stats };
  }
}
