import {
  sourceTimeAt,
  compositionPlanAt,
  instructionLayers,
  projectNeedsPixelRenderer,
} from './visual-plan';
import type { VisualLayer } from './visual-plan';
import {
  sequenceOf,
  sourceAt,
  frameTime,
  toMicroseconds,
  rational,
  add,
  sub,
  compare,
  mul,
  clipFadeGain,
} from '@clipcraft/project-schema';
import type {
  Project,
  Sequence,
  Clip,
  MediaClip,
  Asset,
  Stream,
  Rational,
  Transform,
} from '@clipcraft/project-schema';
import type { PreviewMedia, PcmBlock, DecodedImage } from '@clipcraft/media-engine';

export const seconds = (time: Rational) => Number(time.num) / Number(time.den);
const min = (a: Rational, b: Rational) => (compare(a, b) < 0 ? a : b);
const max = (a: Rational, b: Rational) => (compare(a, b) > 0 ? a : b);
export { sourceTimeAt } from './visual-plan';
export type { VisualLayer } from './visual-plan';
export async function visualImage(
  project: Project,
  layer: VisualLayer,
  media: PreviewMedia,
  maxAxis?: number,
) {
  if (layer.kind === 'video')
    return media.video(layer.asset, layer.stream, layer.time, project.revision);
  if (!media.staticVisual) throw new Error('Static rendering is unavailable.');
  return media.staticVisual(project, layer.clip.id, maxAxis);
}
export function visualPlan(project: Project, frame: number) {
  return visualPlanAt(project, frameTime(frame, sequenceOf(project).fps));
}
export function visualPlanAt(project: Project, time: Rational) {
  return instructionLayers(compositionPlanAt(project, time));
}
export function geometry(width: number, height: number, sequence: Sequence, transform: Transform) {
  const sx = width * transform.crop.left,
    sy = height * transform.crop.top;
  const sw = width * (1 - transform.crop.left - transform.crop.right),
    sh = height * (1 - transform.crop.top - transform.crop.bottom);
  const fit = (transform.fit === 'contain' ? Math.min : Math.max)(
    sequence.width / sw,
    sequence.height / sh,
  );
  return {
    sx,
    sy,
    sw,
    sh,
    dw: sw * fit * transform.scaleX,
    dh: sh * fit * transform.scaleY,
    x: sequence.width / 2 + transform.x,
    y: sequence.height / 2 + transform.y,
    rotation: transform.rotation,
    opacity: transform.opacity,
  };
}
type Context = CanvasRenderingContext2D | OffscreenCanvasRenderingContext2D;
/** Composition is in sequence coordinates, with one final scale and letterbox to the preview surface. */
export function compose(
  context: Context,
  width: number,
  height: number,
  sequence: Sequence,
  layers: { clip: Clip; image: DecodedImage }[],
  time?: Rational,
) {
  context.save();
  try {
    context.setTransform(1, 0, 0, 1, 0, 0);
    context.globalAlpha = 1;
    context.globalCompositeOperation = 'source-over';
    context.fillStyle = '#000000';
    context.fillRect(0, 0, width, height);
    const scale = Math.min(width / sequence.width, height / sequence.height);
    context.translate((width - sequence.width * scale) / 2, (height - sequence.height * scale) / 2);
    context.scale(scale, scale);
    context.beginPath();
    context.rect(0, 0, sequence.width, sequence.height);
    context.clip();
    context.fillStyle = sequence.background;
    context.fillRect(0, 0, sequence.width, sequence.height);
    for (const { clip, image } of layers) {
      const text = clip.kind === 'text' || clip.kind === 'caption';
      const g = geometry(
        text ? sequence.width : image.width,
        text ? sequence.height : image.height,
        sequence,
        clip.transform,
      );
      const sx = text ? image.width / sequence.width : 1,
        sy = text ? image.height / sequence.height : 1;
      context.save();
      try {
        context.translate(g.x, g.y);
        context.rotate(g.rotation);
        context.globalAlpha = g.opacity * (time ? clipFadeGain(clip, time, sequence) : 1);
        context.drawImage(
          image.bitmap,
          g.sx * sx,
          g.sy * sy,
          g.sw * sx,
          g.sh * sy,
          -g.dw / 2,
          -g.dh / 2,
          g.dw,
          g.dh,
        );
      } finally {
        context.restore();
      }
    }
  } finally {
    context.restore();
  }
}
export async function renderFrame(
  project: Project,
  frame: number,
  media: PreviewMedia,
  context: Context,
  width: number,
  height: number,
  current: () => boolean,
  ownership: (delta: 1 | -1) => void = () => {},
) {
  if (projectNeedsPixelRenderer(project) || media.useCompleteComposition?.()) {
    if (!media.renderVisual) throw new Error('Visual effects need a supported composition worker.');
    const image = await media.renderVisual(project, frameTime(frame, sequenceOf(project).fps));
    ownership(1);
    try {
      if (!current()) return false;
      presentEffectImage(context, width, height, sequenceOf(project), image);
      return true;
    } finally {
      image.bitmap.close();
      ownership(-1);
    }
  }
  const decoded: { clip: Clip; image: DecodedImage }[] = [];
  // Static preparation uses a separate bounded worker. Start it alongside video
  // retrieval so cold font/image startup does not serialize both worker bootstraps.
  // Capture rejection immediately: cancellation or video failure may return early.
  const staticReady = media.prepareStatic?.(project, Math.max(width, height)).then(
    () => ({ ok: true as const }),
    (error: unknown) => ({ ok: false as const, error }),
  );
  try {
    // Serial requests bound native decoder queues and transferred frames to two layers.
    for (const layer of visualPlan(project, frame)) {
      if (!current()) return false;
      if (layer.kind === 'static') {
        const prepared = await staticReady;
        if (prepared && !prepared.ok) throw prepared.error;
      }
      const image = await visualImage(project, layer, media, Math.max(width, height));
      decoded.push({ clip: layer.clip, image });
      ownership(1);
    }
    const prepared = await staticReady;
    if (prepared && !prepared.ok) throw prepared.error;
    if (!current()) return false;
    compose(
      context,
      width,
      height,
      sequenceOf(project),
      decoded,
      frameTime(frame, sequenceOf(project).fps),
    );
    return true;
  } finally {
    for (const layer of decoded) {
      layer.image.bitmap.close();
      ownership(-1);
    }
  }
}
/** Final display conversion only; processing resolution never changes project/export values. */
export function presentEffectImage(
  context: Context,
  width: number,
  height: number,
  sequence: Sequence,
  image: DecodedImage,
) {
  context.save();
  try {
    context.resetTransform();
    context.globalAlpha = 1;
    context.globalCompositeOperation = 'source-over';
    context.filter = 'none';
    context.fillStyle = sequence.background;
    context.fillRect(0, 0, width, height);
    const scale = Math.min(width / sequence.width, height / sequence.height),
      w = sequence.width * scale,
      h = sequence.height * scale;
    context.drawImage(image.bitmap, (width - w) / 2, (height - h) / 2, w, h);
  } finally {
    context.restore();
  }
}
export interface AudioSpan {
  clip: MediaClip;
  asset: Asset;
  stream: Stream;
  start: Rational;
  end: Rational;
  blocks: PcmBlock[];
}
export function audioPlan(project: Project, startSample: number, sampleCount: number): AudioSpan[] {
  const seq = sequenceOf(project),
    start = rational(startSample, 48000),
    end = rational(startSample + sampleCount, 48000);
  const spans: AudioSpan[] = [];
  for (const clip of seq.clips) {
    const track = seq.tracks.find((t) => t.id === clip.trackId)!;
    if (clip.kind !== 'audio' || !clip.enabled || track.muted) continue;
    const from = max(start, frameTime(clip.startFrame, seq.fps)),
      until = min(end, frameTime(clip.startFrame + clip.durationFrames, seq.fps));
    if (compare(from, until) >= 0) continue;
    const asset = project.assets.find((a) => a.id === clip.assetId)!,
      stream = asset.streams.find((s) => s.id === clip.streamId)!;
    const sourceStart = max(sourceTimeAt(clip, from, seq), stream.start),
      sourceEnd = min(sourceTimeAt(clip, until, seq), add(stream.start, stream.duration));
    if (compare(sourceStart, sourceEnd) < 0)
      spans.push({ clip, asset, stream, start: sourceStart, end: sourceEnd, blocks: [] });
  }
  const events = spans.flatMap((s) => [
    [Math.max(startSample / 48000, seconds(frameTime(s.clip.startFrame, seq.fps))), 1],
    [
      Math.min(
        (startSample + sampleCount) / 48000,
        seconds(frameTime(s.clip.startFrame + s.clip.durationFrames, seq.fps)),
      ),
      -1,
    ],
  ]);
  events.sort((a, b) => a[0]! - b[0]! || a[1]! - b[1]!);
  let active = 0;
  for (const event of events) {
    active += event[1]!;
    if (active > 4)
      throw new Error(
        'Preview supports four simultaneous audio sources. Mute or disable additional tracks.',
      );
  }
  if (spans.length > 64) throw new Error('Audio cut density exceeds the bounded preview chunk.');
  return spans;
}
export function envelope(clip: Clip, localSeconds: number, sequence: Sequence): number {
  const duration = seconds(frameTime(clip.durationFrames, sequence.fps));
  const fadeIn = seconds(frameTime(clip.audio.fadeInFrames, sequence.fps)),
    fadeOut = seconds(frameTime(clip.audio.fadeOutFrames, sequence.fps));
  return (
    10 ** (clip.audio.gainDb / 20) *
    Math.min(
      1,
      fadeIn ? localSeconds / fadeIn : 1,
      fadeOut ? (duration - localSeconds) / fadeOut : 1,
    )
  );
}
/** Version 1: absolute-time linear interpolation, mono duplication, sum then hard limit. No accumulated phase. */
export function mixPcm(
  sequence: Sequence,
  startSample: number,
  sampleCount: number,
  spans: AudioSpan[],
) {
  const left = new Float32Array(sampleCount),
    right = new Float32Array(sampleCount);
  for (const span of spans) {
    const fadeIn = seconds(frameTime(span.clip.audio.fadeInFrames, sequence.fps));
    const fadeOut = seconds(frameTime(span.clip.audio.fadeOutFrames, sequence.fps));
    const duration = seconds(frameTime(span.clip.durationFrames, sequence.fps));
    const linearGain = 10 ** (span.clip.audio.gainDb / 20);
    const outputs = [left, right];
    const clipStart = seconds(frameTime(span.clip.startFrame, sequence.fps)),
      clipEnd = seconds(frameTime(span.clip.startFrame + span.clip.durationFrames, sequence.fps));
    const sourceOffset = seconds(
      sub(span.clip.sourceIn, frameTime(span.clip.startFrame, sequence.fps)),
    );
    const coverageStart = seconds(span.stream.start),
      coverageEnd = seconds(add(span.stream.start, span.stream.duration));
    let blockIndex = 0;
    for (let i = 0; i < sampleCount; i++) {
      const time = (startSample + i) / 48000;
      if (time < clipStart || time >= clipEnd) continue;
      const source = time + sourceOffset;
      if (source < coverageStart || source >= coverageEnd) continue; // Known linked-stream padding only.
      while (
        blockIndex + 1 < span.blocks.length &&
        span.blocks[blockIndex + 1]!.timestamp <= source + 1e-8
      )
        blockIndex++;
      const block = span.blocks[blockIndex];
      if (!block) throw new Error('Missing decoded audio inside declared stream coverage.');
      const pos = (source - block.timestamp) * block.sampleRate,
        index = Math.floor(pos + 1e-7),
        fraction = Math.max(0, pos - index);
      const size = block.planes[0]!.length;
      if (index < 0 || index >= size)
        throw new Error(
          'Discontinuous audio timestamps inside declared coverage. Use a qualified file.',
        );
      const local = time - clipStart;
      const gain =
        linearGain *
        Math.min(1, fadeIn ? local / fadeIn : 1, fadeOut ? (duration - local) / fadeOut : 1);
      for (let channel = 0; channel < 2; channel++) {
        const output = outputs[channel]!;
        const plane = block.planes[Math.min(channel, block.planes.length - 1)]!;
        const a = plane[index]!;
        const next = span.blocks[blockIndex + 1];
        const b =
          plane[index + 1] ??
          (next &&
          Math.abs(next.timestamp - (block.timestamp + size / block.sampleRate)) <
            1 / block.sampleRate
            ? next.planes[Math.min(channel, next.planes.length - 1)]![0]
            : a) ??
          a;
        output[i] = output[i]! + (a + (b - a) * fraction) * gain;
      }
    }
  }
  let clippedSamples = 0;
  for (let i = 0; i < sampleCount; i++)
    for (const plane of [left, right]) {
      if (Math.abs(plane[i]!) > 1) clippedSamples++;
      plane[i] = Math.min(1, Math.max(-1, plane[i]!));
    }
  return { left, right, clippedSamples };
}
export async function audioChunk(
  project: Project,
  startSample: number,
  sampleCount: number,
  media: PreviewMedia,
  current: () => boolean,
) {
  if (
    !Number.isSafeInteger(startSample) ||
    startSample < 0 ||
    sampleCount < 1 ||
    sampleCount > 24000
  )
    throw new Error('Invalid half-second audio chunk.');
  const spans = audioPlan(project, startSample, sampleCount);
  for (const span of spans) {
    if (!current()) throw new Error('Audio chunk cancelled.');
    // One guard sample supports interpolation across the end of a decode window.
    const end = min(
      add(span.end, rational(1, span.stream.sampleRate)),
      add(span.stream.start, span.stream.duration),
    );
    span.blocks = await media.audio(span.asset, span.stream, span.start, end, project.revision);
  }
  if (!current()) throw new Error('Audio chunk cancelled.');
  return mixPcm(sequenceOf(project), startSample, sampleCount, spans);
}
export function ceilSamples(time: Rational): number {
  const value = mul(time, rational(48000));
  return Number((BigInt(value.num) + BigInt(value.den) - 1n) / BigInt(value.den));
}
export const sourceMicroseconds = (clip: Clip, frame: number, sequence: Sequence) =>
  toMicroseconds(sourceAt(clip, frame, sequence.fps));
