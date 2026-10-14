import { MediaDecoder } from '@clipcraft/media-engine';
import type { FontSetPort, DecoderStats } from '@clipcraft/media-engine';
import {
  StaticVisuals,
  effectGrid,
  sourceRasterBound,
  sourceTimeAt,
  compositionPlanAt,
  instructionLayers,
} from '@clipcraft/rendering';
import type { PreviewTier, EffectVisualSource, VisualLease } from '@clipcraft/rendering';
import { sequenceOf, frameTime, floorFrames, extent } from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';
import { bundledFontUrls } from './font-assets';
import { EffectSourcePort } from './effect-source-port';
import type { EffectSourceRelease } from './effect-source-port';
import type { VisualLayer } from '@clipcraft/rendering';
const sourceIdentity = (trackId: string, assetId: string, streamId: string, axis: number) =>
  JSON.stringify([trackId, assetId, streamId, axis]);

/** Worker-local native resources; prepared snapshot and source/grid identity stay immutable. */
export class EffectMedia {
  private project: Project;
  private statics: StaticVisuals;
  private original = new MediaDecoder('original', 960, 32 * 1024 ** 2);
  private ports = new Map<string, EffectSourcePort>();
  private idlePorts = new Map<string, EffectSourcePort>();
  private portKeys = new Map<string, string>();
  private released: EffectSourceRelease[] = [];
  readonly grid: ReturnType<typeof effectGrid>;
  readonly stats = {
    peakTransferReservationBytes: 0,
    sourceLimited: false,
    remappedSources: 0,
    releasedSources: 0,
    balancedReleases: 0,
    reusedIdleSources: 0,
    peakSourceContexts: 0,
  };
  private recordRelease(value: EffectSourceRelease) {
    this.stats.releasedSources++;
    const l = value.lane,
      w = value.worker,
      d = w.decoder;
    const balanced =
      l.opened === l.closed &&
      !l.ownedBytes &&
      !l.ready &&
      !l.inFlight &&
      !l.active &&
      w.produced === w.transferred + w.closed &&
      (!d
        ? w.produced === 0
        : !d.inputs &&
          !d.activeOperations &&
          !d.videoCursors &&
          !d.cachedVideoBytes &&
          d.openedInputs === d.disposedInputs &&
          d.openedSamples === d.closedSamples &&
          d.cacheBitmapsOpened === d.cacheBitmapsClosed &&
          d.videoCursorStarts === d.videoCursorCloses);
    if (balanced) this.stats.balancedReleases++;
    this.released.push(value);
    // Every release is checked and counted, while per-frame diagnostic history is bounded.
    if (this.released.length > 2) this.released.shift();
    return balanced;
  }
  private allPorts() {
    return [...this.ports.values(), ...this.idlePorts.values()];
  }
  private transferReservation() {
    return this.allPorts().reduce((n, port) => n + port.reservationBytes * 3, 0);
  }
  private async evictIdle(key: string) {
    const port = this.idlePorts.get(key)!;
    this.idlePorts.delete(key);
    if (!this.recordRelease(await port.dispose()))
      throw new Error('Effect source cleanup ownership is unbalanced.');
  }
  constructor(
    project: Project,
    tier: PreviewTier | 'full',
    private files: Map<string, Blob>,
    fonts: FontSetPort,
  ) {
    this.project = project;
    const s = sequenceOf(project);
    this.grid = effectGrid(s.width, s.height, tier);
    this.statics = new StaticVisuals(
      bundledFontUrls,
      fonts,
      async (a) => this.files.get(a.id) ?? null,
      Math.max(this.grid.width, this.grid.height),
      tier === 'full',
    );
  }
  async frame(time: ReturnType<typeof frameTime>, current: () => boolean) {
    const s = sequenceOf(this.project),
      frame = floorFrames(time, s.fps),
      instructions = compositionPlanAt(this.project, time),
      videos = instructionLayers(instructions).filter(
        (l): l is Extract<VisualLayer, { kind: 'video' }> => l.kind === 'video',
      );
    const leases = new Map<string, VisualLease>();
    const release = () => {
      for (const lease of leases.values()) lease.release();
      leases.clear();
    };
    if (this.grid.approximate) {
      const specs = videos.map((layer) => ({
        layer,
        bound: sourceRasterBound(
          layer.stream.width,
          layer.stream.height,
          s,
          [layer.clip.transform],
          this.grid.width,
          this.grid.height,
        ),
      }));
      const sourceKey = (spec: (typeof specs)[number]) =>
        sourceIdentity(
          spec.layer.clip.trackId,
          spec.layer.asset.id,
          spec.layer.stream.id,
          spec.bound.axis,
        );
      const reservation = specs.reduce((n, s) => n + s.bound.bytes * 3, 0);
      if (reservation > 16 * 1024 ** 2)
        throw new Error(
          'Effect preview source transfer exceeds 16 MiB. Reduce enabled video layers or use less source magnification.',
        );
      this.stats.peakTransferReservationBytes = Math.max(
        this.stats.peakTransferReservationBytes,
        reservation,
      );
      this.stats.sourceLimited = specs.some((s) => s.bound.limited);
      const active = new Set(specs.map(({ layer }) => layer.clip.id));
      for (const [id, port] of this.ports)
        if (!active.has(id)) {
          const oldKey = this.portKeys.get(id)!;
          const replacement = specs.find(
            (spec) =>
              !this.ports.has(spec.layer.clip.id) && sourceKey(spec) === this.portKeys.get(id),
          );
          this.ports.delete(id);
          this.portKeys.delete(id);
          if (replacement) {
            const clip = replacement.layer.clip;
            port.remap((n) => sourceTimeAt(clip, frameTime(n, s.fps), s), frame);
            this.ports.set(clip.id, port);
            this.portKeys.set(clip.id, sourceKey(replacement));
            this.stats.remappedSources++;
          } else {
            // Keep at most the same two immutable native source contexts warm.
            // Idle lanes own no ready/consumer bitmap; frame delivery still invalidates.
            port.lane.invalidate();
            if (this.idlePorts.has(oldKey)) await this.evictIdle(oldKey);
            this.idlePorts.set(oldKey, port);
          }
        }
      const requests = [];
      for (const { layer, bound } of specs) {
        let port = this.ports.get(layer.clip.id);
        if (!port) {
          const key = sourceIdentity(
            layer.clip.trackId,
            layer.asset.id,
            layer.stream.id,
            bound.axis,
          );
          port = this.idlePorts.get(key);
          if (port) {
            this.idlePorts.delete(key);
            port.remap((n) => sourceTimeAt(layer.clip, frameTime(n, s.fps), s), frame);
            this.stats.reusedIdleSources++;
          } else {
            while (
              this.idlePorts.size &&
              (this.allPorts().length >= 2 ||
                this.transferReservation() + bound.bytes * 3 > 16 * 1024 ** 2)
            )
              await this.evictIdle(this.idlePorts.keys().next().value!);
            if (this.allPorts().length >= 2)
              throw new Error('At most two effect source contexts are permitted.');
            const blob = this.files.get(layer.asset.id);
            if (!blob) throw new Error(`Missing media: ${layer.asset.name}. Relink the original.`);
            port = new EffectSourcePort(bound.bytes, (n) =>
              sourceTimeAt(layer.clip, frameTime(n, s.fps), s),
            );
            this.ports.set(layer.clip.id, port);
            this.portKeys.set(layer.clip.id, key);
            await port.prepare(layer.asset, layer.stream, blob, bound.axis);
          }
          this.ports.set(layer.clip.id, port);
          this.portKeys.set(layer.clip.id, key);
        }
        requests.push({ id: layer.clip.id, port });
      }
      while (this.idlePorts.size && this.transferReservation() > 16 * 1024 ** 2)
        await this.evictIdle(this.idlePorts.keys().next().value!);
      const retainedReservation = this.transferReservation();
      if (retainedReservation > 16 * 1024 ** 2)
        throw new Error('Retained effect source transfer exceeds 16 MiB.');
      this.stats.peakTransferReservationBytes = Math.max(
        this.stats.peakTransferReservationBytes,
        retainedReservation,
      );
      this.stats.peakSourceContexts = Math.max(
        this.stats.peakSourceContexts,
        this.allPorts().length,
      );
      const outcomes = await Promise.allSettled(requests.map((r) => r.port.lane.acquire(frame)));
      let error: unknown;
      for (const [i, outcome] of outcomes.entries()) {
        if (outcome.status === 'rejected') {
          error = outcome.reason;
          continue;
        }
        let released = false;
        const acquired = outcome.value;
        leases.set(requests[i]!.id, {
          image: acquired.value,
          release: () => {
            if (!released) {
              released = true;
              acquired.release();
            }
          },
        });
      }
      if (error || !current()) {
        release();
        throw error ?? new Error('Effect decode cancelled.');
      }
      if (frame + 1 < extent(s)) {
        const next = instructionLayers(
          compositionPlanAt(this.project, frameTime(frame + 1, s.fps)),
        );
        for (const { id, port } of requests) {
          const same = next.find((l) => l.kind === 'video' && l.clip.id === id);
          if (same?.kind === 'video') port.prefetch(frame + 1, same.time);
          else {
            const clip = videos.find((l) => l.clip.id === id)!.clip;
            const candidates = next.filter(
              (l) => l.kind === 'video' && l.clip.trackId === clip.trackId,
            );
            const following = candidates.length === 1 ? candidates[0] : null;
            if (following?.kind === 'video') {
              const bound = sourceRasterBound(
                following.stream.width,
                following.stream.height,
                s,
                [following.clip.transform],
                this.grid.width,
                this.grid.height,
              );
              const identity = sourceIdentity(
                following.clip.trackId,
                following.asset.id,
                following.stream.id,
                bound.axis,
              );
              if (identity === this.portKeys.get(id)) port.prefetch(frame + 1, following.time);
            }
          }
        }
      }
    }
    const source: EffectVisualSource = {
      prepare: async (p) => this.statics.prepare(p),
      visual: async (layer) => {
        if (layer.kind === 'video') {
          const borrowed = leases.get(layer.clip.id);
          if (borrowed) return borrowed;
          if (this.grid.approximate)
            throw new Error(
              'Missing prepared video lease; the preview source path cannot be substituted.',
            );
          const blob = this.files.get(layer.asset.id);
          if (!blob) throw new Error(`Missing media: ${layer.asset.name}. Relink the original.`);
          const image = await this.original.video(layer.asset, layer.stream, blob, layer.time);
          return { image, release: () => image.bitmap.close() };
        }
        const image = await this.statics.visual(this.project, layer.clip.id);
        return { image, release: () => image.bitmap.close() };
      },
    };
    return { source, release, instructions };
  }
  invalidate() {
    for (const port of this.allPorts()) port.lane.invalidate();
  }
  diagnostics() {
    const decoders: DecoderStats[] = [
      this.original.stats,
      ...this.allPorts().flatMap((p) => (p.decoderStats ? [p.decoderStats] : [])),
    ];
    return {
      stats: { ...this.stats },
      static: { ...this.statics.stats },
      decoders: decoders.map((d) => ({ ...d })),
      aggregateCachedVideoBytes: decoders.reduce((n, d) => n + d.cachedVideoBytes, 0),
      ports: this.allPorts().map((p) => ({ ...p.lane.stats })),
      idleSourceContexts: this.idlePorts.size,
      released: this.released,
    };
  }
  async dispose() {
    this.invalidate();
    const outcomes = await Promise.allSettled(this.allPorts().map((p) => p.dispose()));
    let failure: unknown;
    for (const outcome of outcomes) {
      if (outcome.status === 'rejected') failure = outcome.reason;
      else if (!this.recordRelease(outcome.value))
        failure = new Error('Effect source cleanup ownership is unbalanced.');
    }
    this.ports.clear();
    this.idlePorts.clear();
    this.portKeys.clear();
    this.original.dispose();
    this.statics.dispose();
    this.files.clear();
    if (failure) throw failure;
    return this.diagnostics();
  }
}
