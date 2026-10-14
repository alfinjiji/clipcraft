import { LocalRepository } from '@clipcraft/media-engine';
import type { EffectsPreviewQuality, EffectsPreviewState } from '@clipcraft/media-engine';
import type { DecodedImage } from '@clipcraft/media-engine';
import {
  compositionPlanAt,
  instructionLayers,
  effectBoundaryFrames,
  pixelSettings,
} from '@clipcraft/rendering';
import type { PreviewTier } from '@clipcraft/rendering';
import { sequenceOf, frameTime, extent } from '@clipcraft/project-schema';
import type { Project, Rational } from '@clipcraft/project-schema';
export type { EffectsPreviewQuality } from '@clipcraft/media-engine';
type Reply = {
  version: 1;
  id: number;
  generation: number;
  error?: string;
  image?: DecodedImage;
  diagnostics?: unknown;
  released?: unknown;
  preparedKey?: string;
};
/** Bounded composition RPC; every accepted/stale completed bitmap has explicit ownership. */
export class WorkerEffectPreview {
  private worker: Worker | null = null;
  private serial = 0;
  private generation = 0;
  private snapshot: Project | null = null;
  private snapshotToken = 0;
  private binding: Promise<{ assetId: string; blob: Blob }[]> | null = null;
  private pending = new Map<
    number,
    {
      resolve: (r: Reply) => void;
      reject: (e: Error) => void;
      timer: ReturnType<typeof setTimeout>;
      kind: 'frame' | 'dispose';
      generation: number;
    }
  >();
  private latest: unknown = null;
  private grid: EffectsPreviewState['grid'] = null;
  private sourceLimited = false;
  private selectedTier: PreviewTier = 240;
  private qualifiedKey = '';
  private measuring = false;
  private disposed = false;
  private preparedKey = '';
  private releasing: Promise<void> | null = null;
  private lastReleased: unknown = null;
  quality: EffectsPreviewQuality = 'auto';
  readonly stats = {
    outputsOpened: 0,
    staleOutputsClosed: 0,
    contextsReleased: 0,
    forcedReleases: 0,
  };
  readonly measurements: { tier: PreviewTier; fps: number; passed: boolean }[] = [];
  constructor(private repository = new LocalRepository()) {}
  private start() {
    if (this.worker) return this.worker;
    const worker = new Worker(new URL('./effect-preview.worker.ts', import.meta.url), {
      type: 'module',
    });
    worker.onmessage = ({ data }: MessageEvent<Reply>) => {
      const p = this.pending.get(data.id);
      const expectedGeneration = p?.kind === 'dispose' ? p.generation : this.generation;
      if (data.version !== 1 || data.generation !== expectedGeneration || !p) {
        if (data.image) {
          data.image.bitmap.close();
          this.stats.staleOutputsClosed++;
        }
        return;
      }
      clearTimeout(p.timer);
      this.pending.delete(data.id);
      if (!data.error && data.preparedKey) this.preparedKey = data.preparedKey;
      if (data.diagnostics) {
        this.latest = data.diagnostics;
        const d = data.diagnostics as {
          renderer?: { grid?: EffectsPreviewState['grid'] };
          media?: { stats?: { sourceLimited?: boolean } };
        };
        this.grid = d.renderer?.grid ?? null;
        this.sourceLimited = d.media?.stats?.sourceLimited ?? false;
      }
      if (data.error) p.reject(new Error(data.error));
      else {
        if (data.image) this.stats.outputsOpened++;
        p.resolve(data);
      }
    };
    worker.onerror = () => {
      this.reset();
      worker.terminate();
      this.worker = null;
      this.preparedKey = '';
    };
    this.worker = worker;
    return worker;
  }
  private request<T extends { kind: 'frame' | 'dispose' }>(payload: T, timeout = 60000) {
    if (this.disposed) return Promise.reject(new Error('Effects preview disposed.'));
    if (this.pending.size >= 2)
      return Promise.reject(new Error('Effects composition queue is full.'));
    const worker = this.start(),
      id = ++this.serial;
    return new Promise<Reply>((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        this.reset();
        worker.terminate();
        this.worker = null;
        this.preparedKey = '';
        reject(new Error('Effects composition timed out.'));
      }, timeout);
      this.pending.set(id, {
        resolve,
        reject,
        timer,
        kind: payload.kind,
        generation: this.generation,
      });
      try {
        worker.postMessage({ version: 1, id, generation: this.generation, ...payload });
      } catch (error) {
        clearTimeout(timer);
        this.pending.delete(id);
        reject(error);
      }
    });
  }
  private async files(project: Project) {
    if (this.snapshot !== project) {
      this.snapshot = project;
      this.snapshotToken++;
      this.qualifiedKey = '';
      const s = sequenceOf(project),
        used = new Set(
          s.clips
            .filter(
              (c) =>
                c.kind !== 'audio' &&
                c.enabled &&
                s.tracks.some((t) => t.id === c.trackId && t.visible),
            )
            .map((c) => c.assetId),
        );
      this.binding = (async () => {
        const files = [];
        for (const a of project.assets.filter((a) => used.has(a.id))) {
          const blob = await this.repository.resolveAsset(a);
          if (!blob) throw new Error(`Missing media: ${a.name}. Relink the original.`);
          files.push({ assetId: a.id, blob });
        }
        return files;
      })().catch((error) => {
        if (this.snapshot === project) {
          this.snapshot = null;
          this.binding = null;
        }
        throw error;
      });
    }
    return await this.binding!;
  }
  private async at(project: Project, time: Rational, tier: PreviewTier | 'full') {
    const generation = this.generation;
    await this.releasing;
    if (generation !== this.generation) throw new Error('Effects preview cancelled.');
    const files = await this.files(project),
      snapshotToken = this.snapshotToken;
    if (generation !== this.generation) throw new Error('Effects preview cancelled.');
    const key = `${project.id}:${project.revision}:${snapshotToken}:${tier}`;
    const reply = await this.request({
      kind: 'frame',
      projectId: project.id,
      revision: project.revision,
      ...(this.preparedKey === key ? {} : { project, files }),
      time,
      tier,
      snapshotToken,
    });
    if (!reply.image) throw new Error('Missing completed effects composition.');
    return reply.image;
  }
  async render(project: Project, time: Rational) {
    const tier =
      this.quality === 'full'
        ? 'full'
        : this.quality === 'quality'
          ? 540
          : this.quality === 'performance'
            ? 240
            : this.selectedTier;
    return this.at(project, time, tier);
  }
  async preparePlayback(project: Project, start: number) {
    const generation = this.generation;
    await this.releasing;
    if (generation !== this.generation || this.disposed)
      throw new Error('Preview qualification cancelled.');
    if (this.quality === 'full') this.quality = 'auto';
    if (this.quality !== 'auto') return;
    await this.files(project);
    if (generation !== this.generation || this.disposed)
      throw new Error('Preview qualification cancelled.');
    const key = `${project.id}:${project.revision}:${this.snapshotToken}`;
    if (this.qualifiedKey === key) return;
    const s = sequenceOf(project),
      end = extent(s);
    const boundaries = [...new Set([start, ...effectBoundaryFrames(project), end])]
      .filter((f) => f >= 0 && f <= end)
      .sort((a, b) => a - b);
    const intervals = boundaries
      .slice(0, -1)
      .map((from, i) => {
        const to = boundaries[i + 1]!,
          layers = instructionLayers(compositionPlanAt(project, frameTime(from, s.fps)));
        const score = layers.reduce((n, l) => {
          const e = pixelSettings(l.clip);
          return n + (l.kind === 'video' ? 1000 : 50) + e.radius * 10 + (e.preset ? 20 : 0);
        }, 0);
        return { from, to, score };
      })
      .sort((a, b) => b.score - a.score);
    const interval = intervals[0] ?? { from: start, to: end, score: 0 };
    this.measuring = true;
    this.measurements.length = 0;
    try {
      for (const tier of [540, 360, 240] as const) {
        const times = [];
        for (let i = -5; i < 20; i++) {
          if (generation !== this.generation) throw new Error('Preview qualification cancelled.');
          const frame = interval.from + (Math.max(0, i) % Math.max(1, interval.to - interval.from)),
            at = performance.now();
          const image = await this.at(project, frameTime(frame, s.fps), tier);
          image.bitmap.close();
          if (i >= 0) times.push(performance.now() - at);
        }
        const fps = (1000 * times.length) / times.reduce((a, b) => a + b, 0),
          passed = fps > 28.5;
        this.measurements.push({ tier, fps, passed });
        if (passed) {
          this.selectedTier = tier;
          this.qualifiedKey = key;
          return;
        }
      }
      throw new Error(
        'Effects preview cannot sustain 30 FPS at the minimum tested detail on this system. Reduce enabled effects/layers; full-quality still inspection and export remain available.',
      );
    } finally {
      this.measuring = false;
    }
  }
  reset() {
    this.generation++;
    // An ongoing release already cancelled frame work. Preserve its queued disposal
    // and original acknowledgment while newer seek/frame generations are invalidated.
    if (!this.releasing)
      this.worker?.postMessage({ version: 1, id: 0, generation: this.generation, kind: 'cancel' });
    for (const [id, p] of this.pending) {
      if (p.kind === 'dispose') continue;
      clearTimeout(p.timer);
      p.reject(new Error('Effects preview cancelled.'));
      this.pending.delete(id);
    }
  }
  setQuality(quality: EffectsPreviewQuality) {
    this.quality = quality;
    this.reset();
  }
  diagnostics(): EffectsPreviewState {
    return {
      quality: this.quality,
      tier:
        this.quality === 'full'
          ? 'full'
          : this.quality === 'quality'
            ? 540
            : this.quality === 'performance'
              ? 240
              : this.selectedTier,
      measuring: this.measuring,
      grid: this.grid,
      sourceLimited: this.sourceLimited,
      measurements: [...this.measurements],
      latest: this.latest,
      released: this.lastReleased,
      outputs: { ...this.stats },
      pending: this.pending.size,
      workers: this.worker ? 1 : 0,
    };
  }
  releaseContext(): Promise<void> {
    if (this.releasing) return this.releasing;
    if (!this.worker) return Promise.resolve();
    const worker = this.worker;
    this.reset();
    const task = (async () => {
      try {
        const reply = await this.request({ kind: 'dispose' }, 1500);
        if (!reply.released) throw new Error('Missing composition release acknowledgement.');
        this.lastReleased = reply.released;
        this.stats.contextsReleased++;
      } catch (error) {
        this.stats.forcedReleases++;
        this.lastReleased = { forced: true, error: String(error) };
      } finally {
        worker.terminate();
        this.worker = null;
        this.preparedKey = '';
        this.binding = null;
        this.snapshot = null;
        this.qualifiedKey = '';
        this.latest = null;
        this.grid = null;
        this.measurements.length = 0;
      }
    })().finally(() => {
      this.releasing = null;
    });
    this.releasing = task;
    return task;
  }
  async dispose() {
    if (this.disposed) return;
    await this.releaseContext();
    this.disposed = true;
    this.repository.close();
  }
}
