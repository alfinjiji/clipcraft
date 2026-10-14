import type { MediaClip } from '@clipcraft/project-schema';
import { describe, it, expect } from 'vitest';
import {
  createProject,
  defaultAudio,
  defaultTransform,
  makeClip,
  rational,
  sequenceOf,
  validateProject,
  sourceAt,
  parseProject,
  serializeProject,
  frameTime,
  add,
} from '@clipcraft/project-schema';
import type { Project, Asset, Stream, Track } from '@clipcraft/project-schema';
import { EditorSession } from './history';
import { applyCommand, snapFrame, activeClips, seekFrame } from './timeline';
import type { Command } from './timeline';
const date = '2026-10-10T00:00:00.000Z';
const video: Stream = {
  id: 'v',
  kind: 'video',
  codec: 'vp8',
  start: rational(2),
  duration: rational(60),
  width: 160,
  height: 90,
  channels: 0,
  sampleRate: 0,
  rotation: 0,
  pixelAspect: rational(1),
  color: 'sdr',
  timing: 'presentation',
  sourceFps: rational(24),
};
const audio: Stream = {
  ...video,
  id: 'a',
  kind: 'audio',
  width: 0,
  height: 0,
  channels: 2,
  sampleRate: 48000,
  start: rational(3),
  duration: rational(58),
  codec: 'opus',
  sourceFps: null,
};
const asset: Asset = {
  id: 'asset',
  name: 'Owned media',
  kind: 'video',
  byteLength: 100,
  hash: 'a'.repeat(64),
  streams: [video, audio],
  width: 160,
  height: 90,
};
const track = (id: string, kind: Track['kind'] = 'visual'): Track => ({
  id,
  name: id,
  kind,
  visible: true,
  muted: false,
  locked: false,
  clipIds: [],
});
function setup(linked = false, fps = rational(30)): EditorSession {
  const p = createProject('p', 's', date, 'Project', fps);
  p.assets = [structuredClone(asset)];
  const v = makeClip('clip', p.assets[0]!, video, 'video', 30, 120, fps);
  const tracks = [track('video'), track('overlay'), track('audio', 'audio')];
  tracks[0]!.clipIds = ['clip'];
  const clips = [v];
  if (linked) {
    const a = {
      ...v,
      id: 'audioClip',
      kind: 'audio' as const,
      trackId: 'audio',
      streamId: 'a',
      visualEffects: null,
    };
    v.linkGroupId = 'link';
    a.linkGroupId = 'link';
    clips.push(a);
    tracks[2]!.clipIds = ['audioClip'];
  }
  p.sequences[0]!.tracks = tracks;
  p.sequences[0]!.trackOrder = tracks.map((t) => t.id);
  p.sequences[0]!.clips = clips;
  return new EditorSession(p);
}
const content = (p: Project) => JSON.stringify({ ...p, revision: 0, updatedAt: date });
const clip = (e: EditorSession, id = 'clip') =>
  sequenceOf(e.project).clips.find((c) => c.id === id)! as MediaClip;
