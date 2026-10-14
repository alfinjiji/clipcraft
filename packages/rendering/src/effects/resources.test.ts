import { describe, expect, it } from 'vitest';
import { createProject, sequenceOf, makeClip, validateProject } from '@clipcraft/project-schema';
import type { Asset } from '@clipcraft/project-schema';
import { compositionPlanAt } from '../visual-plan';
import { rational } from '@clipcraft/project-schema';
import { effectGrid } from './cpu';
import { effectInputReservation } from './renderer';
function images(count: number) {
  const p = createProject('inputs', 'sequence', '2026-10-14T00:00:00.000Z'),
    s = sequenceOf(p);
  const image: Asset = {
    id: 'owned',
    name: 'Owned 16MP image',
    kind: 'image',
    width: 4000,
    height: 4000,
    byteLength: 1,
    hash: 'a'.repeat(64),
    streams: [],
  };
  p.assets = [image];
  for (let i = 0; i < count; i++) {
    const id = `track-${i}`,
      clip = makeClip(`clip-${i}`, image, null, id, 0, 30, s.fps);
    s.tracks.push({
      id,
      name: id,
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: [clip.id],
    });
    s.trackOrder.push(id);
    s.clips.push(clip);
  }
  return validateProject(p);
}
describe('active input reservations before native allocation', () => {
  it('rejects three original 16MP inputs although each image and the layer count are supported', () => {
    const p = images(3),
      s = sequenceOf(p);
    expect(() =>
      effectInputReservation(
        p,
        compositionPlanAt(p, rational(0)),
        effectGrid(s.width, s.height, 'full'),
      ),
    ).toThrow('128 MiB');
    const two = images(2);
    expect(
      effectInputReservation(
        two,
        compositionPlanAt(two, rational(0)),
        effectGrid(s.width, s.height, 'full'),
      ),
    ).toBe(128000000);
  });
  it('reserves the explicitly bounded approximate raster and ignores inactive layers', () => {
    const p = images(4),
      s = sequenceOf(p),
      grid = effectGrid(s.width, s.height, 240);
    expect(effectInputReservation(p, compositionPlanAt(p, rational(0)), grid)).toBe(
      4 * 427 * 427 * 4,
    );
    for (const t of s.tracks) t.visible = false;
    expect(effectInputReservation(p, compositionPlanAt(p, rational(0)), grid)).toBe(0);
    expect(
      effectInputReservation(
        p,
        compositionPlanAt(p, rational(1)),
        effectGrid(s.width, s.height, 'full'),
      ),
    ).toBe(0);
  });
});
