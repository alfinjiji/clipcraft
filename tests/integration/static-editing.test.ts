import { it, expect } from 'vitest';
import {
  createProject,
  sequenceOf,
  makeTextClip,
  defaultTextStyle,
  serializeProject,
  parseProject,
  defaultTransform,
} from '@clipcraft/project-schema';
import { EditorSession } from '@clipcraft/editor-core';
import { visualPlan } from '@clipcraft/rendering';
const date = '2026-10-11T00:00:00.000Z';
it('title/caption commands preserve static timing through trim/split/history and manifests', () => {
  const session = new EditorSession(createProject('p', 's', date)),
    style = defaultTextStyle();
  const r = session.execute(
    [
      {
        type: 'addTrack',
        track: {
          id: 't',
          name: 'Caption',
          kind: 'visual',
          visible: true,
          muted: false,
          locked: false,
          clipIds: [],
        },
      },
      { type: 'captionStyle', style: { id: 'g', style } },
      { type: 'insert', clips: [makeTextClip('c', 't', 0, 90, 'Hello', style, 'g')] },
    ],
    date,
  );
  expect(r.ok).toBe(true);
  expect(session.execute({ type: 'trimStart', clipId: 'c', frame: 10 }, date).ok).toBe(true);
  expect(
    session.execute(
      { type: 'split', clipId: 'c', frame: 40, newIds: ['right'], groupIds: [] },
      date,
    ).ok,
  ).toBe(true);
  const s = sequenceOf(session.project);
  expect(s.clips.map((c) => [c.startFrame, c.durationFrames, c.sourceIn])).toEqual([
    [10, 30, null],
    [40, 50, null],
  ]);
  expect(visualPlan(session.project, 39)[0]!.clip.id).toBe('c');
  expect(visualPlan(session.project, 40)[0]!.clip.id).toBe('right');
  const saved = serializeProject(session.project);
  session.undo(date);
  session.redo(date);
  expect(sequenceOf(parseProject(saved))).toEqual(sequenceOf(session.project));
  expect(
    session.execute(
      { type: 'captionStyle', style: { id: 'g', style: { ...style, fill: '#ff0000' } } },
      date,
    ).ok,
  ).toBe(true);
  expect(sequenceOf(session.project).captionStyles[0]!.style.fill).toBe('#ff0000');
  session.undo(date);
  expect(sequenceOf(session.project).captionStyles[0]!.style.fill).toBe('#ffffff');
  const before = session.project;
  expect(session.execute({ type: 'setText', clipId: 'right', text: '' }, date).ok).toBe(false);
  expect(session.project).toBe(before);
  expect(defaultTransform().opacity).toBe(1);
});
it('static overlay limit is independent of the unchanged video limit and respects visibility', () => {
  const p = createProject('p', 's', date),
    s = sequenceOf(p);
  for (let i = 0; i < 5; i++) {
    const id = `t${i}`;
    s.tracks.push({
      id,
      name: id,
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: [id],
    });
    s.trackOrder.push(id);
    s.clips.push(makeTextClip(id, id, 0, 30, 'Hi', defaultTextStyle()));
  }
  expect(() => visualPlan(p, 0)).toThrow('four simultaneous static');
  s.tracks[0]!.visible = false;
  expect(visualPlan(p, 0)).toHaveLength(4);
  expect(visualPlan(p, 30)).toHaveLength(0);
});
it('seeded static edits remain reversible and atomic across title/caption history and locked tracks', () => {
  const session = new EditorSession(createProject('p', 's', date));
  const style = defaultTextStyle();
  expect(
    session.execute(
      [
        {
          type: 'addTrack',
          track: {
            id: 'titles',
            name: 'Titles',
            kind: 'visual',
            visible: true,
            muted: false,
            locked: false,
            clipIds: [],
          },
        },
        {
          type: 'addTrack',
          track: {
            id: 'captions',
            name: 'Captions',
            kind: 'visual',
            visible: true,
            muted: false,
            locked: false,
            clipIds: [],
          },
        },
        { type: 'captionStyle', style: { id: 'g', style } },
        {
          type: 'insert',
          clips: [
            makeTextClip('title', 'titles', 0, 90, 'Owned title', style),
            makeTextClip('cue', 'captions', 0, 90, 'Owned cue', style, 'g'),
          ],
        },
      ],
      date,
    ).ok,
  ).toBe(true);
  let seed = 421;
  for (let i = 0; i < 40; i++) {
    seed = (seed * 1664525 + 1013904223) >>> 0;
    const id = i % 2 ? 'cue' : 'title';
    const before = sequenceOf(session.project);
    const result = session.execute({ type: 'setText', clipId: id, text: `Owned ${seed}` }, date);
    expect(result.ok).toBe(true);
    const after = sequenceOf(session.project);
    session.undo(date);
    expect(sequenceOf(session.project)).toEqual(before);
    session.redo(date);
    expect(sequenceOf(session.project)).toEqual(after);
    expect(sequenceOf(parseProject(serializeProject(session.project)))).toEqual(after);
  }
  const before = session.project;
  expect(
    session.execute(
      [
        { type: 'setText', clipId: 'title', text: 'Must roll back' },
        {
          type: 'insert',
          clips: [makeTextClip('overlap', 'captions', 30, 90, 'Collision', style, 'g')],
        },
      ],
      date,
    ).ok,
  ).toBe(false);
  expect(session.project).toBe(before);
  expect(
    session.execute({ type: 'trackFlag', trackId: 'captions', flag: 'locked', value: true }, date)
      .ok,
  ).toBe(true);
  const locked = session.project;
  expect(
    session.execute(
      { type: 'captionStyle', style: { id: 'g', style: { ...style, fill: '#ff0000' } } },
      date,
    ).ok,
  ).toBe(false);
  expect(session.execute({ type: 'setText', clipId: 'cue', text: 'Blocked' }, date).ok).toBe(false);
  expect(session.project).toBe(locked);
  session.undo(date);
  expect(sequenceOf(session.project)).toEqual(sequenceOf(before));
  expect(session.execute({ type: 'delete', clipId: 'cue' }, date).ok).toBe(true);
  expect(sequenceOf(session.project).captionStyles).toEqual([]);
  session.undo(date);
  expect(sequenceOf(session.project)).toEqual(sequenceOf(before));
});
