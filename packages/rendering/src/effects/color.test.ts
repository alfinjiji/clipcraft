import { describe, expect, it } from 'vitest';
import { adjustPixels, neutralPixelSettings, weightedPairOver, checkPixelSettings } from './color';
import { COLOR_PRESETS } from '@clipcraft/project-schema';
import type { ColorPreset } from '@clipcraft/project-schema';
const q = (x: number) => Math.min(255, Math.max(0, Math.floor(x + 0.5)));
function scalar(
  pixel: number[],
  preset: ColorPreset,
  intensity: number,
  brightness: number,
  contrast: number,
  saturation: number,
) {
  const recipe = COLOR_PRESETS[preset],
    v = pixel
      .slice(0, 3)
      .map((c, i) =>
        q(((q(c + (255 * recipe.offset[i]!) / 10000) - 127.5) * recipe.contrast) / 10000 + 127.5),
      );
  const luminance = 0.2126 * v[0]! + 0.7152 * v[1]! + 0.0722 * v[2]!;
  const mix = v.map((c, i) =>
    q(
      (pixel[i]! * (100 - intensity)) / 100 +
        (q(luminance + ((c - luminance) * recipe.saturation) / 10000) * intensity) / 100,
    ),
  );
  const manual = mix.map((c) =>
    q((q(c + (brightness * 255) / 100) - 127.5) * (1 + contrast / 100) + 127.5),
  );
  const l = 0.2126 * manual[0]! + 0.7152 * manual[1]! + 0.0722 * manual[2]!;
  return [...manual.map((c) => q(l + ((c - l) * saturation) / 100)), pixel[3]!];
}
describe('canonical version-1 color and premultiplied transitions', () => {
  it('retains alpha and agrees with a stage-by-stage scalar oracle for all presets/intensities/extremes', () => {
    for (const preset of ['warm', 'cool', 'mono', 'vivid'] as const)
      for (const intensity of [0, 17, 50, 100])
        for (const [brightness, contrast, saturation] of [
          [0, 0, 100],
          [-100, 100, 0],
          [100, -100, 200],
          [13, -27, 153],
        ])
          for (const pixel of [
            [0, 255, 17, 0],
            [31, 180, 225, 73],
            [255, 0, 128, 255],
            [127, 128, 129, 128],
          ]) {
            const data = new Uint8ClampedArray(pixel);
            adjustPixels(data, {
              ...neutralPixelSettings,
              preset,
              intensity,
              brightness: brightness!,
              contrast: contrast!,
              saturation: saturation!,
            });
            expect([...data]).toEqual(
              scalar(pixel, preset, intensity, brightness!, contrast!, saturation!),
            );
          }
  });
  it('does not darken an opaque midpoint or leak the lower track', () => {
    const scene = new Uint8ClampedArray([0, 255, 0, 255]);
    weightedPairOver(
      new Uint8ClampedArray([255, 0, 0, 255]),
      new Uint8ClampedArray([0, 0, 255, 255]),
      scene,
      0.5,
      0.5,
      0,
    );
    expect([...scene]).toEqual([128, 0, 128, 255]);
  });
  it('blends unequal endpoint alpha/opacity once and reaches exact opaque black', () => {
    const a = new Uint8ClampedArray([210, 20, 30, 128]),
      b = new Uint8ClampedArray([10, 40, 230, 190]);
    const below = new Uint8ClampedArray([30, 80, 50, 255]);
    const aa = (128 / 255) * 0.73 * 0.63,
      ab = (190 / 255) * 0.41 * 0.37,
      ac = 1 - aa - ab;
    weightedPairOver(a, b, below, 0.63, 0.37, 0, 0.73, 0.41);
    expect([...below]).toEqual([
      q(210 * aa + 10 * ab + 30 * ac),
      q(20 * aa + 40 * ab + 80 * ac),
      q(30 * aa + 230 * ab + 50 * ac),
      255,
    ]);
    weightedPairOver(a, b, below, 0, 0, 1, 0.73, 0.41);
    expect([...below]).toEqual([0, 0, 0, 255]);
  });
  it('rejects malformed settings, unmatched buffers and invalid weights', () => {
    expect(() => checkPixelSettings({ ...neutralPixelSettings, intensity: 101 })).toThrow();
    expect(() => checkPixelSettings({ ...neutralPixelSettings, radius: 25 })).toThrow();
    expect(() =>
      weightedPairOver(
        new Uint8ClampedArray(4),
        new Uint8ClampedArray(8),
        new Uint8ClampedArray(4),
        0.5,
        0.5,
        0,
      ),
    ).toThrow();
    expect(() =>
      weightedPairOver(
        new Uint8ClampedArray(4),
        new Uint8ClampedArray(4),
        new Uint8ClampedArray(4),
        0.5,
        0.6,
        0,
      ),
    ).toThrow();
  });
});
