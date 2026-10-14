import { neutralVisualEffects } from './effects';
import type { VisualEffects, Transition } from './effects';
import { ONE, ZERO, add, compare, frameTime, mul } from './time';
import type { Rational } from './time';
export interface Stream {
  id: string;
  kind: 'video' | 'audio';
  codec: string;
  start: Rational;
  duration: Rational;
  width: number;
  height: number;
  sampleRate: number;
  channels: number;
  rotation: number;
  pixelAspect: Rational;
  color: 'sdr';
  timing: 'presentation';
  sourceFps: Rational | null;
}
export interface Asset {
  id: string;
  name: string;
  kind: 'video' | 'audio' | 'image';
  byteLength: number;
  hash: string;
  streams: Stream[];
  width: number;
  height: number;
}
export interface Transform {
  x: number;
  y: number;
  scaleX: number;
  scaleY: number;
  rotation: number;
  opacity: number;
  crop: { left: number; right: number; top: number; bottom: number };
  fit: 'contain' | 'cover';
}
export interface AudioProperties {
  gainDb: number;
  fadeInFrames: number;
  fadeOutFrames: number;
}
export interface MediaClip {
  id: string;
  assetId: string;
  streamId: string | null;
  trackId: string;
  kind: 'video' | 'audio' | 'image';
  startFrame: number;
  durationFrames: number;
  sourceIn: Rational;
  sourceOut: Rational;
  rate: Rational;
  transform: Transform;
  audio: AudioProperties;
  visualEffects: VisualEffects | null;
  enabled: boolean;
  linkGroupId: string | null;
}
export const BUNDLED_FONTS = {
  'noto-sans-regular': 'b85c38ecea8a7cfb39c24e395a4007474fa5a4fc864f6ee33309eb4948d232d5',
  'noto-sans-bold': 'c976e4b1b99edc88775377fcc21692ca4bfa46b6d6ca6522bfda505b28ff9d6a',
} as const;
export type FontId = keyof typeof BUNDLED_FONTS;
export interface TextStyle {
  fontId: FontId;
  fontHash: string;
  fontSize: number;
  boxWidth: number;
  boxHeight: number;
  align: 'left' | 'center' | 'right';
  fill: string;
  outlineWidth: number;
  outlineColor: string;
  background: string | null;
}
export interface CaptionStyle {
  id: string;
  style: TextStyle;
}
interface StaticTextBase {
  id: string;
  assetId: null;
  streamId: null;
  trackId: string;
  startFrame: number;
  durationFrames: number;
  sourceIn: null;
  sourceOut: null;
  rate: null;
  transform: Transform;
  audio: AudioProperties;
  visualEffects: VisualEffects | null;
  enabled: boolean;
  linkGroupId: null;
  text: string;
}
export interface TextClip extends StaticTextBase {
  kind: 'text';
  style: TextStyle;
}
export interface CaptionClip extends StaticTextBase {
  kind: 'caption';
  captionGroupId: string;
}
export type Clip = MediaClip | TextClip | CaptionClip;
export function defaultTextStyle(width = 1920, height = 1080): TextStyle {
  return {
    fontId: 'noto-sans-regular',
    fontHash: BUNDLED_FONTS['noto-sans-regular'],
    fontSize: Math.max(8, Math.round(height / 16)),
    boxWidth: Math.max(32, Math.round(width * 0.8)),
    boxHeight: Math.max(32, Math.round(height * 0.3)),
    align: 'center',
    fill: '#ffffff',
    outlineWidth: 0,
    outlineColor: '#000000',
    background: null,
  };
}
export function makeTextClip(
  id: string,
  trackId: string,
  startFrame: number,
  durationFrames: number,
  text: string,
  style: TextStyle,
  captionGroupId?: string,
): TextClip | CaptionClip {
  const base = {
    id,
    trackId,
    startFrame,
    durationFrames,
    text,
    assetId: null,
    streamId: null,
    sourceIn: null,
    sourceOut: null,
    rate: null,
    linkGroupId: null,
    transform: defaultTransform(),
    audio: defaultAudio(),
    visualEffects: neutralVisualEffects(),
    enabled: true,
  };
  return captionGroupId
    ? { ...base, kind: 'caption', captionGroupId }
    : { ...base, kind: 'text', style };
}
export const isMediaClip = (clip: Clip): clip is MediaClip =>
  clip.kind !== 'text' && clip.kind !== 'caption';
