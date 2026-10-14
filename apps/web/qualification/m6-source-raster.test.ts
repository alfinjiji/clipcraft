import { describe, expect, it } from 'vitest';
import { createProject, sequenceOf, defaultTransform } from '@clipcraft/project-schema';
import { sourceRasterBound } from './m6-source-raster';

describe('geometry-aware preview source detail', () => {
  const seq = sequenceOf(createProject('source-grid', 'seq', '2026-10-13T00:00:00.000Z'));
  seq.width = 1920;
  seq.height = 1080;
  it('selects matching-aspect output directly while preserving landscape and portrait', () => {
    expect(sourceRasterBound(1920, 1080, seq, [defaultTransform()], 427, 240)).toMatchObject({
      axis: 427,
      width: 427,
      height: 240,
      limited: false,
    });
    expect(
      sourceRasterBound(
        1080,
        1920,
        { ...seq, width: 1080, height: 1920 },
        [defaultTransform()],
        240,
        427,
      ),
    ).toMatchObject({ axis: 427, width: 240, height: 427 });
    expect(sourceRasterBound(1920, 1080, seq, [defaultTransform()], 960, 540).axis).toBe(960);
  });
  it('retains adequate density for crop/zoom and reports the existing cap', () => {
    const zoom = { ...defaultTransform(), scaleX: 2, scaleY: 2 };
    expect(sourceRasterBound(1920, 1080, seq, [zoom], 427, 240)).toMatchObject({
      axis: 854,
      limited: false,
    });
    const crop = {
      ...defaultTransform(),
      fit: 'cover' as const,
      crop: { left: 0.25, right: 0.25, top: 0, bottom: 0 },
      rotation: Math.PI / 4,
    };
    expect(sourceRasterBound(1920, 1080, seq, [crop], 427, 240).axis).toBe(854);
    expect(
      sourceRasterBound(1920, 1080, seq, [{ ...zoom, scaleX: 4, scaleY: 4 }], 427, 240),
    ).toMatchObject({ axis: 960, limited: true });
  });
  it('handles differing aspect ratios and never enlarges a native source', () => {
    const square = sourceRasterBound(1080, 1080, seq, [defaultTransform()], 427, 240);
    expect(square).toMatchObject({ axis: 240, width: 240, height: 240 });
    expect(sourceRasterBound(320, 180, seq, [defaultTransform()], 960, 540)).toMatchObject({
      axis: 320,
      limited: true,
    });
  });
  it('rejects impossible geometry before requesting decoded frames', () => {
    expect(() => sourceRasterBound(1920, 1080, seq, [], 427, 240)).toThrow();
    expect(() =>
      sourceRasterBound(
        1920,
        1080,
        seq,
        [{ ...defaultTransform(), crop: { left: 0.5, right: 0.5, top: 0, bottom: 0 } }],
        427,
        240,
      ),
    ).toThrow();
    expect(() =>
      sourceRasterBound(1920, 1080, seq, [{ ...defaultTransform(), scaleX: NaN }], 427, 240),
    ).toThrow();
  });
});