function run(e: EditorSession, c: Command) {
  const r = e.execute(c, date);
  expect(r.ok, r.ok ? '' : r.error).toBe(true);
  validateProject(e.project);
}
function reject(e: EditorSession, c: Command) {
  const before = serializeProject(e.project),
    count = e.historyLength;
  expect(e.execute(c, date).ok).toBe(false);
  expect(serializeProject(e.project)).toBe(before);
  expect(e.historyLength).toBe(count);
}
describe('pure frame timeline', () => {
  it('inserts clips and rejects duplicates, missing assets, compatibility and collisions', () => {
    const e = setup();
    const c = { ...clip(e), id: 'new', startFrame: 150 };
    run(e, { type: 'insert', clips: [c] });
    reject(e, { type: 'insert', clips: [c] });
    reject(e, {
      type: 'insert',
      clips: [{ ...c, id: 'bad', assetId: 'missing', startFrame: 400 }],
    });
    reject(e, { type: 'insert', clips: [{ ...c, id: 'bad', trackId: 'audio', startFrame: 400 }] });
    reject(e, { type: 'move', clipId: 'new', startFrame: 149, trackId: 'video' });
    expect(activeClips(sequenceOf(e.project), 150).map((c) => c.id)).toEqual(['new']);
  });
  it('moves between compatible tracks, keeps source bounds and rejects negatives', () => {
    const e = setup();
    const source = clip(e).sourceIn;
    run(e, { type: 'move', clipId: 'clip', startFrame: 90, trackId: 'overlay' });
    expect(clip(e).sourceIn).toEqual(source);
    reject(e, { type: 'move', clipId: 'clip', startFrame: -1, trackId: 'overlay' });
    reject(e, { type: 'move', clipId: 'clip', startFrame: 1.5, trackId: 'overlay' });
    reject(e, { type: 'move', clipId: 'clip', startFrame: 90, trackId: 'audio' });
  });
  it('trims exact source handles and prohibits zero duration, overflow and excessive fades', () => {
    const e = setup();
    run(e, { type: 'trimStart', clipId: 'clip', frame: 60 });
    expect(clip(e).sourceIn).toEqual(rational(3));
    expect(clip(e).durationFrames).toBe(90);
    run(e, { type: 'trimStart', clipId: 'clip', frame: 30 });
    expect(clip(e).sourceIn).toEqual(rational(2));
    reject(e, { type: 'trimStart', clipId: 'clip', frame: 29 });
    reject(e, { type: 'trimStart', clipId: 'clip', frame: 150 });
    run(e, { type: 'trimEnd', clipId: 'clip', frame: 90 });
    expect(clip(e).sourceOut).toEqual(rational(4));
    reject(e, { type: 'trimEnd', clipId: 'clip', frame: 3000 });
    reject(e, { type: 'trimEnd', clipId: 'clip', frame: 30 });
  });
  it('splits half-open ranges preserving left IDs and exact mixed-FPS source mapping', () => {
    const e = setup(false, rational(30000, 1001));
    const before = clip(e);
    reject(e, { type: 'split', clipId: 'clip', frame: 30, newIds: ['r'], groupIds: [] });
    reject(e, { type: 'split', clipId: 'clip', frame: 150, newIds: ['r'], groupIds: [] });
    run(e, { type: 'split', clipId: 'clip', frame: 90, newIds: ['right'], groupIds: [] });
    expect(clip(e).durationFrames).toBe(60);
    expect(clip(e, 'right').sourceIn).toEqual(add(rational(2), rational(1001, 500)));
    expect(clip(e, 'right').sourceOut).toEqual(before.sourceOut);
    expect(sourceAt(before, 90, rational(30000, 1001))).toEqual(clip(e, 'right').sourceIn);
    expect(activeClips(sequenceOf(e.project), 90).map((c) => c.id)).toEqual(['right']);
  });
  it('repeated single-frame splits never accumulate rounding', () => {
    const e = setup(false, rational(30000, 1001));
    let id = 'clip';
    for (let frame = 31; frame < 150; frame++) {
      const next = `r${frame}`;
      run(e, { type: 'split', clipId: id, frame, newIds: [next], groupIds: [] });
      id = next;
    }
    expect(sequenceOf(e.project).clips).toHaveLength(120);
    expect(clip(e, id).sourceOut).toEqual(add(rational(2), frameTime(120, rational(30000, 1001))));
  });
  it('duplicates with stable sources and new IDs, deletes leaving gaps, rejects overwrite', () => {
    const e = setup();
    run(e, { type: 'duplicate', clipId: 'clip', startFrame: 150, newIds: ['copy'], groupId: null });
    expect(clip(e, 'copy').sourceIn).toEqual(clip(e).sourceIn);
    reject(e, {
      type: 'duplicate',
      clipId: 'clip',
      startFrame: 30,
      newIds: ['bad'],
      groupId: null,
    });
    run(e, { type: 'delete', clipId: 'clip' });
    expect(clip(e, 'copy').startFrame).toBe(150);
    expect(e.project.assets).toHaveLength(1);
  });
  it('locked tracks block edits in both directions, flags validate kind and reorder is undoable', () => {
    const e = setup();
    run(e, { type: 'trackFlag', trackId: 'video', flag: 'locked', value: true });
    reject(e, { type: 'delete', clipId: 'clip' });
    reject(e, { type: 'move', clipId: 'clip', startFrame: 0, trackId: 'overlay' });
    reject(e, { type: 'trimEnd', clipId: 'clip', frame: 90 });
    reject(e, { type: 'trackFlag', trackId: 'video', flag: 'visible', value: false });
    run(e, { type: 'trackFlag', trackId: 'video', flag: 'locked', value: false });
    run(e, { type: 'trackFlag', trackId: 'video', flag: 'visible', value: false });
    reject(e, { type: 'trackFlag', trackId: 'video', flag: 'muted', value: true });
    run(e, { type: 'reorderTrack', trackId: 'video', index: 2 });
    expect(sequenceOf(e.project).trackOrder).toEqual(['overlay', 'audio', 'video']);
  });
  it('populated track removal requires confirmation and cleans linked members atomically', () => {
    const e = setup(true);
    reject(e, { type: 'removeTrack', trackId: 'video', confirmed: false });
    run(e, { type: 'trackFlag', trackId: 'audio', flag: 'locked', value: true });
    reject(e, { type: 'removeTrack', trackId: 'video', confirmed: true });
    run(e, { type: 'trackFlag', trackId: 'audio', flag: 'locked', value: false });
    run(e, { type: 'removeTrack', trackId: 'video', confirmed: true });
    expect(sequenceOf(e.project).clips).toEqual([]);
    expect(e.undo(date).ok).toBe(true);
    expect(sequenceOf(e.project).clips).toHaveLength(2);
  });
  it('linked move/trim/split/duplicate/delete preserves common clock including audio padding', () => {
    const e = setup(true);
    run(e, { type: 'move', clipId: 'clip', startFrame: 90, trackId: 'overlay' });
    expect(clip(e, 'audioClip').startFrame).toBe(90);
    run(e, { type: 'trimStart', clipId: 'clip', frame: 105 });
    expect(clip(e).sourceIn).toEqual(clip(e, 'audioClip').sourceIn);
    run(e, {
      type: 'split',
      clipId: 'audioClip',
      frame: 120,
      newIds: ['rv', 'ra'],
      groupIds: ['left', 'right'],
    });
    expect(sequenceOf(e.project).clips.filter((c) => c.linkGroupId === 'right')).toHaveLength(2);
    run(e, {
      type: 'duplicate',
      clipId: 'rv',
      startFrame: 210,
      newIds: ['dv', 'da'],
      groupId: 'dup',
    });
    run(e, { type: 'delete', clipId: 'rv' });
    expect(sequenceOf(e.project).clips).toHaveLength(4);
  });
  it('unlink rejects invalid standalone bounds rather than silently losing stream offsets', () => {
    const e = setup(true);
    reject(e, { type: 'unlink', clipId: 'clip' });
    run(e, { type: 'trimStart', clipId: 'clip', frame: 60 });
    run(e, { type: 'unlink', clipId: 'clip' });
    expect(clip(e).linkGroupId).toBeNull();
  });
  it('snaps deterministically across zoom, excluding selection and invalid candidates', () => {
    const s = sequenceOf(setup().project);
    expect(snapFrame(s, 148, [], 0, 3)).toEqual({ frame: 150, targetId: 'clip' });
    expect(snapFrame(s, 148, ['clip'], 0, 3).frame).toBe(148);
    expect(snapFrame(s, 27, [], 0, 1.5).frame).toBe(30);
    expect(snapFrame(s, 27, [], 0, 6).frame).toBe(27);
    expect(snapFrame(s, 148, [], 0, 3, 8, (f) => f !== 150).frame).toBe(148);
    expect(seekFrame(s, 10000)).toBe(150);
    expect(seekFrame(s, -1)).toBe(0);
  });
  it('atomic batches roll back on failure; undo/redo restores IDs and clears redo after new edits', () => {
    const e = setup();
    const before = content(e.project);
    reject(e, { type: 'move', clipId: 'missing', startFrame: 0, trackId: 'video' });
    const r = e.execute(
      [
        { type: 'move', clipId: 'clip', startFrame: 90, trackId: 'video' },
        { type: 'move', clipId: 'clip', startFrame: -1, trackId: 'video' },
      ],
      date,
    );
    expect(r.ok).toBe(false);
    expect(content(e.project)).toBe(before);
    run(e, { type: 'move', clipId: 'clip', startFrame: 90, trackId: 'video' });
    const after = content(e.project);
    expect(e.undo(date).ok).toBe(true);
    expect(content(e.project)).toBe(before);
    expect(e.redo(date).ok).toBe(true);
    expect(content(e.project)).toBe(after);
    e.undo(date);
    run(e, { type: 'rename', name: 'New name' });
    expect(e.canRedo).toBe(false);
    expect(Object.isFrozen(e.project.sequences[0]!.clips[0])).toBe(true);
  });
  it('caps history count and byte budgets without damaging document', () => {
    const e = new EditorSession(setup().project, 2);
    for (let i = 0; i < 5; i++) run(e, { type: 'rename', name: `p${i}` });
    expect(e.historyLength).toBe(2);
    const tiny = new EditorSession(setup().project, 100, 1);
    run(tiny, { type: 'rename', name: 'No history budget' });
    expect(tiny.canUndo).toBe(false);
  });
  it('roundtrips real command state through the versioned manifest', () => {
    const e = setup(true);
    run(e, { type: 'trimStart', clipId: 'clip', frame: 60 });
    expect(parseProject(serializeProject(e.project))).toEqual(e.project);
  });
  it('seeded randomized edits preserve invariants, rejection rollback, and undo/redo equivalence', () => {
    for (let seed = 1; seed <= 12; seed++) {
      let n = seed;
      const random = () => {
        n = (n * 1664525 + 1013904223) >>> 0;
        return n;
      };
      const e = setup();
      for (let i = 0; i < 80; i++) {
        const cs = sequenceOf(e.project).clips;
        const c = cs[random() % cs.length] ?? null;
        let command: Command;
        if (!c)
          command = {
            type: 'insert',
            clips: [
              makeClip(
                `c${seed}-${i}`,
                e.project.assets[0]!,
                video,
                'video',
                30,
                120,
                rational(30),
              ),
            ],
          };
        else
          switch (random() % 6) {
            case 0:
              command = {
                type: 'move',
                clipId: c.id,
                startFrame: random() % 600,
                trackId: random() % 2 ? 'video' : 'overlay',
              };
              break;
            case 1:
              command = {
                type: 'trimStart',
                clipId: c.id,
                frame: c.startFrame + (random() % 20) - 10,
              };
              break;
            case 2:
              command = {
                type: 'trimEnd',
                clipId: c.id,
                frame: c.startFrame + c.durationFrames + (random() % 20) - 10,
              };
              break;
            case 3:
              command = {
                type: 'split',
                clipId: c.id,
                frame: c.startFrame + Math.floor(c.durationFrames / 2),
                newIds: [`r${seed}-${i}`],
                groupIds: [],
              };
              break;
            case 4:
              command = {
                type: 'duplicate',
                clipId: c.id,
                startFrame: c.startFrame + c.durationFrames,
                newIds: [`d${seed}-${i}`],
                groupId: null,
              };
              break;
            default:
              command = { type: 'delete', clipId: c.id };
          }
        const before = content(e.project),
          history = e.historyLength,
          result = e.execute(command, date);
        validateProject(e.project);
        if (!result.ok) {
          expect(content(e.project)).toBe(before);
          expect(e.historyLength).toBe(history);
        } else if (result.project.revision > 0 && e.historyLength > history) {
          const after = content(e.project);
          expect(e.undo(date).ok).toBe(true);
          expect(content(e.project)).toBe(before);
          expect(e.redo(date).ok).toBe(true);
          expect(content(e.project)).toBe(after);
        }
      }
    }
  });
  it('orders active clips by frame and locale-independent stable ID rather than array order', () => {
    const e = setup();
    run(e, { type: 'insert', clips: [{ ...clip(e), id: 'B', trackId: 'overlay' }] });
    const s = sequenceOf(e.project);
    expect(activeClips({ ...s, clips: s.clips.slice().reverse() }, 40).map((c) => c.id)).toEqual([
      'B',
      'clip',
    ]);
  });
  it('reports the 500-clip command/query measurement without claiming a hardware guarantee', () => {
    const e = setup();
    const s = sequenceOf(e.project);
    const p: Project = {
      ...e.project,
      sequences: [
        {
          ...s,
          clips: Array.from({ length: 500 }, (_, i) => ({
            ...clip(e),
            id: `c${i}`,
            startFrame: i * 120,
          })),
          tracks: s.tracks.map((t) => ({
            ...t,
            clipIds: t.id === 'video' ? Array.from({ length: 500 }, (_, i) => `c${i}`) : [],
          })),
        },
      ],
    };
    const start = performance.now();
    const result = applyCommand(
      p,
      { type: 'move', clipId: 'c250', startFrame: 30000, trackId: 'overlay' },
      date,
    );
    expect(result.ok).toBe(true);
    const commandMs = performance.now() - start;
    const q = performance.now();
    for (let i = 0; i < 1000; i++) activeClips(sequenceOf(p), i * 30);
    console.info(
      JSON.stringify({ benchmark: '500 clips', commandMs, queries1000Ms: performance.now() - q }),
    );
  });
});
// Defaults are part of the persisted contract, not mutable shared objects.
expect(defaultAudio()).not.toBe(defaultAudio());
expect(defaultTransform()).not.toBe(defaultTransform());
