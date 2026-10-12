import { describe, it, expect, vi } from 'vitest';
import type { PreviewMedia, DecodedImage } from '@clipcraft/media-engine';
import {
  createProject,
  makeClip,
  rational,
  defaultTransform,
  sequenceOf,
  makeTextClip,
  defaultTextStyle,
} from '@clipcraft/project-schema';
import type { Asset, Stream, Clip, Track } from '@clipcraft/project-schema';
import {
  visualPlan,
  sourceMicroseconds,
  geometry,
  audioPlan,
  mixPcm,
  envelope,
  renderFrame,
  ceilSamples,
} from './evaluator';
import type { AudioSpan } from './evaluator';
import { clockFrame, timecode } from './playback';
const video: Stream = {
  id: 'v',
  kind: 'video',
  codec: 'vp8',
  start: rational(2),
  duration: rational(20),
  width: 160,
  height: 90,
  sampleRate: 0,
  channels: 0,
  rotation: 0,
  pixelAspect: rational(1),
  color: 'sdr',
  timing: 'presentation',
  sourceFps: null,
};
const audio: Stream = {
  ...video,
  id: 'a',
  kind: 'audio',
  codec: 'pcm-s16',
  start: rational(3),
  duration: rational(19),
  width: 0,
  height: 0,
  sampleRate: 44100,
  channels: 1,
};
const asset: Asset = {
  id: 'asset',
  name: 'Unit fixture',
  kind: 'video',
  byteLength: 1,
  hash: 'a'.repeat(64),
  width: 160,
  height: 90,
  streams: [video, audio],
};
const track = (id: string, kind: Track['kind']): Track => ({
  id,
  name: id,
  kind,
  visible: true,
  muted: false,
  locked: false,
  clipIds: [],
});
function project() {
  const p = createProject('p', 's', '2026-10-10T00:00:00.000Z');
  p.assets = [asset];
  const seq = sequenceOf(p);
  seq.tracks = [track('bottom', 'visual'), track('top', 'visual'), track('sound', 'audio')];
  seq.trackOrder = seq.tracks.map((t) => t.id);
  const clips = [
    makeClip('bottom', asset, video, 'bottom', 30, 120, seq.fps),
    makeClip('top', asset, video, 'top', 60, 60, seq.fps),
  ];
  seq.clips = clips;
  for (const t of seq.tracks) t.clipIds = clips.filter((c) => c.trackId === t.id).map((c) => c.id);
  return p;
}
describe('shared render evaluation', () => {
  it('releases owned decoded images when a seek is superseded or a later layer fails', async () => {
    const p = project(),
      close = vi.fn();
    const image = {
      bitmap: { close } as unknown as ImageBitmap,
      timestamp: 2,
      duration: 0.1,
      width: 160,
      height: 90,
    };
    let finish: ((image: DecodedImage) => void) | undefined;
    const video = vi
      .fn()
      .mockImplementationOnce(() => Promise.resolve(image))
      .mockImplementationOnce(
        () =>
          new Promise<DecodedImage>((resolve) => {
            finish = resolve;
          }),
      );
    const media = { video } as unknown as PreviewMedia;
    let current = true;
    const result = renderFrame(
      p,
      60,
      media,
      {} as CanvasRenderingContext2D,
      640,
      360,
      () => current,
    );
    await vi.waitFor(() => expect(finish).toBeDefined());
    current = false;
    finish!(image);
    expect(await result).toBe(false);
    expect(close).toHaveBeenCalledTimes(2);
    const failure = {
      video: vi
        .fn()
        .mockResolvedValueOnce(image)
        .mockRejectedValueOnce(new Error('Decoder failed')),
    } as unknown as PreviewMedia;
    await expect(
      renderFrame(p, 60, failure, {} as CanvasRenderingContext2D, 640, 360, () => true),
    ).rejects.toThrow('Decoder failed');
    expect(close).toHaveBeenCalledTimes(3);
    const seq = sequenceOf(p);
    seq.trackOrder.push('titles');
    seq.tracks.push({
      id: 'titles',
      name: 'Titles',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['title'],
    });
    seq.clips.push(makeTextClip('title', 'titles', 90, 30, 'Future title', defaultTextStyle()));
    const unavailable = {
      ...media,
      video: vi.fn().mockResolvedValue(image),
      prepareStatic: async () => {
        throw new Error('Font unavailable');
      },
    };
    await expect(
      renderFrame(p, 60, unavailable, {} as CanvasRenderingContext2D, 640, 360, () => true),
    ).rejects.toThrow('Font unavailable');
    // Future static content must preflight; both already retrieved video frames
    // remain caller-owned and are released when that preparation fails.
    expect(close).toHaveBeenCalledTimes(5);
  });
  it('maps rational frames once and respects half-open layers, gaps, visibility and disabled clips', () => {
    const p = project(),
      seq = sequenceOf(p);
    expect(visualPlan(p, 29)).toEqual([]);
    expect(visualPlan(p, 60).map((l) => l.clip.id)).toEqual(['bottom', 'top']);
    expect(visualPlan(p, 120).map((l) => l.clip.id)).toEqual(['bottom']);
    expect(visualPlan(p, 150)).toEqual([]);
    seq.fps = rational(30000, 1001);
    expect(sourceMicroseconds(seq.clips[0]!, 90, seq)).toBe(4_002_000);
    seq.tracks[1]!.visible = false;
    expect(visualPlan(p, 60)).toHaveLength(1);
    seq.clips[0]!.enabled = false;
    expect(visualPlan(p, 60)).toHaveLength(0);
  });
  it('applies oriented crop before fit, independent scale, rotation, position and opacity', () => {
    const seq = sequenceOf(project());
    const transform = {
      ...defaultTransform(),
      crop: { left: 0.25, right: 0.25, top: 0, bottom: 0 },
      scaleX: 0.5,
      scaleY: 2,
      x: 20,
      y: -30,
      rotation: 0.3,
      opacity: 0.4,
    };
    expect(geometry(160, 90, seq, transform)).toEqual({
      sx: 40,
      sy: 0,
      sw: 80,
      sh: 90,
      dw: 480,
      dh: 2160,
      x: 980,
      y: 510,
      rotation: 0.3,
      opacity: 0.4,
    });
    expect(geometry(160, 90, seq, { ...transform, fit: 'cover' }).dw).toBe(960);
  });
  it('keeps the absolute clock stable at rational FPS and displays elapsed time rather than drop-frame notation', () => {
    const fps = rational(30000, 1001);
    expect(clockFrame(rational(1001, 500), 10.01, fps)).toBe(360);
    expect(clockFrame(rational(1001, 500), -1, fps)).toBe(60);
    expect(clockFrame(rational(0), 3600, fps)).toBe(107892);
    expect(timecode(60, fps)).toBe('00:00:02.002');
    expect(ceilSamples(rational(1001, 30000))).toBe(1602);
  });
  it('excludes muted/disabled audio and video audio is not duplicated', () => {
    const p = project(),
      seq = sequenceOf(p);
    const clip = makeClip('sound', asset, audio, 'sound', 0, 90, seq.fps);
    seq.clips.push(clip);
    expect(audioPlan(p, 0, 24000)).toHaveLength(1);
    seq.tracks[2]!.muted = true;
    expect(audioPlan(p, 0, 24000)).toEqual([]);
    seq.tracks[2]!.muted = false;
    clip.enabled = false;
    expect(audioPlan(p, 0, 24000)).toEqual([]);
  });
  it('duplicates mono, interpolates at absolute times, sums/clips, applies gain/fades and pads only known coverage', () => {
    const seq = sequenceOf(project());
    const clip: Clip = {
      ...makeClip('a', asset, audio, 'sound', 0, 90, seq.fps),
      sourceIn: rational(2),
      sourceOut: rational(5),
    };
    const span: AudioSpan = {
      asset,
      stream: audio,
      clip,
      start: rational(3),
      end: rational(5),
      blocks: [
        {
          timestamp: 3,
          sampleRate: 4,
          planes: [new Float32Array([0.25, 0.5, 0.75, 1, 1, 1, 1, 1])],
        },
      ],
    };
    const padded = mixPcm(seq, 0, 48001, [span]);
    expect(padded.left[0]).toBe(0);
    expect(padded.left[47999]).toBe(0);
    expect(padded.left[48000]).toBe(0.25);
    expect(padded.right).toEqual(padded.left);
    const result = mixPcm(seq, 60000, 12000, [span, span, span]);
    expect(result.left[0]).toBe(1);
    expect(result.clippedSamples).toBe(24000);
    clip.audio = { gainDb: -6, fadeInFrames: 30, fadeOutFrames: 30 };
    expect(envelope(clip, 0.5, seq)).toBeCloseTo(10 ** (-6 / 20) * 0.5);
    expect(envelope(clip, 2.5, seq)).toBeCloseTo(10 ** (-6 / 20) * 0.5);
    const full = mixPcm(seq, 48000, 24000, [span]);
    const a = mixPcm(seq, 48000, 12000, [span]),
      b = mixPcm(seq, 60000, 12000, [span]);
    expect([...a.left, ...b.left]).toEqual([...full.left]);
  });
  it('fails on absent PCM inside coverage and unsupported concurrency rather than silently muting', () => {
    const p = project(),
      seq = sequenceOf(p),
      clip = makeClip('sound', asset, audio, 'sound', 0, 90, seq.fps);
    expect(() =>
      mixPcm(seq, 0, 10, [
        { asset, stream: audio, clip, start: rational(3), end: rational(4), blocks: [] },
      ]),
    ).toThrow('Missing decoded audio');
    seq.clips.push(...Array.from({ length: 5 }, (_, i) => ({ ...clip, id: `a${i}` })));
    expect(() => audioPlan(p, 0, 24000)).toThrow('four simultaneous');
  });
});