export interface Track {
  id: string;
  name: string;
  kind: 'visual' | 'audio';
  visible: boolean;
  muted: boolean;
  locked: boolean;
  clipIds: string[];
}
export interface Sequence {
  id: string;
  name: string;
  width: number;
  height: number;
  fps: Rational;
  background: string;
  color: 'sdr-srgb-rec709';
  sampleRate: 48000;
  channels: 2;
  trackOrder: string[];
  tracks: Track[];
  clips: Clip[];
  captionStyles: CaptionStyle[];
  transitions: Transition[];
}
export interface Project {
  format: 'clipcraft';
  schemaVersion: 3;
  id: string;
  name: string;
  revision: number;
  createdAt: string;
  updatedAt: string;
  activeSequenceId: string;
  assets: Asset[];
  sequences: Sequence[];
  timelineSettings: { snapping: boolean; snapPixels: number };
}
export const defaultTransform = (): Transform => ({
  x: 0,
  y: 0,
  scaleX: 1,
  scaleY: 1,
  rotation: 0,
  opacity: 1,
  crop: { left: 0, right: 0, top: 0, bottom: 0 },
  fit: 'contain',
});
export const defaultAudio = (): AudioProperties => ({
  gainDb: 0,
  fadeInFrames: 0,
  fadeOutFrames: 0,
});
export function createProject(
  id: string,
  sequenceId: string,
  date: string,
  name = 'Untitled project',
  fps: Rational = { num: '30', den: '1' },
): Project {
  return {
    format: 'clipcraft',
    schemaVersion: 3,
    id,
    name,
    revision: 0,
    createdAt: date,
    updatedAt: date,
    activeSequenceId: sequenceId,
    assets: [],
    sequences: [
      {
        id: sequenceId,
        name: 'Sequence',
        width: 1920,
        height: 1080,
        fps,
        background: '#000000',
        color: 'sdr-srgb-rec709',
        sampleRate: 48000,
        channels: 2,
        trackOrder: [],
        tracks: [],
        clips: [],
        captionStyles: [],
        transitions: [],
      },
    ],
    timelineSettings: { snapping: true, snapPixels: 8 },
  };
}
export function sequenceOf(p: Project): Sequence {
  const s = p.sequences.find((s) => s.id === p.activeSequenceId);
  if (!s) throw new Error('Missing active sequence.');
  return s;
}
export const extent = (s: Sequence) =>
  s.clips.reduce((n, c) => Math.max(n, c.startFrame + c.durationFrames), 0);
export function sourceAt(c: Clip, frame: number, fps: Rational) {
  if (!isMediaClip(c)) throw new Error('Static text has no source timestamp.');
  return add(c.sourceIn, mul(frameTime(frame - c.startFrame, fps), c.rate));
}
export function makeClip(
  id: string,
  asset: Asset,
  stream: Stream | null,
  trackId: string,
  startFrame: number,
  durationFrames: number,
  fps: Rational,
): MediaClip {
  const sourceIn = stream?.start ?? ZERO;
  return {
    id,
    assetId: asset.id,
    streamId: stream?.id ?? null,
    trackId,
    kind: stream?.kind ?? 'image',
    startFrame,
    durationFrames,
    sourceIn,
    sourceOut: add(sourceIn, frameTime(durationFrames, fps)),
    rate: ONE,
    transform: defaultTransform(),
    audio: defaultAudio(),
    visualEffects: stream?.kind === 'audio' ? null : neutralVisualEffects(),
    enabled: true,
    linkGroupId: null,
  };
}
export const sameTime = (a: Rational, b: Rational) => compare(a, b) === 0;
