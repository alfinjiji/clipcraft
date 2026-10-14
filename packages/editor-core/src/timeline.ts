import {
  validateProject,
  sequenceOf,
  extent,
  sourceAt,
  frameTime,
  add,
  sub,
  normalizeProjectName,
  isMediaClip,
  neutralVisualEffects,
  shiftFadePhase,
} from '@clipcraft/project-schema';
import type {
  Project,
  Sequence,
  Track,
  Clip,
  Asset,
  Transform,
  AudioProperties,
  TextStyle,
  CaptionStyle,
  VisualEffects,
  EffectSlot,
  Transition,
} from '@clipcraft/project-schema';
type SetVisualEffect = {
  [K in EffectSlot]: {
    type: 'setVisualEffect';
    clipId: string;
    slot: K;
    effect: VisualEffects[K];
  };
}[EffectSlot];
export type Command =
  | SetVisualEffect
  | { type: 'setVisualEffects'; clipId: string; effects: VisualEffects }
  | { type: 'toggleVisualEffect'; clipId: string; slot: EffectSlot; enabled: boolean }
  | { type: 'resetVisualEffects'; clipId: string; slot?: EffectSlot }
  | { type: 'setClipFade'; clipId: string; slot: 'fadeIn' | 'fadeOut'; durationFrames: number }
  | { type: 'setTransition'; transition: Transition }
  | { type: 'toggleTransition'; transitionId: string; enabled: boolean }
  | { type: 'removeTransition'; transitionId: string }
  | { type: 'setText'; clipId: string; text: string; style?: TextStyle }
  | { type: 'captionStyle'; style: CaptionStyle }
  | { type: 'rename'; name: string }
  | { type: 'registerAsset'; asset: Asset }
  | { type: 'addTrack'; track: Track }
  | { type: 'removeTrack'; trackId: string; confirmed: boolean }
  | { type: 'reorderTrack'; trackId: string; index: number }
  | { type: 'trackFlag'; trackId: string; flag: 'locked' | 'visible' | 'muted'; value: boolean }
  | { type: 'insert'; clips: Clip[] }
  | { type: 'move'; clipId: string; startFrame: number; trackId: string }
  | { type: 'trimStart' | 'trimEnd'; clipId: string; frame: number }
  | { type: 'split'; clipId: string; frame: number; newIds: string[]; groupIds: string[] }
  | {
      type: 'duplicate';
      clipId: string;
      startFrame: number;
      newIds: string[];
      groupId: string | null;
    }
  | { type: 'delete'; clipId: string }
  | { type: 'unlink'; clipId: string }
  | { type: 'setEnabled'; clipId: string; enabled: boolean }
  | { type: 'setAudioEnabled'; clipId: string; enabled: boolean }
  | { type: 'setTransform'; clipId: string; transform: Transform }
  | { type: 'setAudio'; clipId: string; audio: AudioProperties }
  | { type: 'sequenceSize'; width: number; height: number };
export type DocumentPatch = Partial<
  Pick<Project, 'name' | 'assets' | 'sequences' | 'timelineSettings'>
