import {
  validateProject,
  sequenceOf,
  extent,
  frameTime,
  rational,
  mul,
  compare,
} from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';
import { checkExportProfile } from '@clipcraft/media-engine';
import type { PreviewMedia, ExportProfile } from '@clipcraft/media-engine';
import { visualPlanAt, visualImage, compose, audioChunk, ceilSamples, seconds } from './evaluator';
import { projectNeedsPixelRenderer, effectBoundaryFrames } from './visual-plan';
import { effectGrid } from './effects/cpu';
import { EffectRenderer } from './effects/renderer';

export interface ExportProgress {
  stage: 'validating' | 'rendering' | 'finalizing' | 'checking' | 'complete';
  frames: number;
  encodedFrames: number;
  totalFrames: number;
  audioSamples: number;
  totalAudioSamples: number;
  bytes: number;
  elapsedMs: number;
}
export function planExport(value: unknown, profile: ExportProfile) {
  checkExportProfile(profile);
  const project = validateProject(structuredClone(value)),
    seq = sequenceOf(project);
  const duration = frameTime(extent(seq), seq.fps),
    count = mul(duration, rational(30));
  const frames = Number((BigInt(count.num) + BigInt(count.den) - 1n) / BigInt(count.den));
  if (frames < 1) throw new Error('Add media to the timeline before exporting.');
  if (frames > 18000 || seq.clips.length > 500)
    throw new Error(
      'Export supports at most ten minutes and 500 clips; longer projects are not qualified.',
    );
  if (profile.width / profile.height !== seq.width / seq.height)
    throw new Error('Choose an output matching the project aspect ratio.');
  const used = seq.clips.filter((clip) => {
    const track = seq.tracks.find((t) => t.id === clip.trackId)!;
    return clip.enabled && (clip.kind === 'audio' ? !track.muted : track.visible);
  });
  const ids = new Set(used.map((c) => c.assetId));
  const assets = project.assets.filter((a) => ids.has(a.id));
  const withAudio = used.some((c) => c.kind === 'audio');
  if (projectNeedsPixelRenderer(project)) effectGrid(seq.width, seq.height, 'full');
  // Validate the maximum active layers at every boundary, including a final partial output frame.
  for (const frame of new Set([
    0,
    ...used.flatMap((c) => [c.startFrame, c.startFrame + c.durationFrames - 1]),
    ...effectBoundaryFrames(project),
  ]))
    visualPlanAt(project, frameTime(frame, seq.fps));
  return {
    project,
    assets,
    frames,
    withAudio,
    duration,
    audioSamples: frames * 1600,
    contentAudioSamples: ceilSamples(duration),
  };
}
export interface OfflineEncoder {
  video(canvas: OffscreenCanvas, frame: number): Promise<void>;
  audio(left: Float32Array, right: Float32Array, start: number): Promise<void>;
  finalize(): Promise<void>;
}
/** Independent offline traversal; the same source mapping/composition/mixer as preview. */
export async function renderExport(
  project: Project,
  profile: ExportProfile,
  media: PreviewMedia,
  encoder: OfflineEncoder,
  current: () => boolean,
  progress: (frames: number, samples: number) => void,
) {
  const plan = planExport(project, profile),
    seq = sequenceOf(plan.project);
  const canvas = new OffscreenCanvas(profile.width, profile.height),
    context = canvas.getContext('2d');
  if (!context) throw new Error('Export Canvas 2D is unavailable.');
  const effects = projectNeedsPixelRenderer(plan.project)
    ? new EffectRenderer(plan.project, 'full')
    : null;
  let samples = 0;
  const check = () => {
    if (!current()) throw new Error('Export cancelled.');
  };
  try {
    await media.prepareStatic?.(
      plan.project,
      effects ? Math.max(seq.width, seq.height) : undefined,
    );
    for (let frame = 0; frame < plan.frames; frame++) {
      check();
      const time = rational(frame, 30),
        layers = [];
      try {
        if (effects) {
          const scene = await effects.render(
            time,
            {
              prepare: async (p, axis) => {
                await media.prepareStatic?.(p, axis);
              },
              visual: async (layer, axis) => {
                const image = await visualImage(plan.project, layer, media, axis);
                return { image, release: () => image.bitmap.close() };
              },
            },
            current,
          );
          context.resetTransform();
          context.globalAlpha = 1;
          context.globalCompositeOperation = 'source-over';
          context.drawImage(scene, 0, 0, profile.width, profile.height);
        } else {
          for (const layer of visualPlanAt(plan.project, time)) {
            check();
            const image = await visualImage(plan.project, layer, media);
            layers.push({ clip: layer.clip, image });
          }
          check();
          compose(context, profile.width, profile.height, seq, layers, time);
        }
        await encoder.video(canvas, frame);
      } finally {
        for (const layer of layers) layer.image.bitmap.close();
      }
      if (plan.withAudio && (frame % 15 === 14 || frame === plan.frames - 1)) {
        const count = Math.min(24000, plan.audioSamples - samples),
          content = Math.max(0, Math.min(count, plan.contentAudioSamples - samples));
        const mixed = content
          ? await audioChunk(plan.project, samples, content, media, current)
          : { left: new Float32Array(0), right: new Float32Array(0) };
        const left = new Float32Array(count),
          right = new Float32Array(count);
        left.set(mixed.left);
        right.set(mixed.right);
        check();
        await encoder.audio(left, right, samples);
        samples += count;
      }
      progress(frame + 1, samples);
    }
    check();
    await encoder.finalize();
    effects?.dispose();
    return {
      frames: plan.frames,
      samples,
      duration: seconds(plan.duration),
      paddedDuration: plan.frames / 30,
      roundingMs: seconds(rational(plan.frames, 30)) * 1000 - seconds(plan.duration) * 1000,
      finalTimeInRange: compare(rational(plan.frames - 1, 30), plan.duration) < 0,
      effects: effects?.diagnostics() ?? null,
    };
  } finally {
    effects?.dispose();
    canvas.width = 1;
    canvas.height = 1;
  }
}
