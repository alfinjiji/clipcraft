import { describe, expect, it } from 'vitest';
import {
  adaptiveGrid,
  adaptiveAdjust,
  adaptivePair,
  adaptivePairOver,
} from './m6-adaptive-renderer';
import { referenceScene, referenceEndpoint } from './m6-webgl-reference';
import { CooperativeTent } from './m6-cooperative-tent';
import { TentWorkspace } from './m6-cpu';
import { gpuColor } from './m6-webgl-renderer';

describe('adaptive software qualification contract', () => {
  it('keeps lookup adjustments exact across the range against the independent scalar oracle', () => {
    const source = new Uint8ClampedArray(256 * 4);
    for (let i = 0; i < 256; i++) source.set([i, 255 - i, (i * 37) % 256, (i * 13) % 256], i * 4);
    for (const brightness of [-100, -50, 0, 4, 50, 100])
      for (const contrast of [-100, -50, 0, 10, 100])
        for (const saturation of [0, 100, 120, 200]) {
          const settings = { brightness, contrast, saturation, radius: 0 },
            actual = source.slice();
          adaptiveAdjust(actual, settings);
          expect(actual).toEqual(referenceEndpoint(source, 256, 1, settings));
        }
  });
  it('keeps opaque fast paths identical to the qualified tent and analytical source-over', async () => {
    const w = 73,
      h = 67,
      source = new Uint8ClampedArray(w * h * 4);
    for (let i = 0; i < source.length; i += 4)
      source.set([(i * 11) % 256, (i * 7) % 256, (i * 17) % 256, 255], i);
    source.set([0, 0, 255, 0], 0);
    for (const radius of [1, 5, 24]) {
      const expected = source.slice(),
        actual = source.slice(),
        work = new CooperativeTent(w, h);
      new TentWorkspace(w, h).blur(expected, radius);
      try {
        await work.blur(actual, radius);
        expect(actual).toEqual(expected);
      } finally {
        work.dispose();
      }
    }
    const a = new Uint8ClampedArray([240, 20, 60, 255]),
      b = new Uint8ClampedArray([40, 120, 210, 255]);
    for (const kind of ['crossfade', 'dissolve'] as const)
      for (const p of [0, 0.13, 0.25, 0.5, 0.73, 1]) {
        const actual = new Uint8ClampedArray([30, 50, 80, 255]);
        adaptivePairOver(a, b, actual, p, kind);
        expect([...actual]).toEqual([
          ...referenceScene(a, b, p, kind, 1, 1, [30 / 255, 50 / 255, 80 / 255, 1]),
        ]);
      }
  });
  it('composites premultiplied pairs once without intermediate alpha quantization', () => {
    const a = new Uint8ClampedArray([255, 0, 0, 128, 10, 90, 230, 0]);
    const b = new Uint8ClampedArray([0, 0, 255, 190, 200, 100, 40, 210]);
    for (const kind of ['crossfade', 'dissolve'] as const)
      for (const progress of [0, 0.25, 0.5, 0.75, 1]) {
        const below = new Uint8ClampedArray([30, 50, 80, 255, 30, 50, 80, 255]);
        adaptivePairOver(a, b, below, progress, kind, 0.73, 0.41);
        const expected = referenceScene(a, b, progress, kind, 0.41, 0.73, [
          30 / 255,
          50 / 255,
          80 / 255,
          1,
        ]);
        expect(Math.max(...below.map((v, i) => Math.abs(v - expected[i]!)))).toBeLessThanOrEqual(1);
      }
  });
  it('derives disclosed grids without modifying canonical dimensions', () => {
    expect(adaptiveGrid(1920, 1080, 240)).toMatchObject({
      width: 427,
      height: 240,
      approximate: true,
    });
    expect(adaptiveGrid(1080, 1920, 360)).toMatchObject({
      width: 360,
      height: 640,
      approximate: true,
    });
    expect(adaptiveGrid(1280, 720, 540)).toMatchObject({
      width: 960,
      height: 540,
      approximate: true,
    });
    expect(adaptiveGrid(1920, 1080, 'full')).toEqual({
      width: 1920,
      height: 1080,
      scale: 1,
      approximate: false,
    });
    for (const [w, h] of [
      [0, 720],
      [1280.5, 720],
      [3840, 2160],
    ])
      expect(() => adaptiveGrid(w!, h!, 240)).toThrow();
    expect(() => adaptiveGrid(1280, 720, 120)).toThrow();
  });
  it('preserves analytical half-up adjustments and alpha', () => {
    const a = new Uint8ClampedArray([0, 0, 0, 128, 100, 100, 100, 64, 255, 255, 255, 255]);
    adaptiveAdjust(a, gpuColor);
    expect([...a]).toEqual([0, 0, 0, 128, 108, 108, 108, 64, 255, 255, 255, 255]);
    const b = new Uint8ClampedArray([0, 0, 0, 128]);
    adaptiveAdjust(b, { brightness: 50, contrast: 0, saturation: 100, radius: 0 });
    expect([...b]).toEqual([128, 128, 128, 128]);
    expect(() => adaptiveAdjust(b, { ...gpuColor, saturation: 201 })).toThrow();
  });
  it('evaluates exact pair curves and unequal endpoint alpha', () => {
    const a = new Uint8ClampedArray([255, 0, 0, 255]),
      b = new Uint8ClampedArray([0, 0, 255, 255]);
    adaptivePair(a, b, 0.25, 'dissolve');
    expect([...a]).toEqual([215, 0, 40, 255]);
    const c = new Uint8ClampedArray([255, 0, 0, 255]);
    adaptivePair(c, b, 0.5, 'crossfade', 1, 0);
    expect([...c]).toEqual([255, 0, 0, 128]);
    expect(() => adaptivePair(c, b, NaN, 'crossfade')).toThrow();
  });
  for (const radius of [1, 5, 8, 12, 18, 24])
    it(`keeps the independently qualified tent output exact while scheduling radius ${radius}`, async () => {
      const w = 13,
        h = 9,
        a = new Uint8ClampedArray(w * h * 4);
      for (let i = 0; i < a.length; i++) a[i] = (i * 137 + i * i) % 256;
      a.set([0, 0, 255, 0], 0);
      const expected = a.slice();
      new TentWorkspace(w, h).blur(expected, radius);
      const work = new CooperativeTent(w, h);
      try {
        await work.blur(a, radius);
        expect(a).toEqual(expected);
      } finally {
        work.dispose();
      }
      expect(work.stats.portsClosed).toBe(work.stats.portsOpened);
    });
  it('rejects cancellation and invalid allocation before output', async () => {
    expect(() => new CooperativeTent(0, 720)).toThrow();
    const work = new CooperativeTent(640, 360),
      a = new Uint8ClampedArray(640 * 360 * 4).fill(127);
    let current = true;
    const timer = setTimeout(() => {
      current = false;
    }, 0);
    try {
      await expect(work.blur(a, 24, () => current)).rejects.toThrow('cancelled');
    } finally {
      clearTimeout(timer);
      work.dispose();
    }
    expect(work.stats.portsClosed).toBe(2);
    await expect(work.blur(a, 24)).rejects.toThrow('disposed');
  });
});
