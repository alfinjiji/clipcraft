import { it, expect } from 'vitest';
import { createProject, sequenceOf, makeClip, rational } from '@clipcraft/project-schema';
import type { Asset, Stream } from '@clipcraft/project-schema';
import { planExport } from './export';
import { visualPlanAt } from './evaluator';
const profile = {
  format: 'webm-vp8' as const,
  width: 1280,
  height: 720,
  fps: 30 as const,
  bitrate: 5000000,
};
function fixture() {
  const project = createProject('p', 's', '2026-10-11T00:00:00.000Z', 'Export', rational(24));
  const stream: Stream = {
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
    sourceFps: rational(30),
  };
  const asset: Asset = {
    id: 'a',
    name: 'Owned',
    kind: 'video',
    hash: 'a'.repeat(64),
    byteLength: 1,
    width: 160,
    height: 90,
    streams: [stream],
  };
  project.assets = [asset];
  const sequence = sequenceOf(project);
  const clip = makeClip('c', asset, stream, 't', 0, 1, sequence.fps);
  sequence.tracks = [
    {
      id: 't',
      name: 'Video',
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: ['c'],
    },
  ];
  sequence.trackOrder = ['t'];
  sequence.clips = [clip];
  return project;
}
it('freezes a validated snapshot and rounds a 24 FPS endpoint to 30 FPS without early source quantization', () => {
  const project = fixture(),
    plan = planExport(project, profile);
  expect(plan.frames).toBe(2);
  expect(plan.audioSamples).toBe(3200);
  expect(plan.contentAudioSamples).toBe(2000);
  const layer = visualPlanAt(plan.project, rational(1, 30))[0]!;
  expect(layer.kind).toBe('video');
  if (layer.kind !== 'video') throw new Error('Video fixture returned a static layer.');
  expect(layer.time).toEqual(rational(1, 30));
  expect(visualPlanAt(plan.project, rational(1, 24))).toEqual([]);
  sequenceOf(project).clips[0]!.transform.opacity = 0;
  expect(sequenceOf(plan.project).clips[0]!.transform.opacity).toBe(1);
});
it('blocks empty, mismatched, malformed, and unsupported configurations before output creation', () => {
  expect(() => planExport(createProject('p', 's', '2026-10-11T00:00:00.000Z'), profile)).toThrow(
    'Add media',
  );
  expect(() => planExport(fixture(), { ...profile, width: 720, height: 1280 })).toThrow('aspect');
  expect(() => planExport(fixture(), { ...profile, bitrate: 1 })).toThrow('configuration');
  const project = fixture();
  sequenceOf(project).clips[0]!.streamId = 'missing';
  expect(() => planExport(project, profile)).toThrow();
});
