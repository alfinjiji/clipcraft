import {
  sequenceOf,
  extent,
  frameTime,
  rational,
  decimalTime,
  add,
  floorFrames,
} from '@clipcraft/project-schema';
import type { Project, Rational } from '@clipcraft/project-schema';
import type { PreviewMedia } from '@clipcraft/media-engine';
import { renderFrame, audioChunk, ceilSamples, seconds } from './evaluator';

export type PlaybackStatus = 'paused' | 'loading' | 'playing' | 'ended' | 'error';
export interface PlaybackState {
  status: PlaybackStatus;
  playheadFrame: number;
  message: string | null;
}
export interface PlaybackMetrics {
  renderedFrames: number;
  droppedFrames: number;
  lastSeekMs: number;
  lastRenderMs: number;
  maxAvOffsetMs: number;
  expiredCompositions: number;
  clippedSamples: number;
  lastClippedSamples: number;
  underruns: number;
  bitmapsHeld: number;
  bitmapsOpened: number;
  bitmapsClosed: number;
  peakBitmapsHeld: number;
  compositionsHeld: number;
  compositionsOpened: number;
  compositionsClosed: number;
  peakCompositionsHeld: number;
  maxFrameHoldPastIntervalMs: number;
}
export function clockFrame(origin: Rational, elapsed: number, fps: Rational) {
  return floorFrames(add(origin, decimalTime(Math.max(0, elapsed))), fps);
}
export function timecode(frame: number, fps: Rational) {
  const t = seconds(frameTime(frame, fps));
  const whole = Math.floor(t);
  return `${String(Math.floor(whole / 3600)).padStart(2, '0')}:${String(Math.floor(whole / 60) % 60).padStart(2, '0')}:${String(whole % 60).padStart(2, '0')}.${String(Math.floor((t - whole) * 1000 + 1e-7)).padStart(3, '0')}`;
}
/** Master clock: AudioContext, including silent video. No HTML media elements contribute audio. */
export class PlaybackController {
  private project: Project;
  private state: PlaybackState = { status: 'paused', playheadFrame: 0, message: null };
  private generation = 0;
  private disposed = false;
  private context: AudioContext | null = null;
  private sources = new Map<AudioBufferSourceNode, number>();
  private raf = 0;
  private anchor = rational(0);
  private clockOrigin = 0;
  private scheduledUntil = 0;
  private nextSample = 0;
  private mixing = false;
  private rendering = false;
  private lastPresented = -1;
  private lastPrepared = -1;
  private prepared = new Map<number, ImageBitmap>();
  private surface: OffscreenCanvas | HTMLCanvasElement;
  readonly metrics: PlaybackMetrics = {
    renderedFrames: 0,
    droppedFrames: 0,
    lastSeekMs: 0,
    lastRenderMs: 0,
    maxAvOffsetMs: 0,
    expiredCompositions: 0,
    clippedSamples: 0,
    lastClippedSamples: 0,
    underruns: 0,
    bitmapsHeld: 0,
    bitmapsOpened: 0,
    bitmapsClosed: 0,
    peakBitmapsHeld: 0,
    compositionsHeld: 0,
    compositionsOpened: 0,
    compositionsClosed: 0,
    peakCompositionsHeld: 0,
    maxFrameHoldPastIntervalMs: 0,
  };
  constructor(
    project: Project,
    private media: PreviewMedia,
    private canvas: HTMLCanvasElement,
    private notify: (state: PlaybackState) => void,
    private notifyMetrics: (diagnostics: string) => void = () => {},
  ) {
    this.project = project;
    this.surface =
      typeof OffscreenCanvas === 'undefined'
        ? document.createElement('canvas')
        : new OffscreenCanvas(canvas.width, canvas.height);
    document.addEventListener('visibilitychange', this.visibility);
  }
  private visibility = () => {
    if (document.hidden && (this.state.status === 'playing' || this.state.status === 'loading'))
      this.pause('Playback paused because the tab is hidden.');
  };
  private publish(patch: Partial<PlaybackState>) {
    if (!this.disposed) {
      this.state = { ...this.state, ...patch };
      this.notify({ ...this.state });
      this.notifyMetrics(JSON.stringify(this.diagnostics()));
    }
  }
  private stopSources() {
    for (const source of this.sources.keys()) {
      source.onended = null;
      try {
        source.stop();
      } catch {
        /* Already ended. */
      }
      source.disconnect();
    }
    this.sources.clear();
  }
  private cancel() {
    this.generation++;
    cancelAnimationFrame(this.raf);
    this.raf = 0;
    this.stopSources();
    this.media.reset();
    this.rendering = false;
    this.mixing = false;
    this.clearPrepared();
    this.lastPrepared = -1;
  }
  private releaseComposition(image: ImageBitmap) {
    image.close();
    this.metrics.compositionsClosed++;
    this.metrics.compositionsHeld--;
  }
  private clearPrepared() {
    for (const image of this.prepared.values()) this.releaseComposition(image);
    this.prepared.clear();
  }
  private valid(generation: number) {
    return !this.disposed && generation === this.generation;
  }
  private fail(error: unknown, generation: number) {
    if (!this.valid(generation)) return;
    const message =
      error instanceof Error ? error.message : 'Preview failed. Seek or play to retry.';
    this.cancel();
    const output = this.canvas.getContext('2d');
    output?.clearRect(0, 0, this.canvas.width, this.canvas.height);
    delete this.canvas.dataset.frame;
    this.publish({ status: 'error', message });
    void this.context?.suspend().catch(() => {});
  }
  private async build(frame: number, generation: number): Promise<ImageBitmap | undefined> {
    const start = performance.now();
    // Assigning an unchanged canvas size still resets its GPU backing store/context.
    // Composition clears each frame; resize only when the preview dimensions change.
    if (this.surface.width !== this.canvas.width) this.surface.width = this.canvas.width;
    if (this.surface.height !== this.canvas.height) this.surface.height = this.canvas.height;
    const context = this.surface.getContext('2d') as
      CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D | null;
    if (!context) throw new Error('Canvas 2D is unavailable. Use a supported desktop browser.');
    const result = await renderFrame(
      this.project,
      frame,
      this.media,
      context,
      this.surface.width,
      this.surface.height,
      () => this.valid(generation),
      (delta) => {
        this.metrics.bitmapsHeld += delta;
        if (delta === 1) this.metrics.bitmapsOpened++;
        else this.metrics.bitmapsClosed++;
        this.metrics.peakBitmapsHeld = Math.max(
          this.metrics.peakBitmapsHeld,
          this.metrics.bitmapsHeld,
        );
      },
    );
    if (!result || !this.valid(generation)) return;
    const image =
      typeof OffscreenCanvas !== 'undefined' && this.surface instanceof OffscreenCanvas
        ? this.surface.transferToImageBitmap()
        : await createImageBitmap(this.surface);
    this.metrics.compositionsOpened++;
    this.metrics.compositionsHeld++;
    this.metrics.peakCompositionsHeld = Math.max(
      this.metrics.peakCompositionsHeld,
      this.metrics.compositionsHeld,
    );
    this.metrics.lastRenderMs = performance.now() - start;
    if (!this.valid(generation)) {
      this.releaseComposition(image);
      return;
    }
    return image;
  }
  private present(image: ImageBitmap, frame: number, generation: number) {
    try {
      const seq = sequenceOf(this.project);
      const frameStart = seconds(frameTime(frame, seq.fps));
      const frameEnd = seconds(frameTime(frame + 1, seq.fps));
      const anchor = seconds(this.anchor);
      const output = this.canvas.getContext('2d');
      if (!output) throw new Error('Preview canvas is unavailable.');
      // Do all rational conversion and Canvas acquisition before the final clock read.
      // This native boundary check uses the exact frame interval converted once to seconds.
      if (this.state.status === 'playing') {
        const now = anchor + Math.max(0, this.context!.currentTime - this.clockOrigin);
        if (now < frameStart || now >= frameEnd) {
          this.metrics.expiredCompositions++;
          return;
        }
      }
      // Compositions cover the entire surface with an opaque background. Clearing first
      // is redundant and inserts work between the freshness check and the Canvas write.
      output.drawImage(image, 0, 0, this.canvas.width, this.canvas.height);
      // Preserve the original post-draw metric; use this same clock sample for the audit
      // dataset instead of taking another sample from a later audio rendering quantum.
      const timelineTime =
        this.state.status === 'playing'
          ? anchor + Math.max(0, this.context!.currentTime - this.clockOrigin)
          : frameStart;
      this.metrics.renderedFrames++;
      if (this.state.status === 'playing') {
        if (this.lastPresented >= 0)
          this.metrics.droppedFrames += Math.max(0, frame - this.lastPresented - 1);
        this.metrics.maxAvOffsetMs = Math.max(
          this.metrics.maxAvOffsetMs,
          Math.abs(timelineTime - frameStart) * 1000,
        );
      }
      this.lastPresented = frame;
      this.canvas.dataset.frame = String(frame);
      this.canvas.dataset.revision = String(this.project.revision);
      this.canvas.dataset.generation = String(generation);
      this.canvas.dataset.playing = String(this.state.status === 'playing');
      this.canvas.dataset.timelineSeconds = String(timelineTime);
    } finally {
      this.releaseComposition(image);
    }
    this.notifyMetrics(JSON.stringify(this.diagnostics()));
  }
  private async draw(frame: number, generation: number) {
    const image = await this.build(frame, generation);
    if (!image) return;
    if (this.valid(generation)) this.present(image, frame, generation);
    else this.releaseComposition(image);
  }
  private async fillFrames(generation: number) {
    const seq = sequenceOf(this.project),
      end = extent(seq);
    for (let attempt = 0; attempt < 5 && this.valid(generation); attempt++) {
      const currentFrame = Math.min(
        end - 1,
        clockFrame(this.anchor, this.context!.currentTime - this.clockOrigin, seq.fps),
      );
      for (const [frame, image] of this.prepared)
        if (frame < currentFrame) {
          this.prepared.delete(frame);
          this.releaseComposition(image);
        }
      if (this.prepared.size >= 5) return;
      // A frame requested at the current clock time may already be stale on completion.
      // Aim ahead using the measured render latency (at most 500 ms), and keep source
      // requests monotonic. Presentation still accepts only the clock's current frame.
      const fps = Number(seq.fps.num) / Number(seq.fps.den);
      const lead = Math.min(
        Math.ceil(fps * 0.5),
        Math.max(1, Math.ceil((this.metrics.lastRenderMs * fps) / 1000) + 1),
      );
      const target = Math.max(Math.min(end - 1, currentFrame + lead), this.lastPrepared + 1);
      if (target >= end) return;
      const image = await this.build(target, generation);
      if (!image) return;
      if (!this.valid(generation)) {
        this.releaseComposition(image);
        return;
      }
      this.prepared.set(target, image);
      this.lastPrepared = target;
    }
  }
  async seek(frame: number) {
    await this.seekFrame(frame, null);
  }
  private async seekFrame(frame: number, message: string | null) {
    if (this.disposed) return;
    this.cancel();
    const generation = this.generation;
    frame = Math.max(0, Math.min(extent(sequenceOf(this.project)), Math.round(frame)));
    this.anchor = frameTime(frame, sequenceOf(this.project).fps);
    this.publish({ status: 'loading', playheadFrame: frame, message });
    void this.context?.suspend().catch(() => {});
    const start = performance.now();
    try {
      await this.draw(frame, generation);
      if (this.valid(generation)) {
        this.metrics.lastSeekMs = performance.now() - start;
        this.publish({
          status: frame === extent(sequenceOf(this.project)) && frame > 0 ? 'ended' : 'paused',
        });
      }
    } catch (e) {
      this.fail(e, generation);
    }
  }
  setProject(project: Project, frame: number) {
    this.project = project;
    void this.seek(frame);
  }
  resize(width: number, height: number) {
    if (
      this.disposed ||
      width < 1 ||
      height < 1 ||
      (width === this.canvas.width && height === this.canvas.height)
    )
      return;
    this.canvas.width = width;
    this.canvas.height = height;
    // Resizing invalidates composition without interrupting the master audio clock.
    if (this.state.status === 'playing' || this.state.status === 'loading') {
      // Resizing during pre-roll must not turn the active Play request into a seek/pause.
      this.clearPrepared();
      this.lastPresented = -1;
      this.lastPrepared = -1;
    } else {
      // A delayed resize can follow an audio suspension. Redrawing the same
      // cursor must retain its pause reason; an explicit seek still clears it.
      void this.seekFrame(this.state.playheadFrame, this.state.message);
    }
  }
  pause(message: string | null = null) {
    if (this.disposed) return;
    const elapsed = this.context ? Math.max(0, this.context.currentTime - this.clockOrigin) : 0;
    const frame =
      this.state.status === 'playing' && this.context
        ? Math.min(
            extent(sequenceOf(this.project)),
            clockFrame(this.anchor, elapsed, sequenceOf(this.project).fps),
          )
        : this.state.playheadFrame;
    const cursor =
      this.state.status === 'playing' && this.context
        ? add(this.anchor, decimalTime(elapsed))
        : this.anchor;
    this.cancel();
    this.anchor = cursor;
    this.publish({ status: 'paused', playheadFrame: frame, message });
    void this.context?.suspend().catch(() => {});
    const generation = this.generation;
    void this.draw(frame, generation).catch((e) => this.fail(e, generation));
  }
  stop() {
    void this.seek(0);
  }
  step(delta: number) {
    void this.seek(this.state.playheadFrame + delta);
  }
  private schedule(chunk: Awaited<ReturnType<typeof audioChunk>>, startSample: number) {
    const context = this.context!;
    // Retire completed nodes even if their onended task has not run yet.
    for (const [source, end] of this.sources) {
      if (end > context.currentTime) continue;
      source.onended = null;
      source.disconnect();
      this.sources.delete(source);
    }
    if (this.sources.size >= 5)
      throw new Error('Audio scheduling exceeded its five-buffer budget. Stop and retry.');
    const buffer = context.createBuffer(2, chunk.left.length, 48000);
    buffer.copyToChannel(chunk.left, 0);
    buffer.copyToChannel(chunk.right, 1);
    const source = context.createBufferSource();
    source.buffer = buffer;
    source.connect(context.destination);
    source.onended = () => {
      this.sources.delete(source);
      source.disconnect();
    };
    const when = this.clockOrigin + startSample / 48000 - seconds(this.anchor);
    if (when < context.currentTime - 0.001) {
      source.disconnect();
      throw new Error('Audio scheduling underrun. Playback paused; Play to retry.');
    }
    source.start(when);
    this.sources.set(source, when + buffer.duration);
    this.scheduledUntil = when + buffer.duration;
    this.nextSample = startSample + chunk.left.length;
    this.metrics.clippedSamples += chunk.clippedSamples;
    this.metrics.lastClippedSamples = chunk.clippedSamples;
  }
  async play() {
    if (this.disposed || this.state.status === 'playing') return;
    const seq = sequenceOf(this.project),
      end = extent(seq);
    if (!end) return;
    this.cancel();
    const generation = this.generation;
    const frame = this.state.playheadFrame >= end ? 0 : this.state.playheadFrame;
    if (this.state.playheadFrame >= end) this.anchor = frameTime(0, seq.fps);
    this.lastPresented = -1;
    this.publish({ status: 'loading', playheadFrame: frame, message: null });
    try {
      // resume is invoked immediately from the user's Play gesture, before decoder awaits.
      if (!this.context || this.context.state === 'closed') {
        this.context = new AudioContext({ sampleRate: 48000 });
        this.context.onstatechange = () => {
          if (this.state.status === 'playing' && this.context?.state !== 'running')
            this.pause('Audio context suspended. Press Play to resume.');
        };
      }
      await this.context.resume();
      if (this.context.state !== 'running')
        throw new Error('Audio is blocked by the browser. Press Play to enable it.');
      await this.media.preparePlayback?.(this.project, frame);
      if (!this.valid(generation)) return;
      await this.media.prepareStatic?.(
        this.project,
        Math.max(this.canvas.width, this.canvas.height),
      );
      if (!this.valid(generation)) return;
      const firstSample = ceilSamples(this.anchor),
        totalSamples = ceilSamples(frameTime(end, seq.fps));
      await this.draw(frame, generation);
      const chunks: { start: number; chunk: Awaited<ReturnType<typeof audioChunk>> }[] = [];
      for (
        let sample = firstSample;
        sample < Math.min(firstSample + 96000, totalSamples);
        sample += 24000
      ) {
        const chunk = await audioChunk(
          this.project,
          sample,
          Math.min(24000, totalSamples - sample),
          this.media,
          () => this.valid(generation),
        );
        chunks.push({ start: sample, chunk });
      }
      if (!this.valid(generation)) return;
      // Prepare four future sequence frames before anchoring audio. Decode/composition can
      // then run ahead while presentation stays on the master clock, never on decode completion.
      for (let next = frame + 1; next < Math.min(end, frame + 5); next++) {
        const image = await this.build(next, generation);
        if (!image || !this.valid(generation)) {
          if (image) this.releaseComposition(image);
          return;
        }
        this.prepared.set(next, image);
        this.lastPrepared = next;
      }
      this.clockOrigin = this.context.currentTime + 0.06;
      this.scheduledUntil = this.clockOrigin;
      for (const chunk of chunks) this.schedule(chunk.chunk, chunk.start);
      this.publish({ status: 'playing', message: null });
      this.tick(generation);
    } catch (e) {
      this.fail(e, generation);
    }
  }
  private tick(generation: number) {
    if (!this.valid(generation) || this.state.status !== 'playing') return;
    const context = this.context!,
      seq = sequenceOf(this.project),
      end = extent(seq);
    const frame = Math.min(
      end,
      clockFrame(this.anchor, context.currentTime - this.clockOrigin, seq.fps),
    );
    if (this.lastPresented >= 0)
      this.metrics.maxFrameHoldPastIntervalMs = Math.max(
        this.metrics.maxFrameHoldPastIntervalMs,
        Math.max(
          0,
          seconds(this.anchor) +
            Math.max(0, context.currentTime - this.clockOrigin) -
            seconds(frameTime(this.lastPresented + 1, seq.fps)),
        ) * 1000,
      );
    if (frame >= end) {
      if (this.lastPresented >= 0)
        this.metrics.droppedFrames += Math.max(0, end - this.lastPresented - 1);
      this.cancel();
      this.anchor = frameTime(end, seq.fps);
      this.publish({ status: 'ended', playheadFrame: end, message: null });
      const next = this.generation;
      void this.draw(end, next).catch((e) => this.fail(e, next));
      void context.suspend().catch(() => {});
      return;
    }
    if (
      context.currentTime > this.scheduledUntil - 0.02 &&
      this.nextSample < ceilSamples(frameTime(end, seq.fps))
    ) {
      this.metrics.underruns++;
      this.pause('Audio buffer underrun. Playback paused; press Play to retry.');
      return;
    }
    // Present before publishing the cursor: subscribers must not sit between clock
    // selection and the Canvas write. present also rechecks at the draw boundary.
    const image = this.prepared.get(frame);
    if (image) {
      this.prepared.delete(frame);
      try {
        this.present(image, frame, generation);
      } catch (e) {
        this.fail(e, generation);
        return;
      }
    }
    if (this.state.playheadFrame !== frame) this.publish({ playheadFrame: frame });
    // Refill bounded audio headroom before enqueueing more video work in the serial worker.
    const totalSamples = ceilSamples(frameTime(end, seq.fps));
    if (
      !this.mixing &&
      this.nextSample < totalSamples &&
      this.scheduledUntil - context.currentTime < 1.5
    ) {
      this.mixing = true;
      const startSample = this.nextSample;
      void audioChunk(
        this.project,
        startSample,
        Math.min(24000, totalSamples - startSample),
        this.media,
        () => this.valid(generation),
      )
        .then((chunk) => {
          if (this.valid(generation)) this.schedule(chunk, startSample);
        })
        .catch((e) => this.fail(e, generation))
        .finally(() => {
          if (this.valid(generation)) this.mixing = false;
        });
    }
    if (!this.rendering) {
      this.rendering = true;
      void this.fillFrames(generation)
        .catch((e) => this.fail(e, generation))
        .finally(() => {
          if (this.valid(generation)) this.rendering = false;
        });
    }
    this.raf = requestAnimationFrame(() => this.tick(generation));
  }
  diagnostics() {
    return {
      ...this.metrics,
      status: this.state.status,
      projectId: this.project.id,
      revision: this.project.revision,
      sources: this.sources.size,
      audioState: this.context?.state ?? 'not-created',
      audioSampleRate: this.context?.sampleRate ?? null,
      playheadFrame: this.state.playheadFrame,
      bufferedAudioSeconds:
        this.state.status === 'playing' && this.context
          ? Math.max(0, this.scheduledUntil - this.context.currentTime)
          : 0,
      masterTime:
        this.state.status === 'playing' && this.context
          ? seconds(this.anchor) + Math.max(0, this.context.currentTime - this.clockOrigin)
          : seconds(this.anchor),
      media: this.media.diagnostics(),
    };
  }
  dispose() {
    this.cancel();
    this.disposed = true;
    document.removeEventListener('visibilitychange', this.visibility);
    this.media.dispose();
    if (this.context) {
      this.context.onstatechange = null;
      void this.context.close().catch(() => {});
      this.context = null;
    }
    this.surface.width = 1;
    this.surface.height = 1;
  }
}
