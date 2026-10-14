import { WorkerEffectPreview } from './effect-preview';
import { projectNeedsPixelRenderer } from '@clipcraft/rendering';
import { WorkerStaticMedia } from './static-media';
import { LocalRepository } from '@clipcraft/media-engine';
import type {
  PreviewMedia,
  DecodeRequest,
  DecodeReply,
  DecoderStats,
  EffectsPreviewQuality,
} from '@clipcraft/media-engine';
import type { Asset, Stream, Rational, Project } from '@clipcraft/project-schema';
/** One bounded RPC worker per transport generation. Cancellation terminates native codec work. */
export class WorkerPreviewMedia implements PreviewMedia {
  private disposed = false;
  private effects = new WorkerEffectPreview();
  renderVisual(project: Project, time: Rational) {
    if (this.disposed) throw new Error('Preview disposed.');
    if (this.staticMedia.diagnostics().workers) this.staticMedia.reset();
    return this.effects.render(project, time);
  }
  useCompleteComposition() {
    return this.effects.quality === 'full';
  }
  async preparePlayback(project: Project, frame: number) {
    if (projectNeedsPixelRenderer(project)) await this.effects.preparePlayback(project, frame);
    else await this.effects.releaseContext();
  }
  setEffectsQuality(quality: EffectsPreviewQuality) {
    this.effects.setQuality(quality);
  }

  private staticMedia = new WorkerStaticMedia();
  prepareStatic(project: Project, maxAxis?: number) {
    if (projectNeedsPixelRenderer(project) || this.useCompleteComposition())
      return Promise.resolve();
    const generation = this.generation;
    return this.effects.releaseContext().then(() => {
      if (this.disposed || generation !== this.generation)
        throw new Error('Preview cancelled or disposed.');
      return this.staticMedia.prepare(project, maxAxis);
    });
  }
  staticVisual(project: Project, clipId: string, maxAxis?: number) {
    if (this.disposed) throw new Error('Preview disposed.');
    return this.staticMedia.visual(project, clipId, maxAxis);
  }
  private worker: Worker | null = null;
  private generation = 0;
  private serial = 0;
  private stats: DecoderStats | null = null;
  private blobs = new Map<string, Blob>();
  private pending = new Map<
    number,
    {
      resolve: (reply: DecodeReply) => void;
      reject: (error: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  constructor(private repository = new LocalRepository()) {}
  private start() {
    if (this.worker) return this.worker;
    const worker = new Worker(new URL('./preview.worker.ts', import.meta.url), { type: 'module' });
    worker.onmessage = ({ data: reply }: MessageEvent<DecodeReply>) => {
      const pending = this.pending.get(reply.id);
      if (reply.version !== 1 || reply.generation !== this.generation || !pending) {
        if (reply.ok && reply.kind === 'video') reply.image.bitmap.close();
        return;
      }
      clearTimeout(pending.timer);
      this.pending.delete(reply.id);
      if (reply.ok) {
        this.stats = reply.stats;
        pending.resolve(reply);
      } else pending.reject(new Error(reply.error));
    };
    worker.onerror = () => this.reset();
    this.worker = worker;
    return worker;
  }
  private async request(
    asset: Asset,
    stream: Stream,
    revision: number,
    payload: { kind: 'video'; time: Rational } | { kind: 'audio'; start: Rational; end: Rational },
  ): Promise<DecodeReply> {
    if (this.disposed) throw new Error('Preview disposed.');
    const generation = this.generation;
    const key = `${asset.id}:${asset.hash}`;
    let blob = this.blobs.get(key);
    if (!blob) {
      blob = (await this.repository.resolveAsset(asset)) ?? undefined;
      if (!blob) throw new Error(`Missing media: ${asset.name}. Relink the original in Media.`);
      if (generation !== this.generation) throw new Error('Preview request cancelled.');
      if (this.blobs.size >= 6) this.blobs.delete(this.blobs.keys().next().value!);
      this.blobs.set(key, blob);
    }
    if (this.pending.size >= 8) throw new Error('Preview queue is full. Pause and retry.');
    const worker = this.start(),
      id = ++this.serial;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.reset();
        reject(new Error('Media decode timed out. Play or seek to retry.'));
      }, 15000);
      this.pending.set(id, { resolve, reject, timer });
      const request: DecodeRequest = {
        version: 1,
        id,
        generation,
        revision,
        asset,
        stream,
        blob,
        ...payload,
      };
      try {
        worker.postMessage(request);
      } catch (e) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(e);
      }
    });
  }
  async video(asset: Asset, stream: Stream, time: Rational, revision: number) {
    const generation = this.generation;
    await this.effects.releaseContext();
    if (this.disposed || generation !== this.generation)
      throw new Error('Preview cancelled or disposed.');
    const reply = await this.request(asset, stream, revision, { kind: 'video', time });
    if (!reply.ok || reply.kind !== 'video') throw new Error('Unexpected video response.');
    return reply.image;
  }
  async audio(asset: Asset, stream: Stream, start: Rational, end: Rational, revision: number) {
    const reply = await this.request(asset, stream, revision, { kind: 'audio', start, end });
    if (!reply.ok || reply.kind !== 'audio') throw new Error('Unexpected audio response.');
    return reply.blocks;
  }
  reset() {
    this.effects.reset();
    this.staticMedia.reset();
    this.generation++;
    this.worker?.terminate();
    this.worker = null;
    this.stats = null;
    this.blobs.clear();
    for (const pending of this.pending.values()) {
      clearTimeout(pending.timer);
      pending.reject(
        new Error('Preview request cancelled or worker failed. Seek or play to retry.'),
      );
    }
    this.pending.clear();
  }
  dispose() {
    this.disposed = true;
    this.reset();
    this.repository.close();
    void this.effects.dispose();
  }
  diagnostics() {
    return {
      workers: (this.worker ? 1 : 0) + this.staticMedia.diagnostics().workers,
      pending: this.pending.size + this.staticMedia.diagnostics().pending,
      generation: this.generation,
      decoder: this.stats,
      static: this.staticMedia.diagnostics().stats ?? null,
      effects: this.effects.diagnostics(),
    };
  }
}
