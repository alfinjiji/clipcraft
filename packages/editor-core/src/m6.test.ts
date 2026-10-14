import { describe, expect, it } from 'vitest';
import {
  createProject,
  sequenceOf,
  makeClip,
  frameTime,
  clipFadeGain,
  neutralVisualEffects,
  serializeProject,
  parseProject,
} from '@clipcraft/project-schema';
import type { Asset, Transition } from '@clipcraft/project-schema';
import { EditorSession } from './history';
const date = '2026-10-13T00:00:00.000Z';
function editor() {
  const p = createProject('m6', 's', date),
    s = sequenceOf(p);
  const asset: Asset = {
    id: 'image',
    name: 'Owned image',
    kind: 'image',
    byteLength: 50,
    hash: 'f'.repeat(64),
    streams: [],
    width: 1280,
    height: 720,
  };
  p.assets = [asset];
  s.tracks = [
    {
      id: 't',
      name: 'Visual',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['A', 'B'],
    },
  ];
  s.trackOrder = ['t'];
  s.clips = [
    makeClip('A', asset, null, 't', 0, 90, s.fps),
    makeClip('B', asset, null, 't', 90, 90, s.fps),
  ];
  return new EditorSession(p);
}
const edge: Transition = {
  id: 'cut',
  version: 1,
  enabled: true,
  trackId: 't',
  fromClipId: 'A',
  toClipId: 'B',
  kind: 'crossfade',
  durationFrames: 15,
};
describe('M6 reversible edits', () => {
  it('stores settings/toggles/resets through existing history and portable serialization', () => {
    const e = editor(),
      original = serializeProject(e.project);
    expect(
      e.execute(
        {
          type: 'setVisualEffect',
          clipId: 'A',
          slot: 'brightness',
          effect: { version: 1, enabled: true, amount: 35 },
        },
        date,
      ).ok,
    ).toBe(true);
    expect(
      e.execute(
        { type: 'toggleVisualEffect', clipId: 'A', slot: 'brightness', enabled: false },
        date,
      ).ok,
    ).toBe(true);
    expect(
      sequenceOf(e.project).clips.find((c) => c.id === 'A')!.visualEffects!.brightness,
    ).toEqual({
      version: 1,
      enabled: false,
      amount: 35,
    });
    expect(e.undo(date).ok).toBe(true);
    expect(
      sequenceOf(e.project).clips.find((c) => c.id === 'A')!.visualEffects!.brightness!.enabled,
    ).toBe(true);
    expect(e.redo(date).ok).toBe(true);
    expect(parseProject(serializeProject(e.project))).toEqual(e.project);
    expect(
      e.execute({ type: 'resetVisualEffects', clipId: 'A', slot: 'brightness' }, date).ok,
    ).toBe(true);
    expect(sequenceOf(e.project).clips.find((c) => c.id === 'A')!.visualEffects).toEqual(
      neutralVisualEffects(),
    );
    expect(parseProject(original).assets).toEqual(e.project.assets);
  });
  it('rolls back invalid values, fade conflicts, gaps and locked edits without changing history', () => {
    const e = editor();
    expect(e.execute({ type: 'setTransition', transition: edge }, date).ok).toBe(true);
    const before = serializeProject(e.project),
      count = e.historyLength;
    for (const command of [
      { type: 'move' as const, clipId: 'B', trackId: 't', startFrame: 91 },
      { type: 'setClipFade' as const, clipId: 'A', slot: 'fadeOut' as const, durationFrames: 10 },
      {
        type: 'setVisualEffect' as const,
        clipId: 'A',
        slot: 'blur' as const,
        effect: { version: 1 as const, enabled: false, amount: 25 },
      },
      { type: 'setTransition' as const, transition: { ...edge, durationFrames: 1 } },
    ]) {
      expect(e.execute(command, date).ok).toBe(false);
      expect(serializeProject(e.project)).toBe(before);
      expect(e.historyLength).toBe(count);
    }
    expect(
      e.execute({ type: 'trackFlag', trackId: 't', flag: 'locked', value: true }, date).ok,
    ).toBe(true);
    expect(e.execute({ type: 'removeTransition', transitionId: 'cut' }, date).ok).toBe(false);
    expect(e.execute({ type: 'resetVisualEffects', clipId: 'A' }, date).ok).toBe(false);
  });
  it('keeps transition edits independent of ordinary clip intervals and removes attached edges atomically', () => {
    const e = editor(),
      clips = structuredClone(sequenceOf(e.project).clips);
    expect(e.execute({ type: 'setTransition', transition: edge }, date).ok).toBe(true);
    expect(sequenceOf(e.project).clips).toEqual(clips);
    expect(
      e.execute(
        { type: 'setTransition', transition: { ...edge, durationFrames: 19, kind: 'dissolve' } },
        date,
      ).ok,
    ).toBe(true);
    expect(sequenceOf(e.project).clips).toEqual(clips);
    const removed = e.execute({ type: 'delete', clipId: 'A' }, date);
    expect(removed.ok).toBe(true);
    if (removed.ok) expect(removed.description).toContain('1 attached transition');
    expect(sequenceOf(e.project).transitions).toEqual([]);
    expect(e.undo(date).ok).toBe(true);
    expect(sequenceOf(e.project).transitions[0]).toMatchObject({
      durationFrames: 19,
      kind: 'dissolve',
    });
    expect(sequenceOf(e.project).clips).toEqual(clips);
  });
  it('remaps external split edges, creates no new cut edge and does not duplicate transitions', () => {
    const e = editor();
    expect(e.execute({ type: 'setTransition', transition: edge }, date).ok).toBe(true);
    expect(
      e.execute({ type: 'split', clipId: 'A', frame: 40, newIds: ['right'], groupIds: [] }, date)
        .ok,
    ).toBe(true);
    expect(sequenceOf(e.project).transitions).toEqual([{ ...edge, fromClipId: 'right' }]);
    expect(
      e.execute(
        { type: 'duplicate', clipId: 'right', startFrame: 180, newIds: ['copy'], groupId: null },
        date,
      ).ok,
    ).toBe(true);
    expect(sequenceOf(e.project).transitions).toHaveLength(1);
    const before = serializeProject(e.project);
    expect(
      e.execute({ type: 'split', clipId: 'right', frame: 88, newIds: ['tiny'], groupIds: [] }, date)
        .ok,
    ).toBe(false);
    expect(serializeProject(e.project)).toBe(before);
  });
  it('preserves fade phase at every surviving frame through splits and both trims', () => {
    const e = editor();
    expect(
      e.execute(
        [
          { type: 'setClipFade', clipId: 'A', slot: 'fadeIn', durationFrames: 20 },
          { type: 'setClipFade', clipId: 'A', slot: 'fadeOut', durationFrames: 20 },
        ],
        date,
      ).ok,
    ).toBe(true);
    const original = structuredClone(sequenceOf(e.project)),
      clip = original.clips.find((c) => c.id === 'A')!;
    expect(
      e.execute({ type: 'split', clipId: 'A', frame: 25, newIds: ['right'], groupIds: [] }, date)
        .ok,
    ).toBe(true);
    const seq = sequenceOf(e.project);
    for (let f = 0; f < 90; f++) {
      const fragment = seq.clips.find(
        (c) => c.startFrame <= f && c.startFrame + c.durationFrames > f,
      )!;
      expect(clipFadeGain(fragment, frameTime(f, seq.fps), seq)).toBe(
        clipFadeGain(clip, frameTime(f, seq.fps), original),
      );
    }
    expect(e.undo(date).ok).toBe(true);
    expect(
      e.execute(
        [
          { type: 'trimStart', clipId: 'A', frame: 10 },
          { type: 'trimEnd', clipId: 'A', frame: 80 },
        ],
        date,
      ).ok,
    ).toBe(true);
    const trimmed = sequenceOf(e.project).clips.find((c) => c.id === 'A')!;
    for (let f = 10; f < 80; f++)
      expect(clipFadeGain(trimmed, frameTime(f, original.fps), original)).toBe(
        clipFadeGain(clip, frameTime(f, original.fps), original),
      );
    expect(trimmed.visualEffects!.fadeIn!.startFrame).toBe(-10);
    expect(trimmed.visualEffects!.fadeOut!.startFrame).toBe(60);
  });
  it('resets processing without erasing trims/transforms or an independently retained edge', () => {
    const e = editor();
    expect(
      e.execute(
        [
          {
            type: 'setVisualEffect',
            clipId: 'A',
            slot: 'preset',
            effect: { version: 1, enabled: true, preset: 'warm', intensity: 70 },
          },
          { type: 'setTransition', transition: edge },
        ],
        date,
      ).ok,
    ).toBe(true);
    const c = sequenceOf(e.project).clips.find((c) => c.id === 'A')!,
      before = { ...c, visualEffects: neutralVisualEffects() };
    expect(e.execute({ type: 'resetVisualEffects', clipId: 'A' }, date).ok).toBe(true);
    expect(sequenceOf(e.project).clips.find((c) => c.id === 'A')).toEqual(before);
    expect(sequenceOf(e.project).transitions).toEqual([edge]);
  });
});