>;
export function documentPatch(from: Project, to: Project): DocumentPatch {
  return {
    ...(from.name !== to.name ? { name: to.name } : {}),
    ...(from.assets !== to.assets ? { assets: to.assets } : {}),
    ...(from.sequences !== to.sequences ? { sequences: to.sequences } : {}),
    ...(from.timelineSettings !== to.timelineSettings
      ? { timelineSettings: to.timelineSettings }
      : {}),
  };
}
export interface EditResult {
  ok: true;
  project: Project;
  description: string;
  inverse: DocumentPatch;
}
export interface EditFailure {
  ok: false;
  error: string;
}
function assert(condition: unknown, message: string): asserts condition {
  if (!condition) throw new Error(message);
}
function rebuilt(s: Sequence, clips: Clip[], tracks = s.tracks): Sequence {
  return {
    ...s,
    clips,
    tracks: tracks.map((t) => ({
      ...t,
      clipIds: clips.filter((c) => c.trackId === t.id).map((c) => c.id),
    })),
  };
}
export function linkedClips(s: Sequence, id: string): Clip[] {
  const c = s.clips.find((c) => c.id === id);
  assert(c, 'Clip no longer exists.');
  return c.linkGroupId ? s.clips.filter((x) => x.linkGroupId === c.linkGroupId) : [c];
}
function editable(s: Sequence, cs: Clip[]) {
  for (const c of cs) {
    const t = s.tracks.find((t) => t.id === c.trackId);
    assert(t && !t.locked, 'Track is locked. Unlock it before editing.');
  }
}
export function applyCommand(
  project: Project,
  command: Command,
  date: string,
): EditResult | EditFailure {
  try {
    project = validateProject(project);
    let s = sequenceOf(project),
      assets = project.assets,
      name = project.name;
    const track = (id: string) => {
      const t = s.tracks.find((t) => t.id === id);
      assert(t, 'Track no longer exists.');
      return t;
    };
    const replace = (cs: Clip[]) => {
      const ids = new Set(cs.map((c) => c.id));
      s = rebuilt(s, [...s.clips.filter((c) => !ids.has(c.id)), ...cs]);
    };
    switch (command.type) {
      case 'setVisualEffect':
      case 'setVisualEffects':
      case 'toggleVisualEffect':
      case 'resetVisualEffects':
      case 'setClipFade': {
        const clip = s.clips.find((c) => c.id === command.clipId);
        assert(clip && clip.kind !== 'audio', 'Select a visual clip for effects.');
        editable(s, [clip]);
        let effects = clip.visualEffects!;
        if (command.type === 'setVisualEffect')
          effects = { ...effects, [command.slot]: structuredClone(command.effect) };
        else if (command.type === 'setVisualEffects') effects = structuredClone(command.effects);
        else if (command.type === 'resetVisualEffects')
          effects = command.slot ? { ...effects, [command.slot]: null } : neutralVisualEffects();
        else if (command.type === 'toggleVisualEffect') {
          const value = effects[command.slot];
          assert(value, 'Add the effect before toggling it.');
          effects = { ...effects, [command.slot]: { ...value, enabled: command.enabled } };
        } else {
          assert(
            Number.isSafeInteger(command.durationFrames) &&
              command.durationFrames >= 1 &&
              command.durationFrames <= clip.durationFrames,
            'Fade duration must fit the clip.',
          );
          effects = {
            ...effects,
            [command.slot]: {
              version: 1,
              enabled: true,
              startFrame:
                command.slot === 'fadeIn' ? 0 : clip.durationFrames - command.durationFrames,
              durationFrames: command.durationFrames,
            },
          };
        }
        replace([{ ...clip, visualEffects: effects }]);
        break;
      }
      case 'setTransition':
      case 'toggleTransition':
      case 'removeTransition': {
        const edge =
          command.type === 'setTransition'
            ? command.transition
            : s.transitions.find((t) => t.id === command.transitionId);
        assert(edge, 'Transition no longer exists.');
        const endpoints = s.clips.filter((c) => c.id === edge.fromClipId || c.id === edge.toClipId);
        assert(endpoints.length === 2, 'Transition needs two visual endpoints.');
        editable(s, endpoints);
        const old = s.transitions.find((t) => t.id === edge.id);
        if (old)
          editable(
            s,
            s.clips.filter((c) => c.id === old.fromClipId || c.id === old.toClipId),
          );
        s = {
          ...s,
          transitions:
            command.type === 'removeTransition'
              ? s.transitions.filter((t) => t.id !== edge.id)
              : [
                  ...s.transitions.filter((t) => t.id !== edge.id),
                  {
                    ...edge,
                    ...(command.type === 'toggleTransition' ? { enabled: command.enabled } : {}),
                  },
                ],
        };
        break;
      }
      case 'sequenceSize':
        s = { ...s, width: command.width, height: command.height };
        break;
      case 'setTransform':
      case 'setAudio': {
        const clip = s.clips.find((c) => c.id === command.clipId);
        assert(clip, 'Clip no longer exists.');
        editable(s, [clip]);
        assert(
          command.type === 'setAudio' ? clip.kind === 'audio' : clip.kind !== 'audio',
          'Property is incompatible with clip kind.',
        );
        replace([
          {
            ...clip,
            ...(command.type === 'setAudio'
              ? { audio: command.audio }
              : { transform: command.transform }),
          },
        ]);
        break;
      }
      case 'rename':
        name = normalizeProjectName(command.name);
        break;
      case 'registerAsset':
        assert(!assets.some((a) => a.id === command.asset.id), 'Asset ID already exists.');
        assets = [...assets, command.asset];
        break;
      case 'addTrack':
        assert(!s.tracks.some((t) => t.id === command.track.id), 'Track ID already exists.');
        assert(command.track.clipIds.length === 0, 'New tracks must be empty.');
        s = {
          ...s,
          tracks: [...s.tracks, command.track],
          trackOrder: [...s.trackOrder, command.track.id],
        };
        break;
      case 'removeTrack': {
        const t = track(command.trackId);
        assert(!t.locked, 'Track is locked.');
        assert(
          t.clipIds.length === 0 || command.confirmed,
          'Confirm removal of the populated track.',
        );
        const ids = new Set(t.clipIds.flatMap((id) => linkedClips(s, id).map((c) => c.id)));
        editable(
          s,
          s.clips.filter((c) => ids.has(c.id)),
        );
        s = rebuilt(
          { ...s, trackOrder: s.trackOrder.filter((id) => id !== t.id) },
          s.clips.filter((c) => !ids.has(c.id)),
          s.tracks.filter((x) => x.id !== t.id),
        );
        break;
      }
      case 'reorderTrack': {
        const t = track(command.trackId);
        assert(!t.locked, 'Track is locked.');
        assert(
          Number.isInteger(command.index) &&
            command.index >= 0 &&
            command.index < s.trackOrder.length,
          'Invalid track position.',
        );
        const order = s.trackOrder.filter((id) => id !== t.id);
        order.splice(command.index, 0, t.id);
        s = { ...s, trackOrder: order };
        break;
      }
      case 'trackFlag': {
        const t = track(command.trackId);
        assert(!t.locked || command.flag === 'locked', 'Track is locked.');
        assert(
          command.flag === 'locked' ||
            (command.flag === 'visible' && t.kind === 'visual') ||
            (command.flag === 'muted' && t.kind === 'audio'),
          'Flag incompatible with track.',
        );
        s = {
          ...s,
          tracks: s.tracks.map((x) =>
            x.id === t.id ? { ...x, [command.flag]: command.value } : x,
          ),
        };
        break;
      }
      case 'insert':
        assert(command.clips.length > 0, 'No clips to insert.');
        assert(
          command.clips.every((c) => !s.clips.some((x) => x.id === c.id)),
          'Clip ID already exists.',
        );
        editable(s, command.clips);
        s = rebuilt(s, [...s.clips, ...command.clips]);
        break;
      case 'move': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        const origin = cs.find((c) => c.id === command.clipId)!;
        const target = track(command.trackId);
        assert(!target.locked, 'Destination track is locked.');
        assert(
          (origin.kind === 'audio') === (target.kind === 'audio'),
          'Incompatible destination track.',
        );
        const delta = command.startFrame - origin.startFrame;
        replace(
          cs.map((c) => ({
            ...c,
            startFrame: c.startFrame + delta,
            trackId: c.id === origin.id ? target.id : c.trackId,
          })),
        );
        break;
      }
      case 'trimStart':
      case 'trimEnd': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        assert(Number.isSafeInteger(command.frame), 'Trim must use an integer frame.');
        replace(
          cs.map((c) => {
            if (!isMediaClip(c))
              return {
                ...c,
                startFrame: command.type === 'trimStart' ? command.frame : c.startFrame,
                visualEffects:
                  command.type === 'trimStart'
                    ? shiftFadePhase(c.visualEffects, command.frame - c.startFrame)
                    : c.visualEffects,
                durationFrames:
                  command.type === 'trimStart'
                    ? c.startFrame + c.durationFrames - command.frame
                    : command.frame - c.startFrame,
              };
            if (command.type === 'trimStart') {
              const delta = command.frame - c.startFrame;
              const sourceIn =
                c.kind === 'image' ? c.sourceIn : add(c.sourceIn, frameTime(delta, s.fps));
              const durationFrames = c.durationFrames - delta;
              return {
                ...c,
                startFrame: command.frame,
                visualEffects: shiftFadePhase(c.visualEffects, delta),
                durationFrames,
                sourceIn,
                sourceOut: add(sourceIn, frameTime(durationFrames, s.fps)),
              };
            }
            const durationFrames = command.frame - c.startFrame;
            return {
              ...c,
              durationFrames,
              sourceOut: add(c.sourceIn, frameTime(durationFrames, s.fps)),
            };
          }),
        );
        break;
      }
      case 'split': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        assert(command.newIds.length === cs.length, 'Split IDs missing.');
        assert(
          Number.isSafeInteger(command.frame) &&
            cs.every(
              (c) =>
                command.frame > c.startFrame && command.frame < c.startFrame + c.durationFrames,
            ),
          'Split must be inside the clip.',
        );
        assert(cs.length === 1 || command.groupIds.length === 2, 'Split link groups missing.');
        const pieces = cs.flatMap<Clip>((c, i) => {
          const leftDuration = command.frame - c.startFrame,
            rightDuration = c.durationFrames - leftDuration;
          if (!isMediaClip(c))
            return [
              { ...c, durationFrames: leftDuration },
              {
                ...c,
                id: command.newIds[i]!,
                startFrame: command.frame,
                visualEffects: shiftFadePhase(c.visualEffects, leftDuration),
                durationFrames: rightDuration,
              },
            ];
          const rightIn = c.kind === 'image' ? c.sourceIn : sourceAt(c, command.frame, s.fps);
          return [
            {
              ...c,
              durationFrames: leftDuration,
              sourceOut: add(c.sourceIn, frameTime(leftDuration, s.fps)),
              linkGroupId: cs.length === 2 ? command.groupIds[0]! : null,
            },
            {
              ...c,
              id: command.newIds[i]!,
              startFrame: command.frame,
              visualEffects: shiftFadePhase(c.visualEffects, leftDuration),
              durationFrames: rightDuration,
              sourceIn: rightIn,
              sourceOut: add(rightIn, frameTime(rightDuration, s.fps)),
              linkGroupId: cs.length === 2 ? command.groupIds[1]! : null,
            },
          ];
        });
        const ids = new Set(cs.map((c) => c.id));
        s = rebuilt(s, [...s.clips.filter((c) => !ids.has(c.id)), ...pieces]);
        s = {
          ...s,
          transitions: s.transitions.map((edge) => {
            const index = cs.findIndex((c) => c.id === edge.fromClipId);
            return index < 0 ? edge : { ...edge, fromClipId: command.newIds[index]! };
          }),
        };
        break;
      }
      case 'duplicate': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        assert(command.newIds.length === cs.length, 'Duplicate IDs missing.');
        assert(cs.length === 1 || command.groupId, 'New link group missing.');
        const delta = command.startFrame - cs[0]!.startFrame;
        s = rebuilt(s, [
          ...s.clips,
          ...cs.map((c, i): Clip => {
            const common = { id: command.newIds[i]!, startFrame: c.startFrame + delta };
            if (!isMediaClip(c)) return { ...c, ...common };
            return { ...c, ...common, linkGroupId: cs.length === 2 ? command.groupId : null };
          }),
        ]);
        break;
      }
      case 'delete': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        const ids = new Set(cs.map((c) => c.id));
        s = rebuilt(
          s,
          s.clips.filter((c) => !ids.has(c.id)),
        );
        break;
      }
      case 'unlink': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        replace(cs.map((c) => ({ ...c, linkGroupId: null })));
        break;
      }
      case 'setText': {
        const clip = s.clips.find((c) => c.id === command.clipId);
        assert(clip && !isMediaClip(clip), 'Select a title or caption.');
        editable(s, [clip]);
        assert(clip.kind === 'text' || !command.style, 'Caption styles use their shared group.');
        replace([
          {
            ...clip,
            text: command.text,
            ...(clip.kind === 'text' && command.style ? { style: command.style } : {}),
          },
        ]);
        break;
      }
      case 'captionStyle': {
        editable(
          s,
          s.clips.filter((c) => c.kind === 'caption' && c.captionGroupId === command.style.id),
        );
        s = {
          ...s,
          captionStyles: [
            ...s.captionStyles.filter((x) => x.id !== command.style.id),
            command.style,
          ],
        };
        break;
      }
      case 'setEnabled': {
        const cs = linkedClips(s, command.clipId);
        editable(s, cs);
        replace(cs.map((c) => ({ ...c, enabled: command.enabled })));
        break;
      }
      case 'setAudioEnabled': {
        const clip = s.clips.find((c) => c.id === command.clipId);
        assert(clip?.kind === 'audio', 'Mute requires an audio clip.');
        editable(s, [clip]);
        replace([{ ...clip, enabled: command.enabled }]);
        break;
      }
    }
    if (command.type === 'delete' || command.type === 'removeTrack')
      s = {
        ...s,
        captionStyles: s.captionStyles.filter((style) =>
          s.clips.some((c) => c.kind === 'caption' && c.captionGroupId === style.id),
        ),
        transitions: s.transitions.filter(
          (edge) =>
            s.clips.some((c) => c.id === edge.fromClipId) &&
            s.clips.some((c) => c.id === edge.toClipId),
        ),
      };
    const next: Project = {
      ...project,
      name,
      assets,
      sequences: s === sequenceOf(project) ? project.sequences : [s],
      revision: project.revision + 1,
      updatedAt: date,
    };
    validateProject(next);
    if (
      JSON.stringify({ ...next, revision: 0, updatedAt: '' }) ===
      JSON.stringify({ ...project, revision: 0, updatedAt: '' })
    )
      return { ok: true, project, description: 'No change', inverse: {} };
    return {
      ok: true,
      project: next,
      description:
        (command.type === 'delete' || command.type === 'removeTrack') &&
        sequenceOf(project).transitions.length > s.transitions.length
          ? `${command.type}; removed ${sequenceOf(project).transitions.length - s.transitions.length} attached transition(s)`
          : command.type,
      inverse: documentPatch(next, project),
    };
  } catch (error) {
    return { ok: false, error: error instanceof Error ? error.message : 'Invalid edit.' };
  }
}
export interface Snap {
  frame: number;
  targetId: string | null;
}
export function snapFrame(
  s: Sequence,
  candidate: number,
  excluded: string[],
  playhead: number,
  pixelsPerFrame: number,
  tolerancePixels = 8,
  isValid: (frame: number) => boolean = () => true,
): Snap {
  const candidates = [
    { frame: 0, id: 'origin' },
    { frame: playhead, id: 'playhead' },
    ...s.clips
      .filter((c) => !excluded.includes(c.id))
      .flatMap((c) => [
        { frame: c.startFrame, id: c.id },
        { frame: c.startFrame + c.durationFrames, id: c.id },
      ]),
  ];
  candidates.sort(
    (a, b) =>
      Math.abs(a.frame - candidate) - Math.abs(b.frame - candidate) ||
      a.frame - b.frame ||
      (a.id < b.id ? -1 : a.id > b.id ? 1 : 0),
  );
  const nearest = candidates.find((c) => isValid(c.frame));
  return nearest && Math.abs(nearest.frame - candidate) * pixelsPerFrame <= tolerancePixels
    ? { frame: nearest.frame, targetId: nearest.id }
    : { frame: candidate, targetId: null };
}
export const seekFrame = (s: Sequence, frame: number) =>
  Math.max(0, Math.min(extent(s), Math.round(Number.isFinite(frame) ? frame : 0)));
export function activeClips(s: Sequence, frame: number) {
  return s.clips
    .filter((c) => c.enabled && c.startFrame <= frame && frame < c.startFrame + c.durationFrames)
    .sort((a, b) => a.startFrame - b.startFrame || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
}
export const availableFrames = (asset: Asset, streamId: string, fps: Sequence['fps']) => {
  const st = asset.streams.find((s) => s.id === streamId);
  if (!st) throw new Error('Stream missing.');
  const span = sub(add(st.start, st.duration), st.start);
  const r = {
    num: String(BigInt(span.num) * BigInt(fps.num)),
    den: String(BigInt(span.den) * BigInt(fps.den)),
  };
  return Number(BigInt(r.num) / BigInt(r.den));
};
