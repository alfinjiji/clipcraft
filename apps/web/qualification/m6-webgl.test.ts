import { describe, expect, it } from 'vitest';
import { gpuLedger, gpuColor } from './m6-webgl-renderer';
import { referenceEndpoint, referenceScene } from './m6-webgl-reference';
describe('M6 WebGL qualification resource and analytical references', () => {
  for (const [width, height] of [
    [1280, 720],
    [720, 1280],
    [1920, 1080],
    [1080, 1920],
  ])
    it(`accounts for FP32 halos and all canonical scratch at ${width}x${height}`, () => {
      const ledger = gpuLedger(width!, height!);
      expect(ledger.scratchBytes).toBe((width! + 24) * (height! + 24) * 32 + width! * height! * 12);
      expect(ledger.scratchBytes).toBeLessThanOrEqual(96 * 1024 ** 2);
      expect(ledger.uploadedInputBytes).toBe(width! * height! * 4);
    });
  it('rejects invalid or unqualified geometry before resource allocation', () => {
    for (const [w, h] of [
      [0, 1080],
      [-1, 720],
      [1280.5, 720],
      [3840, 2160],
      [1920, 1920],
      [NaN, 720],
    ])
      expect(() => gpuLedger(w!, h!)).toThrow();
  });
  it('keeps known adjustment values and alpha in the independent CPU oracle', () => {
    const result = referenceEndpoint(
      new Uint8ClampedArray([0, 0, 0, 128, 100, 100, 100, 64, 255, 255, 255, 255]),
      3,
      1,
      gpuColor,
    );
    expect([...result]).toEqual([0, 0, 0, 128, 108, 108, 108, 64, 255, 255, 255, 255]);
  });
  it('distinguishes analytical linear and smooth dissolve over an opaque background', () => {
    const a = new Uint8ClampedArray([255, 0, 0, 255]),
      b = new Uint8ClampedArray([0, 0, 255, 255]);
    expect([...referenceScene(a, b, 0.25, 'crossfade', 1, 1, [0, 0, 0, 1])]).toEqual([
      191, 0, 64, 255,
    ]);
    expect([...referenceScene(a, b, 0.25, 'dissolve', 1, 1, [0, 0, 0, 1])]).toEqual([
      215, 0, 40, 255,
    ]);
    expect([
      ...referenceScene(
        new Uint8ClampedArray([255, 0, 0, 0]),
        null,
        0,
        'crossfade',
        1,
        1,
        [0, 0, 1, 1],
      ),
    ]).toEqual([0, 0, 255, 255]);
  });
});
