import { add, sub, mul, compare, rational, frameTime, ZERO, ONE } from './time';
import type { Rational } from './time';
import type { Clip, Project, Sequence } from './model';

export type ColorPreset = 'warm' | 'cool' | 'mono' | 'vivid';
interface EffectBase {
  version: 1;
  enabled: boolean;
}
export interface Adjustment extends EffectBase {
  amount: number;
}
export interface PresetEffect extends EffectBase {
  preset: ColorPreset;
  intensity: number;
}
export interface ClipFade extends EffectBase {
  startFrame: number;
  durationFrames: number;
}
export interface VisualEffects {
  preset: PresetEffect | null;
  brightness: Adjustment | null;
  contrast: Adjustment | null;
  saturation: Adjustment | null;
  blur: Adjustment | null;
  fadeIn: ClipFade | null;
  fadeOut: ClipFade | null;
}
export type EffectSlot = keyof VisualEffects;
export type TransitionKind = 'crossfade' | 'dissolve' | 'fade-to-black';
export interface Transition {
  id: string;
  version: 1;
  enabled: boolean;
  trackId: string;
  fromClipId: string;
  toClipId: string;
  kind: TransitionKind;
  durationFrames: number;
}
export const neutralVisualEffects = (): VisualEffects => ({
  preset: null,
  brightness: null,
  contrast: null,
  saturation: null,
  blur: null,
  fadeIn: null,
  fadeOut: null,
});
export const EFFECT_LIMITS = {
  brightness: [-100, 100, 0],
  contrast: [-100, 100, 0],
  saturation: [0, 200, 100],
  blur: [0, 24, 0],
} as const;
/** Immutable version-1 recipes: encoded SDR RGB, integer basis points. */
export const COLOR_PRESETS = {
  warm: { offset: [400, 0, -400], contrast: 10400, saturation: 10800 },
  cool: { offset: [-300, 0, 400], contrast: 10200, saturation: 9500 },
  mono: { offset: [0, 0, 0], contrast: 10400, saturation: 0 },
  vivid: { offset: [150, 150, 150], contrast: 11200, saturation: 12500 },
} as const;
for (const recipe of Object.values(COLOR_PRESETS)) {
  Object.freeze(recipe.offset);
  Object.freeze(recipe);
}
Object.freeze(COLOR_PRESETS);
const div = (a: Rational, b: Rational) => mul(a, rational(b.den, b.num));
const MAX_FADE_FRAMES = 86400 * 240;
function exact(value: unknown, keys: string[], path: string): Record<string, unknown> {
  if (
    !value ||
    typeof value !== 'object' ||
    Array.isArray(value) ||
    Object.keys(value).length !== keys.length ||
    keys.some((k) => !Object.hasOwn(value, k))
  )
    throw new Error(`${path}: exact descriptor fields required.`);
  return value as Record<string, unknown>;
}
function integer(value: unknown, min: number, max: number, path: string): asserts value is number {
  if (!Number.isSafeInteger(value) || Number(value) < min || Number(value) > max)
    throw new Error(`${path}: integer outside supported bounds.`);
}
function base(value: Record<string, unknown>, path: string) {
  if (value.version !== 1 || typeof value.enabled !== 'boolean')
    throw new Error(`${path}: unsupported version or enable flag.`);
}
export function validateVisualEffects(value: unknown): asserts value is VisualEffects {
  const effects = exact(value, Object.keys(neutralVisualEffects()), 'visualEffects');
  for (const [slot, value] of Object.entries(effects)) {
    if (value === null) continue;
    const v = exact(
      value,
      [
        'version',
        'enabled',
        ...(slot === 'preset'
          ? ['preset', 'intensity']
          : slot === 'fadeIn' || slot === 'fadeOut'
            ? ['startFrame', 'durationFrames']
            : ['amount']),
      ],
      slot,
    );
    base(v, slot);
    if (slot === 'preset') {
      if (typeof v.preset !== 'string' || !Object.hasOwn(COLOR_PRESETS, v.preset))
        throw new Error('preset: unknown color preset.');
      integer(v.intensity, 0, 100, 'preset.intensity');
    } else if (slot === 'fadeIn' || slot === 'fadeOut') {
      integer(v.startFrame, -MAX_FADE_FRAMES, MAX_FADE_FRAMES, slot);
      integer(v.durationFrames, 1, MAX_FADE_FRAMES, slot);
      integer(v.startFrame + v.durationFrames, -MAX_FADE_FRAMES, MAX_FADE_FRAMES, slot + '.end');
    } else {
      const [min, max] = EFFECT_LIMITS[slot as keyof typeof EFFECT_LIMITS];
      integer(v.amount, min, max, slot);
    }
  }
  const e = value as VisualEffects;
  if (
    e.fadeIn?.enabled &&
    e.fadeOut?.enabled &&
    e.fadeIn.startFrame < e.fadeOut.startFrame + e.fadeOut.durationFrames &&
    e.fadeOut.startFrame < e.fadeIn.startFrame + e.fadeIn.durationFrames
  )
    throw new Error('Visual fade ramps overlap. Shorten or disable one fade.');
}
const unit = (v: Rational) => (compare(v, ZERO) < 0 ? ZERO : compare(v, ONE) > 0 ? ONE : v);
/** Time is exact until the final alpha weight; ramp phase survives trim/split. */
export function clipFadeGain(clip: Clip, time: Rational, sequence: Sequence): number {
  const e = clip.visualEffects;
  if (!e) return 1;
  const local = div(
    sub(time, frameTime(clip.startFrame, sequence.fps)),
    frameTime(1, sequence.fps),
  );
  let gain = ONE;
  for (const slot of ['fadeIn', 'fadeOut'] as const) {
    const fade = e[slot];
    if (!fade?.enabled) continue;
    const ramp = unit(div(sub(local, rational(fade.startFrame)), rational(fade.durationFrames)));
    gain = mul(gain, slot === 'fadeIn' ? ramp : sub(ONE, ramp));
  }
  return Number(gain.num) / Number(gain.den);
}
export function shiftFadePhase(effects: VisualEffects | null, delta: number): VisualEffects | null {
  if (!effects) return null;
  return {
    ...effects,
    fadeIn: effects.fadeIn
      ? { ...effects.fadeIn, startFrame: effects.fadeIn.startFrame - delta }
      : null,
    fadeOut: effects.fadeOut
      ? { ...effects.fadeOut, startFrame: effects.fadeOut.startFrame - delta }
      : null,
  };
}
export function pixelEffectsEnabled(clip: Clip): boolean {
  const e = clip.visualEffects;
  if (!e) return false;
  return (
    Boolean(e.preset?.enabled && e.preset.intensity > 0) ||
    (['brightness', 'contrast', 'saturation', 'blur'] as const).some(
      (slot) => e[slot]?.enabled && e[slot]!.amount !== EFFECT_LIMITS[slot][2],
    )
  );
}
export function transitionWindow(sequence: Sequence, transition: Transition) {
  const a = sequence.clips.find((c) => c.id === transition.fromClipId),
    b = sequence.clips.find((c) => c.id === transition.toClipId);
  if (!a || !b) throw new Error('Transition endpoint is missing.');
  const cut = b.startFrame,
    left = Math.floor(transition.durationFrames / 2),
    right = transition.durationFrames - left;
  return { a, b, cut, left, right, start: cut - left, end: cut + right };
}
export function transitionActive(sequence: Sequence, transition: Transition) {
  if (!transition.enabled || !sequence.tracks.some((t) => t.id === transition.trackId && t.visible))
    return false;
  const { a, b } = transitionWindow(sequence, transition);
  return a.enabled && b.enabled;
}
export function transitionWeights(sequence: Sequence, transition: Transition, time: Rational) {
  const w = transitionWindow(sequence, transition);
  const p = unit(
    div(
      sub(time, frameTime(w.start, sequence.fps)),
      frameTime(transition.durationFrames, sequence.fps),
    ),
  );
  const progress = Number(p.num) / Number(p.den);
  if (transition.kind === 'fade-to-black') {
    if (compare(time, frameTime(w.cut, sequence.fps)) < 0) {
      const q = unit(
        div(sub(time, frameTime(w.start, sequence.fps)), frameTime(w.left, sequence.fps)),
      );
      const black = Number(q.num) / Number(q.den);
      return { first: 1 - black, second: 0, black, progress };
    }
    const q = unit(
      div(sub(time, frameTime(w.cut, sequence.fps)), frameTime(w.right, sequence.fps)),
    );
    const second = Number(q.num) / Number(q.den);
    return { first: 0, second, black: 1 - second, progress };
  }
  const second =
    transition.kind === 'dissolve' ? progress * progress * (3 - 2 * progress) : progress;
  return { first: 1 - second, second, black: 0, progress };
}
export function validateTransitions(project: Project, sequence: Sequence) {
  if (
    !Array.isArray(sequence.transitions) ||
    sequence.transitions.length > Math.max(0, sequence.clips.length - 1)
  )
    throw new Error('transitions: too many edges.');
  const ids = new Set<string>(),
    cuts = new Set<string>(),
    active: (ReturnType<typeof transitionWindow> & { kind: TransitionKind })[] = [];
  for (const edge of sequence.transitions) {
    const v = exact(
      edge,
      ['id', 'version', 'enabled', 'trackId', 'fromClipId', 'toClipId', 'kind', 'durationFrames'],
      'transition',
    );
    base(v, 'transition');
    for (const k of ['id', 'trackId', 'fromClipId', 'toClipId'])
      if (
        typeof v[k] !== 'string' ||
        !(v[k] as string).length ||
        (v[k] as string).length > 128 ||
        ['__proto__', 'prototype', 'constructor'].includes(v[k] as string)
      )
        throw new Error('transition: invalid identifier.');
    if (!['crossfade', 'dissolve', 'fade-to-black'].includes(v.kind as string))
      throw new Error('transition: unsupported kind.');
    integer(
      v.durationFrames,
      2,
      Number((BigInt(sequence.fps.num) * 2n) / BigInt(sequence.fps.den)),
      'transition.duration',
    );
    const w = transitionWindow(sequence, edge),
      track = sequence.tracks.find((t) => t.id === edge.trackId);
    if (
      !track ||
      track.kind !== 'visual' ||
      w.a.kind === 'audio' ||
      w.b.kind === 'audio' ||
      w.a.id === w.b.id ||
      w.a.trackId !== track.id ||
      w.b.trackId !== track.id ||
      w.a.startFrame + w.a.durationFrames !== w.cut
    )
      throw new Error(
        'Transition needs adjacent visual clips on the same track; gaps/overlaps are unsupported.',
      );
    if (w.left > w.a.durationFrames || w.right > w.b.durationFrames)
      throw new Error('Transition window exceeds its clips.');
    const cutId = `${track.id}:${w.cut}`;
    if (ids.has(edge.id) || cuts.has(cutId)) throw new Error('Duplicate transition ID or cut.');
    ids.add(edge.id);
    cuts.add(cutId);
    if (!transitionActive(sequence, edge)) continue;
    for (const clip of [w.a, w.b]) {
      for (const fade of [clip.visualEffects?.fadeIn, clip.visualEffects?.fadeOut])
        if (
          fade?.enabled &&
          clip.startFrame + fade.startFrame < w.end &&
          clip.startFrame + fade.startFrame + fade.durationFrames > w.start
        )
          throw new Error(
            'Visual fade intersects this transition. Explicitly disable/remove the fade first.',
          );
      if (edge.kind === 'fade-to-black' || clip.kind !== 'video') continue;
      const asset = project.assets.find((a) => a.id === clip.assetId),
        stream = asset?.streams.find((s) => s.id === clip.streamId);
      if (!stream) throw new Error('Transition video stream is missing.');
      const before = clip.id === w.b.id ? frameTime(w.left, sequence.fps) : ZERO;
      const after = clip.id === w.a.id ? frameTime(w.right, sequence.fps) : ZERO;
      if (
        compare(sub(clip.sourceIn, before), stream.start) < 0 ||
        compare(add(clip.sourceOut, after), add(stream.start, stream.duration)) > 0
      )
        throw new Error(
          `${clip.id}: transition needs ${clip.id === w.a.id ? w.right + ' trailing' : w.left + ' leading'} source handle frames. Trim/place the clip explicitly first.`,
        );
    }
    active.push({ ...w, kind: edge.kind });
  }
  const byTrack = new Map<string, typeof active>();
  for (const w of active) byTrack.set(w.a.trackId, [...(byTrack.get(w.a.trackId) ?? []), w]);
  for (const windows of byTrack.values()) {
    windows.sort((a, b) => a.start - b.start);
    for (let i = 1; i < windows.length; i++)
      if (windows[i - 1]!.end > windows[i]!.start)
        throw new Error('Enabled transition windows overlap.');
  }
  // Sweep exact boundary deltas; virtual B precedes the cut and virtual A follows it.
  // No per-boundary full timeline rescan, and old documents without active edges keep their limits.
  if (active.length) {
    const events = new Map<number, [number, number]>();
    const event = (frame: number, clip: Clip, delta: number) => {
      const counts = events.get(frame) ?? [0, 0];
      counts[clip.kind === 'video' ? 0 : 1] += delta;
      events.set(frame, counts);
    };
    const visible = new Set(
      sequence.tracks.filter((t) => t.kind === 'visual' && t.visible).map((t) => t.id),
    );
    for (const clip of sequence.clips)
      if (clip.enabled && visible.has(clip.trackId)) {
        event(clip.startFrame, clip, 1);
        event(clip.startFrame + clip.durationFrames, clip, -1);
      }
    for (const w of active)
      if (w.kind !== 'fade-to-black') {
        event(w.start, w.b, 1);
        event(w.cut, w.b, -1);
        event(w.cut, w.a, 1);
        event(w.end, w.a, -1);
      }
    let video = 0,
      statics = 0;
    for (const [, delta] of [...events].sort((a, b) => a[0] - b[0])) {
      video += delta[0];
      statics += delta[1];
      if (video > 2 || statics > 4)
        throw new Error(
          'Transition exceeds two simultaneous video/four static sources. Hide/disable another layer or edit the timeline explicitly.',
        );
    }
  }
}
