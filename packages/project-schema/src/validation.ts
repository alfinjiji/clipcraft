import { rational, compare, ZERO, ONE, frameTime, add, mul } from './time';
import type { Rational } from './time';
import { sequenceOf } from './model';
import type { Project, Clip, TextStyle } from './model';
import { BUNDLED_FONTS, isMediaClip } from './model';
import { validateProject as validateV2 } from './v2-validation';
import { neutralVisualEffects, validateVisualEffects, validateTransitions } from './effects';
export class ProjectError extends Error {
  constructor(
    public readonly path: string,
    message: string,
  ) {
    super(`${path}: ${message}`);
    this.name = 'ProjectError';
  }
}
const fail: (path: string, message: string) => never = (path, message) => {
  throw new ProjectError(path, message);
};
function obj(v: unknown, p: string, keys: string[]): Record<string, unknown> {
  if (v === null || typeof v !== 'object' || Array.isArray(v)) fail(p, 'expected object');
  const r = v as Record<string, unknown>;
  for (const key of Object.keys(r)) if (!keys.includes(key)) fail(`${p}.${key}`, 'unknown field');
  for (const key of keys) if (!Object.hasOwn(r, key)) fail(`${p}.${key}`, 'missing field');
  return r;
}
function str(v: unknown, p: string, max = 1024): asserts v is string {
  if (typeof v !== 'string' || !v.length || v.length > max)
    fail(p, `expected nonempty string ≤${max}`);
}
function id(v: unknown, p: string) {
  str(v, p, 128);
  if (['__proto__', 'prototype', 'constructor'].includes(v)) fail(p, 'reserved identifier');
}
function num(
  v: unknown,
  p: string,
  min: number,
  max: number,
  integer = false,
): asserts v is number {
  if (
    typeof v !== 'number' ||
    !Number.isFinite(v) ||
    v < min ||
    v > max ||
    (integer && !Number.isSafeInteger(v))
  )
    fail(p, 'number outside supported bounds');
}
function bool(v: unknown, p: string) {
  if (typeof v !== 'boolean') fail(p, 'expected boolean');
}
function choice(v: unknown, p: string, values: unknown[]) {
  if (!values.includes(v)) fail(p, 'unsupported value');
}
function list(v: unknown, p: string, max: number): unknown[] {
  if (!Array.isArray(v) || v.length > max) fail(p, `expected array ≤${max}`);
  return v as unknown[];
}
function rat(v: unknown, p: string, positive = false): asserts v is Rational {
  const r = obj(v, p, ['num', 'den']);
  if (
    typeof r.num !== 'string' ||
    !/^-?(0|[1-9]\d{0,63})$/.test(r.num) ||
    typeof r.den !== 'string' ||
    !/^[1-9]\d{0,63}$/.test(r.den)
  )
    fail(p, 'invalid rational strings');
  const n = rational(r.num as string, r.den as string);
  if (n.num !== r.num || n.den !== r.den) fail(p, 'rational must be canonical');
  if (compare(n, ZERO) < 0 || (positive && compare(n, ZERO) === 0)) fail(p, 'negative/zero time');
}
function unique(values: unknown[], p: string) {
  const ids = values.map((v) => (v as { id: string }).id);
  if (new Set(ids).size !== ids.length) fail(p, 'duplicate IDs');
}
function strings(v: unknown, p: string, max: number) {
  const a = list(v, p, max);
  for (const s of a) id(s, p);
  if (new Set(a).size !== a.length) fail(p, 'duplicate references');
}
function walk(v: unknown, depth = 0) {
  if (depth > 32) fail('$', 'nesting exceeds 32');
  if (v && typeof v === 'object') {
    for (const [k, x] of Object.entries(v)) {
      if (['__proto__', 'constructor', 'prototype'].includes(k)) fail(k, 'unsafe key');
      walk(x, depth + 1);
    }
  }
}
/** Plain, bounded text. Glyph coverage is checked against the actual bundled font before rendering. */
export function validateText(value: unknown): asserts value is string {
  str(value, 'text', 4000);
  if (
    Array.from(value).length > 2000 ||
    value.split('\n').length > 16 ||
    Array.from(value).some((c) => {
      const n = c.codePointAt(0)!;
      return (n < 32 && n !== 10) || n === 127;
    })
  )
    fail('text', 'text exceeds 2000 code points/16 lines or contains unsupported controls');
}
export function validateTextStyle(value: unknown): asserts value is TextStyle {
  const t = obj(value, 'textStyle', [
    'fontId',
    'fontHash',
    'fontSize',
    'boxWidth',
    'boxHeight',
    'align',
    'fill',
    'outlineWidth',
    'outlineColor',
    'background',
  ]);
  if (
    typeof t.fontId !== 'string' ||
    !Object.hasOwn(BUNDLED_FONTS, t.fontId) ||
    t.fontHash !== BUNDLED_FONTS[t.fontId as keyof typeof BUNDLED_FONTS]
  )
    fail('font', 'missing or unsupported bundled font');
  num(t.fontSize, 'fontSize', 8, 256);
  num(t.boxWidth, 'boxWidth', 32, 8192);
  num(t.boxHeight, 'boxHeight', 32, 8192);
  choice(t.align, 'align', ['left', 'center', 'right']);
  num(t.outlineWidth, 'outlineWidth', 0, 8);
  for (const key of ['fill', 'outlineColor', 'background'])
    if (
      !(key === 'background' && t[key] === null) &&
      (typeof t[key] !== 'string' || !/^#[a-fA-F0-9]{6}$/.test(t[key] as string))
    )
      fail(key, 'hex color required');
}
export function validateProject(value: unknown): Project {
  walk(value);
  if (
    value &&
    typeof value === 'object' &&
    'schemaVersion' in value &&
    (value.schemaVersion === 1 || value.schemaVersion === 2)
  ) {
    try {
      const old = validateV2(value);
      return validateProject({
        ...old,
        schemaVersion: 3,
        sequences: old.sequences.map((s) => ({
          ...s,
          transitions: [],
          clips: s.clips.map((c) => ({
            ...c,
            visualEffects: c.kind === 'audio' ? null : neutralVisualEffects(),
          })),
        })),
      });
    } catch (error) {
      fail('migration', error instanceof Error ? error.message : 'Invalid old project');
    }
  }
  const p = obj(value, 'project', [
    'format',
    'schemaVersion',
    'id',
    'name',
    'revision',
    'createdAt',
    'updatedAt',
    'activeSequenceId',
    'assets',
    'sequences',
    'timelineSettings',
  ]);
  choice(p.format, 'format', ['clipcraft']);
  choice(p.schemaVersion, 'schemaVersion', [3]);
  id(p.id, 'id');
  str(p.name, 'name');
  num(p.revision, 'revision', 0, Number.MAX_SAFE_INTEGER, true);
  id(p.activeSequenceId, 'activeSequenceId');
  for (const field of ['createdAt', 'updatedAt']) {
    str(p[field], field, 32);
    if (
      !/^\d{4}-\d{2}-\d{2}T/.test(p[field] as string) ||
      !Number.isFinite(Date.parse(p[field] as string))
    )
      fail(field, 'invalid UTC timestamp');
  }
  const settings = obj(p.timelineSettings, 'timelineSettings', ['snapping', 'snapPixels']);
  bool(settings.snapping, 'snapping');
  num(settings.snapPixels, 'snapPixels', 0, 32);
  const assets = list(p.assets, 'assets', 1000);
  unique(assets, 'assets');
  for (const [i, v] of assets.entries()) {
    const path = `assets[${i}]`;
    const a = obj(v, path, [
      'id',
      'name',
      'kind',
      'byteLength',
      'hash',
      'streams',
      'width',
      'height',
    ]);
    id(a.id, path);
    str(a.name, path);
    choice(a.kind, path, ['video', 'audio', 'image']);
    num(a.byteLength, path, 1, Number.MAX_SAFE_INTEGER, true);
    if (typeof a.hash !== 'string' || !/^[a-f0-9]{64}$/.test(a.hash))
      fail(path, 'SHA-256 required');
    num(a.width, path, 0, 16384, true);
    num(a.height, path, 0, 16384, true);
    const streams = list(a.streams, path, 2);
    unique(streams, path);
    if (
      a.kind === 'image' &&
      (streams.length !== 0 || !(Number(a.width) > 0 && Number(a.height) > 0))
    )
      fail(path, 'invalid image');
    if (a.kind !== 'image' && streams.length === 0) fail(path, 'missing stream');
    for (const sv of streams) {
      const s = obj(sv, path, [
        'id',
        'kind',
        'codec',
        'start',
        'duration',
        'width',
        'height',
        'sampleRate',
        'channels',
        'rotation',
        'pixelAspect',
        'color',
        'timing',
        'sourceFps',
      ]);
      id(s.id, path);
      choice(s.kind, path, ['video', 'audio']);
      str(s.codec, path, 256);
      rat(s.start, path);
      rat(s.duration, path, true);
      if (compare(add(s.start as Rational, s.duration as Rational), rational(86400)) > 0)
        fail(path, 'source exceeds 24 hours');
      rat(s.pixelAspect, path, true);
      choice(s.color, path, ['sdr']);
      choice(s.timing, path, ['presentation']);
      if (s.sourceFps !== null) rat(s.sourceFps, path, true);
      num(s.rotation, path, 0, 270);
      if (![0, 90, 180, 270].includes(s.rotation as number)) fail(path, 'rotation');
      num(s.width, path, 0, 16384, true);
      num(s.height, path, 0, 16384, true);
      num(s.sampleRate, path, 0, 192000, true);
      num(s.channels, path, 0, 2, true);
      if (
        s.kind === 'video' &&
        (Number(s.width) < 1 || Number(s.height) < 1 || s.sampleRate !== 0 || s.channels !== 0)
      )
        fail(path, 'invalid video metadata');
      if (
        s.kind === 'audio' &&
        (Number(s.channels) < 1 || Number(s.sampleRate) < 1 || s.width !== 0 || s.height !== 0)
      )
        fail(path, 'invalid audio metadata');
    }
    if (a.kind === 'audio' && streams.some((s) => (s as { kind: string }).kind !== 'audio'))
      fail(path, 'audio asset has video');
  }
  const sequences = list(p.sequences, 'sequences', 1);
  if (sequences.length !== 1) fail('sequences', 'exactly one sequence required');
  unique(sequences, 'sequences');
  for (const sv of sequences) {
    const s = obj(sv, 'sequence', [
      'id',
      'name',
      'width',
      'height',
      'fps',
      'background',
      'color',
      'sampleRate',
      'channels',
      'trackOrder',
      'tracks',
      'clips',
      'captionStyles',
      'transitions',
    ]);
    id(s.id, 'sequence.id');
    str(s.name, 'sequence.name');
    num(s.width, 'width', 1, 8192, true);
    num(s.height, 'height', 1, 8192, true);
    rat(s.fps, 'fps', true);
    if (
      compare(s.fps as Rational, rational(1)) < 0 ||
      compare(s.fps as Rational, rational(240)) > 0
    )
      fail('fps', 'supported range 1–240');
    if (typeof s.background !== 'string' || !/^#[a-fA-F0-9]{6}$/.test(s.background))
      fail('background', 'hex color required');
    choice(s.color, 'color', ['sdr-srgb-rec709']);
    choice(s.sampleRate, 'sampleRate', [48000]);
    choice(s.channels, 'channels', [2]);
    strings(s.trackOrder, 'trackOrder', 256);
    const tracks = list(s.tracks, 'tracks', 256);
    unique(tracks, 'tracks');
    for (const tv of tracks) {
      const t = obj(tv, 'track', ['id', 'name', 'kind', 'visible', 'muted', 'locked', 'clipIds']);
      id(t.id, 'track.id');
      str(t.name, 'track.name');
      choice(t.kind, 'track.kind', ['visual', 'audio']);
      for (const k of ['visible', 'muted', 'locked']) bool(t[k], `track.${k}`);
      strings(t.clipIds, 'clipIds', 10000);
      if (t.kind === 'visual' && t.muted !== false) fail('track', 'visual track cannot mute');
      if (t.kind === 'audio' && t.visible !== true) fail('track', 'audio track cannot hide');
    }
    const styles = list(s.captionStyles, 'captionStyles', 16);
    unique(styles, 'captionStyles');
    for (const value of styles) {
      const entry = obj(value, 'captionStyle', ['id', 'style']);
      id(entry.id, 'captionStyle.id');
      validateTextStyle(entry.style);
    }
    const clips = list(s.clips, 'clips', 10000);
    unique(clips, 'clips');
    for (const cv of clips) {
      const kind = cv && typeof cv === 'object' && 'kind' in cv ? cv.kind : undefined;
      const textKind = kind === 'text' || kind === 'caption';
      const c = obj(cv, 'clip', [
        'id',
        'assetId',
        'streamId',
        'trackId',
        'kind',
        'startFrame',
        'durationFrames',
        'sourceIn',
        'sourceOut',
        'rate',
        'transform',
        'audio',
        'visualEffects',
        'enabled',
        'linkGroupId',
        ...(textKind ? ['text', kind === 'text' ? 'style' : 'captionGroupId'] : []),
      ]);
      for (const k of ['id', 'trackId', ...(textKind ? [] : ['assetId'])]) id(c[k], `clip.${k}`);
      for (const k of ['streamId', 'linkGroupId']) if (c[k] !== null) id(c[k], k);
      choice(c.kind, 'clip.kind', ['video', 'audio', 'image', 'text', 'caption']);
      num(c.startFrame, 'startFrame', 0, Number.MAX_SAFE_INTEGER, true);
      num(c.durationFrames, 'durationFrames', 1, Number.MAX_SAFE_INTEGER, true);
      if (textKind) {
        for (const key of ['assetId', 'streamId', 'sourceIn', 'sourceOut', 'rate', 'linkGroupId'])
          if (c[key] !== null) fail(key, 'static text has no media reference or source time');
        validateText(c.text);
        if (kind === 'text') validateTextStyle(c.style);
        else id(c.captionGroupId, 'captionGroupId');
      } else {
        rat(c.sourceIn, 'sourceIn');
        rat(c.sourceOut, 'sourceOut');
        rat(c.rate, 'rate', true);
        if (compare(c.rate as Rational, ONE) !== 0) fail('rate', 'normal rate only');
      }
      if (c.kind === 'audio') {
        if (c.visualEffects !== null) fail('visualEffects', 'Audio cannot have visual effects');
      } else {
        try {
          validateVisualEffects(c.visualEffects);
        } catch (error) {
          fail('visualEffects', error instanceof Error ? error.message : 'Invalid effect');
        }
      }
      bool(c.enabled, 'enabled');
      const t = obj(c.transform, 'transform', [
        'x',
        'y',
        'scaleX',
        'scaleY',
        'rotation',
        'opacity',
        'crop',
        'fit',
      ]);
      for (const k of ['x', 'y', 'rotation']) num(t[k], k, -100000, 100000);
      for (const k of ['scaleX', 'scaleY']) num(t[k], k, 0.001, 1000);
      num(t.opacity, 'opacity', 0, 1);
      choice(t.fit, 'fit', ['contain', 'cover']);
      const crop = obj(t.crop, 'crop', ['left', 'right', 'top', 'bottom']);
      for (const k of Object.keys(crop)) num(crop[k], k, 0, 1);
      if (
        Number(crop.left) + Number(crop.right) >= 1 ||
        Number(crop.top) + Number(crop.bottom) >= 1
      )
        fail('crop', 'empty crop');
      const a = obj(c.audio, 'audio', ['gainDb', 'fadeInFrames', 'fadeOutFrames']);
      num(a.gainDb, 'gainDb', -96, 12);
      for (const k of ['fadeInFrames', 'fadeOutFrames'])
        num(a[k], k, 0, Number(c.durationFrames), true);
      if (Number(a.fadeInFrames) + Number(a.fadeOutFrames) > Number(c.durationFrames))
        fail('audio', 'fades exceed duration');
    }
  }
  const project = value as Project;
  const s = sequenceOf(project);
  if (
    new Set(s.trackOrder).size !== s.tracks.length ||
    s.trackOrder.some((id) => !s.tracks.some((t) => t.id === id))
  )
    fail('trackOrder', 'must contain every track exactly once');
  for (const c of s.clips) {
    const t = s.tracks.find((t) => t.id === c.trackId);
    if (!t || !t.clipIds.includes(c.id)) fail(c.id, 'track reference missing');
    if ((c.kind === 'audio') !== (t.kind === 'audio')) fail(c.id, 'incompatible track');
    if (!isMediaClip(c)) {
      if (c.kind === 'caption' && !s.captionStyles.some((style) => style.id === c.captionGroupId))
        fail(c.id, 'caption style missing');
      if (
        !Number.isSafeInteger(c.startFrame + c.durationFrames) ||
        compare(frameTime(c.startFrame + c.durationFrames, s.fps), rational(86400)) > 0
      )
        fail(c.id, 'sequence exceeds 24 hours');
      continue;
    }
    const a = project.assets.find((a) => a.id === c.assetId);
    if (!a) fail(c.id, 'asset reference missing');
    const end = c.startFrame + c.durationFrames;
    if (!Number.isSafeInteger(end) || compare(frameTime(end, s.fps), rational(86400)) > 0)
      fail(c.id, 'sequence exceeds 24 hours');
    if (
      compare(c.sourceOut, add(c.sourceIn, mul(frameTime(c.durationFrames, s.fps), c.rate))) !== 0
    )
      fail(c.id, 'sourceOut mismatch');
    if (c.kind === 'image') {
      if (a.kind !== 'image' || c.streamId !== null || compare(c.sourceIn, ZERO) !== 0)
        fail(c.id, 'invalid image source');
    } else {
      const stream = a.streams.find((st) => st.id === c.streamId && st.kind === c.kind);
      if (!stream) fail(c.id, 'stream reference missing');
      if (c.kind === 'audio' && c.linkGroupId !== null) {
        const pair = s.clips.find((x) => x.linkGroupId === c.linkGroupId && x.kind === 'video');
        if (!pair) fail(c.id, 'linked audio needs video');
      } else if (
        compare(c.sourceIn, stream.start) < 0 ||
        compare(c.sourceOut, add(stream.start, stream.duration)) > 0
      )
        fail(c.id, 'source bounds exceeded');
    }
  }
  for (const t of s.tracks) {
    if (
      t.clipIds.length !== s.clips.filter((c) => c.trackId === t.id).length ||
      t.clipIds.some((id) => !s.clips.some((c) => c.id === id && c.trackId === t.id))
    )
      fail(t.id, 'clip references mismatch');
    const ordered = s.clips
      .filter((c) => c.trackId === t.id)
      .sort((a, b) => a.startFrame - b.startFrame || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
    for (let i = 1; i < ordered.length; i++) {
      const prev = ordered[i - 1]!,
        next = ordered[i]!;
      if (prev.startFrame + prev.durationFrames > next.startFrame)
        fail(next.id, 'within-track overlap');
    }
  }
  const groups = new Map<string, Clip[]>();
  for (const c of s.clips)
    if (c.linkGroupId) groups.set(c.linkGroupId, [...(groups.get(c.linkGroupId) ?? []), c]);
  for (const [id, cs] of groups) {
    if (
      cs.length !== 2 ||
      !cs.some((c) => c.kind === 'video') ||
      !cs.some((c) => c.kind === 'audio')
    )
      fail(id, 'link must contain video/audio pair');
    const [a, b] = cs as [Clip, Clip];
    if (!isMediaClip(a) || !isMediaClip(b)) fail(id, 'static text cannot link');
    if (
      a.assetId !== b.assetId ||
      a.startFrame !== b.startFrame ||
      a.durationFrames !== b.durationFrames ||
      compare(a.sourceIn, b.sourceIn) !== 0 ||
      compare(a.sourceOut, b.sourceOut) !== 0
    )
      fail(id, 'link mapping differs');
  }
  try {
    validateTransitions(project, s);
  } catch (error) {
    fail('transitions', error instanceof Error ? error.message : 'Invalid transition');
  }
  return project;
}
export function parseProject(text: string): Project {
  if (new TextEncoder().encode(text).length > 10 * 1024 * 1024)
    fail('$', 'manifest exceeds 10 MiB');
  let depth = 0,
    inString = false,
    escape = false;
  for (const ch of text) {
    if (inString) {
      if (escape) escape = false;
      else if (ch === '\\') escape = true;
      else if (ch === '"') inString = false;
    } else if (ch === '"') inString = true;
    else if (ch === '{' || ch === '[') {
      if (++depth > 32) fail('$', 'nesting exceeds 32');
    } else if (ch === '}' || ch === ']') depth--;
  }
  let v: unknown;
  try {
    v = JSON.parse(text);
  } catch {
    fail('$', 'invalid JSON');
  }
  return validateProject(v);
}
export function serializeProject(project: Project): string {
  validateProject(project);
  return JSON.stringify(project, null, 2);
}
