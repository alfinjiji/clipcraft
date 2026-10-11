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
export interface Clip {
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
  enabled: boolean;
  linkGroupId: string | null;
}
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
}
export interface Project {
  format: 'clipcraft';
  schemaVersion: 1;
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
    schemaVersion: 1,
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
export const sourceAt = (c: Clip, frame: number, fps: Rational) =>
  add(c.sourceIn, mul(frameTime(frame - c.startFrame, fps), c.rate));
export function makeClip(
  id: string,
  asset: Asset,
  stream: Stream | null,
  trackId: string,
  startFrame: number,
  durationFrames: number,
  fps: Rational,
): Clip {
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
    enabled: true,
    linkGroupId: null,
  };
}
export const sameTime = (a: Rational, b: Rational) => compare(a, b) === 0;
