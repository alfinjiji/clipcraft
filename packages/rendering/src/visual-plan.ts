import {
  sequenceOf,
  frameTime,
  compare,
  add,
  sub,
  mul,
  transitionWindow,
  transitionActive,
  transitionWeights,
  pixelEffectsEnabled,
} from '@clipcraft/project-schema';
import type {
  Project,
  Sequence,
  Clip,
  MediaClip,
  Rational,
  Transition,
  Asset,
  Stream,
} from '@clipcraft/project-schema';
export type VisualLayer =
  | { kind: 'video'; clip: MediaClip; asset: Asset; stream: Stream; time: Rational }
  | { kind: 'static'; clip: Clip };
export function sourceTimeAt(clip: MediaClip, time: Rational, sequence: Sequence): Rational {
  return add(clip.sourceIn, mul(sub(time, frameTime(clip.startFrame, sequence.fps)), clip.rate));
}

export type VisualInstruction =
  | { kind: 'single'; layer: VisualLayer }
  | {
      kind: 'transition';
      edge: Transition;
      first: VisualLayer | null;
      second: VisualLayer | null;
      weights: ReturnType<typeof transitionWeights>;
    };
export function projectNeedsPixelRenderer(project: Project) {
  const s = sequenceOf(project);
  return (
    s.transitions.some((edge) => transitionActive(s, edge)) ||
    s.clips.some(
      (c) =>
        c.enabled &&
        pixelEffectsEnabled(c) &&
        s.tracks.some((t) => t.id === c.trackId && t.visible),
    )
  );
}
function layer(project: Project, sequence: Sequence, clip: Clip, time: Rational): VisualLayer {
  if (clip.kind === 'audio') throw new Error('Audio on a visual track.');
  if (clip.kind !== 'video') return { kind: 'static', clip };
  const asset = project.assets.find((a) => a.id === clip.assetId)!;
  const stream = asset.streams.find((s) => s.id === clip.streamId)!;
  return {
    kind: 'video',
    clip: clip as MediaClip,
    asset,
    stream,
    time: sourceTimeAt(clip, time, sequence),
  };
}
/** Same half-open exact traversal for preview, export and preflight. A pair appears once at its track z. */
export function compositionPlanAt(project: Project, time: Rational): VisualInstruction[] {
  const s = sequenceOf(project),
    instructions: VisualInstruction[] = [];
  for (const id of s.trackOrder) {
    const track = s.tracks.find((t) => t.id === id)!;
    if (track.kind !== 'visual' || !track.visible) continue;
    const edges = s.transitions.filter(
      (edge) =>
        edge.trackId === id &&
        transitionActive(s, edge) &&
        (() => {
          const w = transitionWindow(s, edge);
          return (
            compare(time, frameTime(w.start, s.fps)) >= 0 &&
            compare(time, frameTime(w.end, s.fps)) < 0
          );
        })(),
    );
    if (edges.length > 1) throw new Error('Overlapping transition windows.');
    const edge = edges[0];
    if (edge) {
      const w = transitionWindow(s, edge),
        black = edge.kind === 'fade-to-black',
        before = compare(time, frameTime(w.cut, s.fps)) < 0;
      instructions.push({
        kind: 'transition',
        edge,
        first: !black || before ? layer(project, s, w.a, time) : null,
        second: !black || !before ? layer(project, s, w.b, time) : null,
        weights: transitionWeights(s, edge, time),
      });
    } else {
      for (const clip of s.clips)
        if (
          clip.trackId === id &&
          clip.enabled &&
          compare(time, frameTime(clip.startFrame, s.fps)) >= 0 &&
          compare(time, frameTime(clip.startFrame + clip.durationFrames, s.fps)) < 0
        )
          instructions.push({ kind: 'single', layer: layer(project, s, clip, time) });
    }
  }
  const layers = instructionLayers(instructions);
  if (layers.filter((l) => l.kind === 'video').length > 2)
    throw new Error(
      'Preview supports two simultaneous video layers, including transition handles. Hide or disable additional layers.',
    );
  if (layers.filter((l) => l.kind === 'static').length > 4)
    throw new Error(
      'Preview supports four simultaneous static overlays, including transition handles. Hide or disable additional layers.',
    );
  return instructions;
}
export function instructionLayers(instructions: VisualInstruction[]) {
  return instructions.flatMap((i) =>
    i.kind === 'single'
      ? [i.layer]
      : [i.first, i.second].filter((l): l is VisualLayer => l !== null),
  );
}
export function effectBoundaryFrames(project: Project) {
  const s = sequenceOf(project),
    frames = new Set([0]);
  for (const c of s.clips) {
    frames.add(c.startFrame);
    frames.add(c.startFrame + c.durationFrames);
    for (const fade of [c.visualEffects?.fadeIn, c.visualEffects?.fadeOut])
      if (fade) {
        frames.add(Math.max(0, c.startFrame + fade.startFrame));
        frames.add(Math.max(0, c.startFrame + fade.startFrame + fade.durationFrames));
      }
  }
  for (const edge of s.transitions) {
    const w = transitionWindow(s, edge);
    frames.add(w.start);
    frames.add(w.cut);
    frames.add(w.end);
  }
  return [...frames].filter((f) => f >= 0);
}
