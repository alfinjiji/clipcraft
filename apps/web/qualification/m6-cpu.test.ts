import { describe, expect, it } from 'vitest';
import { TentWorkspace, blend, color } from './m6-cpu';

// Independent direct two-dimensional tent convolution, not the production box passes.
function reference(source: Uint8ClampedArray, width: number, height: number, radius: number) {
  const result = new Uint8ClampedArray(source.length),
    divisor = (radius + 1) ** 4;
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) {
      const sums = [0, 0, 0, 0];
      for (let dy = -radius; dy <= radius; dy++)
        for (let dx = -radius; dx <= radius; dx++) {
          const sx = x + dx,
            sy = y + dy;
          if (sx < 0 || sx >= width || sy < 0 || sy >= height) continue;
          const i = (sy * width + sx) * 4,
            weight = (radius + 1 - Math.abs(dx)) * (radius + 1 - Math.abs(dy));
          const alpha = source[i + 3]!;
          for (let c = 0; c < 3; c++)
            sums[c] = sums[c]! + ((source[i + c]! * alpha) / 255) * weight;
          sums[3] = sums[3]! + alpha * weight;
        }
      const i = (y * width + x) * 4;
      for (let c = 0; c < 3; c++)
        result[i + c] = sums[3] ? Math.floor((sums[c]! * 255) / sums[3]! + 0.5) : 0;
      result[i + 3] = Math.floor(sums[3]! / divisor + 0.5);
    }
  return result;
}
describe('M6 qualification-only CPU feasibility prototype', () => {
  for (const radius of [1, 2, 3, 12, 23, 24])
    it(`matches independent premultiplied tent, including borders, radius ${radius}`, () => {
      const width = 13,
        height = 9,
        data = new Uint8ClampedArray(width * height * 4);
      for (let i = 0; i < data.length; i++) data[i] = (i * 137 + i * i) % 256;
      // Hidden blue must not bleed from transparent pixels.
      data.set([0, 0, 255, 0], 0);
      const expected = reference(data, width, height, radius);
      new TentWorkspace(width, height).blur(data, radius);
      expect(
        Math.max(...data.map((value, i) => Math.abs(value - expected[i]!))),
      ).toBeLessThanOrEqual(1);
    });
  it('keeps radius zero byte exact and rejects unsupported resources', () => {
    const data = new Uint8ClampedArray([10, 20, 30, 0]);
    new TentWorkspace(1, 1).blur(data, 0);
    expect([...data]).toEqual([10, 20, 30, 0]);
    expect(() => new TentWorkspace(3840, 2160)).toThrow();
    expect(() => new TentWorkspace(1, 1).blur(data, 25)).toThrow();
    // Two canonical canvases + one readback + one saved endpoint, plus halo workspace.
    for (const [width, height] of [
      [1920, 1080],
      [1080, 1920],
    ])
      expect(new TentWorkspace(width!, height!).bytes + width! * height! * 16).toBeLessThanOrEqual(
        96 * 1024 ** 2,
      );
  });
  it('blends premultiplied endpoints once without opaque midpoint darkening', () => {
    const opaque = new Uint8ClampedArray([255, 0, 0, 255]);
    blend(opaque, new Uint8ClampedArray([0, 0, 255, 255]), 0.5);
    expect([...opaque]).toEqual([128, 0, 128, 255]);
    const translucent = new Uint8ClampedArray([255, 0, 0, 128]);
    blend(translucent, new Uint8ClampedArray([0, 0, 255, 0]), 0.5);
    expect([...translucent]).toEqual([255, 0, 0, 64]);
  });
  it('matches the analytical adjustment stack and preserves alpha', () => {
    const data = new Uint8ClampedArray([0, 0, 0, 128, 255, 255, 255, 255, 100, 100, 100, 64]);
    color(data);
    expect([...data]).toEqual([0, 0, 0, 128, 255, 255, 255, 255, 108, 108, 108, 64]);
  });
});
