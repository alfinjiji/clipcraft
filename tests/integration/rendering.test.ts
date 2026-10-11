import { it, expect } from 'vitest';
import {
  createProject,
  makeClip,
  rational,
  sequenceOf,
  serializeProject,
  parseProject,
} from '@clipcraft/project-schema';
import type { Asset, Track } from '@clipcraft/project-schema';
import { EditorSession } from '@clipcraft/editor-core';
import { visualPlan, audioPlan, sourceMicroseconds } from '@clipcraft/rendering';
it('edits/history/serialization feed the same exact visual/audio plans without native document state', () => {
  const date = '2026-10-10T00:00:00.000Z',
    p = createProject('p', 's', date);
  const asset: Asset = {
    id: 'a',
    name: 'Integration fixture metadata',
    kind: 'video',
    byteLength: 1,
    hash: 'a'.repeat(64),
    width: 160,
    height: 90,
    streams: [
      {
        id: 'v',
        kind: 'video',
        codec: 'vp8',
        start: rational(0),
        duration: rational(3),
        width: 160,
        height: 90,
        sampleRate: 0,
        channels: 0,
        rotation: 0,
        pixelAspect: rational(1),
        color: 'sdr',
        timing: 'presentation',
        sourceFps: null,
      },
      {
        id: 'audio',
        kind: 'audio',
        codec: 'opus',
        start: rational(0),
        duration: rational(3),
        width: 0,
        height: 0,
        sampleRate: 48000,
        channels: 2,
        rotation: 0,
        pixelAspect: rational(1),
        color: 'sdr',
        timing: 'presentation',
        sourceFps: null,
      },
    ],
  };
  p.assets = [asset];
  const seq = sequenceOf(p);
  const tracks: Track[] = ['visual', 'audio'].map((kind, i) => ({
    id: `t${i}`,
    name: `t${i}`,
    kind: kind as Track['kind'],
    visible: true,
    muted: false,
    locked: false,
    clipIds: [`c${i}`],
  }));
  seq.tracks = tracks;
  seq.trackOrder = tracks.map((t) => t.id);
  seq.clips = asset.streams.map((stream, i) => ({
    ...makeClip(`c${i}`, asset, stream, `t${i}`, 0, 90, seq.fps),
    linkGroupId: 'link',
  }));
  const session = new EditorSession(p);
  expect(session.execute({ type: 'trimStart', clipId: 'c0', frame: 15 }, date).ok).toBe(true);
  const before = serializeProject(session.project);
  expect(
    session.execute(
      {
        type: 'setTransform',
        clipId: 'c0',
        transform: { ...seq.clips[0]!.transform, opacity: 0.5, x: 25 },
      },
      date,
    ).ok,
  ).toBe(true);
  expect(visualPlan(session.project, 15)[0]!.clip.transform.opacity).toBe(0.5);
  session.undo(date);
  expect({ ...parseProject(serializeProject(session.project)), revision: 0 }).toEqual({
    ...parseProject(before),
    revision: 0,
  });
  expect(
    sourceMicroseconds(visualPlan(session.project, 15)[0]!.clip, 15, sequenceOf(session.project)),
  ).toBe(500000);
  expect(session.execute({ type: 'setAudioEnabled', clipId: 'c1', enabled: false }, date).ok).toBe(
    true,
  );
  expect(audioPlan(session.project, 24000, 24000)).toEqual([]);
  expect(visualPlan(session.project, 15)).toHaveLength(1);
  session.undo(date);
  expect(audioPlan(session.project, 24000, 24000)).toHaveLength(1);
  const reference = session.project,
    revision = reference.revision;
  visualPlan(reference, 20);
  audioPlan(reference, 24000, 24000);
  expect(session.project).toBe(reference);
  expect(session.project.revision).toBe(revision);
  expect(session.execute({ type: 'sequenceSize', width: 0, height: 100 }, date).ok).toBe(false);
  expect(session.project).toBe(reference);
});
