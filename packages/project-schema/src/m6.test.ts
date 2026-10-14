import { describe, expect, it } from 'vitest';
import {
  createProject,
  sequenceOf,
  makeClip,
  rational,
  frameTime,
  add,
  validateProject,
  parseProject,
  neutralVisualEffects,
  validateVisualEffects,
  transitionWindow,
  transitionWeights,
  clipFadeGain,
  shiftFadePhase,
} from './index';
import type { Asset, Transition } from './index';
import { createProject as createV2 } from './v2-model';
const date = '2026-10-13T00:00:00.000Z';
function pair() {
  const p = createProject('m6', 's', date),
    s = sequenceOf(p);
  const asset: Asset = {
    id: 'a',
    name: 'Owned source',
    kind: 'video',
    byteLength: 100,
    hash: 'a'.repeat(64),
    width: 0,
    height: 0,
    streams: [
      {
        id: 'v',
        kind: 'video',
        codec: 'avc1.42001f',
        start: rational(0),
        duration: rational(10),
        width: 1280,
        height: 720,
        channels: 0,
        sampleRate: 0,
        rotation: 0,
        pixelAspect: rational(1),
        color: 'sdr',
        timing: 'presentation',
        sourceFps: rational(30),
      },
    ],
  };
  p.assets = [asset];
  s.tracks = [
    {
      id: 't',
      name: 'Video',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['A', 'B'],
    },
  ];
  s.trackOrder = ['t'];
  s.clips = [
    makeClip('A', asset, asset.streams[0]!, 't', 0, 60, s.fps),
    makeClip('B', asset, asset.streams[0]!, 't', 60, 60, s.fps),
  ];
  for (const [i, c] of s.clips.entries()) {
    c.sourceIn = rational(2 + i * 2);
    c.sourceOut = add(c.sourceIn, frameTime(c.durationFrames, s.fps));
  }
  const edge: Transition = {
    id: 'edge',
    version: 1,
    enabled: true,
    trackId: 't',
    fromClipId: 'A',
    toClipId: 'B',
    kind: 'crossfade',
    durationFrames: 15,
  };
  s.transitions = [edge];
  return { p, s, edge };
}
describe('M6 strict schema and exact timing', () => {
  it('validates the complete v2 document before neutral, nonmutating v3 migration', () => {
    const old = createV2('old', 'seq', date);
    old.revision = 17;
    const bytes = JSON.stringify(old),
      migrated = parseProject(bytes);
    expect(migrated.schemaVersion).toBe(3);
    expect(migrated.revision).toBe(17);
    const { transitions, ...seq } = sequenceOf(migrated);
    expect(transitions).toEqual([]);
    expect(seq).toEqual(old.sequences[0]);
    expect(JSON.stringify(old)).toBe(bytes);
    expect(parseProject(JSON.stringify(migrated))).toEqual(migrated);
    expect(() =>
      validateProject({ ...old, sequences: [{ ...old.sequences[0], transitions: [] }] }),
    ).toThrow('unknown');
  });
  it('rejects unknown, malformed and disabled out-of-range effect descriptors', () => {
    for (const [slot, amount] of [
      ['brightness', 101],
      ['contrast', -101],
      ['saturation', 201],
      ['blur', 25],
      ['blur', 0.5],
    ] as const)
      expect(() =>
        validateVisualEffects({
          ...neutralVisualEffects(),
          [slot]: { version: 1, enabled: false, amount },
        }),
      ).toThrow();
    expect(() =>
      validateVisualEffects({
        ...neutralVisualEffects(),
        preset: { version: 1, enabled: true, preset: 'remote', intensity: 50 },
      }),
    ).toThrow();
    expect(() =>
      validateVisualEffects({
        ...neutralVisualEffects(),
        brightness: { version: 2, enabled: false, amount: 0 },
      }),
    ).toThrow();
    expect(() =>
      validateVisualEffects({
        ...neutralVisualEffects(),
        brightness: { version: 1, enabled: true, amount: 0, blob: new Blob() },
      }),
    ).toThrow();
    expect(() =>
      validateVisualEffects({
        ...neutralVisualEffects(),
        fadeIn: { version: 1, enabled: true, startFrame: 0, durationFrames: 20 },
        fadeOut: { version: 1, enabled: true, startFrame: 19, durationFrames: 20 },
      }),
    ).toThrow('overlap');
  });
  it('derives odd cut windows and samples rational progress without an invented half weight', () => {
    const { p, s, edge } = pair();
    expect(validateProject(p)).toBe(p);
    const w = transitionWindow(s, edge);
    expect([w.start, w.cut, w.end]).toEqual([53, 60, 68]);
    expect(transitionWeights(s, edge, frameTime(53, s.fps))).toMatchObject({ first: 1, second: 0 });
    expect(transitionWeights(s, edge, frameTime(60, s.fps)).second).toBeCloseTo(7 / 15, 15);
    expect(transitionWeights(s, edge, frameTime(68, s.fps))).toMatchObject({ first: 0, second: 1 });
    const smooth = transitionWeights(s, { ...edge, kind: 'dissolve' }, frameTime(60, s.fps));
    expect(smooth.second).toBeCloseTo((7 / 15) ** 2 * (3 - (2 * 7) / 15), 15);
    s.fps = rational(30000, 1001);
    expect(transitionWeights(s, edge, frameTime(60, s.fps)).second).toBeCloseTo(7 / 15, 15);
  });
  it('is exactly black at an odd cut and needs no extended handles for fade-to-black', () => {
    const { p, s, edge } = pair();
    edge.kind = 'fade-to-black';
    s.clips[0]!.sourceIn = rational(8);
    s.clips[0]!.sourceOut = rational(10);
    s.clips[1]!.sourceIn = rational(0);
    s.clips[1]!.sourceOut = rational(2);
    expect(validateProject(p)).toBe(p);
    expect(transitionWeights(s, edge, frameTime(60, s.fps))).toMatchObject({
      first: 0,
      second: 0,
      black: 1,
    });
    expect(transitionWeights(s, edge, frameTime(53, s.fps))).toMatchObject({ first: 1, black: 0 });
    expect(transitionWeights(s, edge, frameTime(68, s.fps))).toMatchObject({ second: 1, black: 0 });
    edge.kind = 'crossfade';
    expect(() => validateProject(p)).toThrow('handle');
  });
  it('rejects gaps, wrong tracks, missing handles, overlapping windows and intersecting fades', () => {
    const { p, s, edge } = pair();
    s.clips[1]!.startFrame++;
    expect(() => validateProject(p)).toThrow('adjacent');
    s.clips[1]!.startFrame--;
    edge.trackId = 'missing';
    expect(() => validateProject(p)).toThrow('adjacent');
    edge.trackId = 't';
    s.clips[1]!.sourceIn = rational(0);
    s.clips[1]!.sourceOut = rational(2);
    expect(() => validateProject(p)).toThrow('leading');
    s.clips[1]!.sourceIn = rational(4);
    s.clips[1]!.sourceOut = rational(6);
    s.clips[0]!.visualEffects!.fadeOut = {
      version: 1,
      enabled: true,
      startFrame: 50,
      durationFrames: 10,
    };
    expect(() => validateProject(p)).toThrow('intersects');
    s.clips[0]!.visualEffects!.fadeOut.enabled = false;
    expect(validateProject(p)).toBe(p);
    s.clips[1]!.durationFrames = 10;
    s.clips[1]!.sourceOut = add(s.clips[1]!.sourceIn, frameTime(10, s.fps));
    const c = makeClip('C', p.assets[0]!, p.assets[0]!.streams[0]!, 't', 70, 60, s.fps);
    c.sourceIn = rational(4);
    c.sourceOut = rational(6);
    s.clips.push(c);
    s.tracks[0]!.clipIds.push('C');
    s.transitions.push({ ...edge, id: 'second', fromClipId: 'B', toClipId: 'C' });
    expect(() => validateProject(p)).toThrow('overlap');
  });
  it('retains inactive edges but revalidates source handles when enabled again', () => {
    const { p, s } = pair();
    s.clips[1]!.sourceIn = rational(0);
    s.clips[1]!.sourceOut = rational(2);
    s.clips[1]!.enabled = false;
    expect(validateProject(p)).toBe(p);
    s.clips[1]!.enabled = true;
    expect(() => validateProject(p)).toThrow('handle');
  });
  it('rejects additional virtual video contributions while keeping ordinary old documents loadable', () => {
    const { p, s } = pair();
    s.tracks.push({
      id: 'upper',
      name: 'Upper',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['upper'],
    });
    s.trackOrder.push('upper');
    s.clips.push(makeClip('upper', p.assets[0]!, p.assets[0]!.streams[0]!, 'upper', 0, 120, s.fps));
    expect(() => validateProject(p)).toThrow('simultaneous');
    s.transitions[0]!.enabled = false;
    expect(validateProject(p)).toBe(p);
  });
  it('evaluates exact fade endpoints, fractional frames and phase shifts', () => {
    const { s } = pair(),
      c = s.clips[0]!;
    c.visualEffects!.fadeIn = { version: 1, enabled: true, startFrame: 0, durationFrames: 10 };
    c.visualEffects!.fadeOut = { version: 1, enabled: true, startFrame: 50, durationFrames: 10 };
    expect(clipFadeGain(c, frameTime(0, s.fps), s)).toBe(0);
    expect(clipFadeGain(c, frameTime(10, s.fps), s)).toBe(1);
    expect(clipFadeGain(c, rational(1, 60), s)).toBe(0.05);
    expect(clipFadeGain(c, frameTime(55, s.fps), s)).toBe(0.5);
    expect(clipFadeGain(c, frameTime(60, s.fps), s)).toBe(0);
    const right = { ...c, startFrame: 7, visualEffects: shiftFadePhase(c.visualEffects, 7) };
    for (let f = 7; f < 60; f++)
      expect(clipFadeGain(right, frameTime(f, s.fps), s)).toBe(
        clipFadeGain(c, frameTime(f, s.fps), s),
      );
  });
});
