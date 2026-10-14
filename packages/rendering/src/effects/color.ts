import { COLOR_PRESETS } from '@clipcraft/project-schema';
import type { Clip, ColorPreset } from '@clipcraft/project-schema';
export interface PixelSettings {
  brightness: number;
  contrast: number;
  saturation: number;
  radius: number;
  preset: ColorPreset | null;
  intensity: number;
}
export const neutralPixelSettings: PixelSettings = {
  brightness: 0,
  contrast: 0,
  saturation: 100,
  radius: 0,
  preset: null,
  intensity: 0,
};
export function pixelSettings(clip: Clip): PixelSettings {
  const e = clip.visualEffects;
  if (!e) return { ...neutralPixelSettings };
  return {
    brightness: e.brightness?.enabled ? e.brightness.amount : 0,
    contrast: e.contrast?.enabled ? e.contrast.amount : 0,
    saturation: e.saturation?.enabled ? e.saturation.amount : 100,
    radius: e.blur?.enabled ? e.blur.amount : 0,
    preset: e.preset?.enabled ? e.preset.preset : null,
    intensity: e.preset?.enabled ? e.preset.intensity : 0,
  };
}
export const byte = (v: number) => Math.max(0, Math.min(255, Math.floor(v + 0.5)));
export function checkPixelSettings(s: PixelSettings) {
  const bounds: [number, number, number][] = [
    [s.brightness, -100, 100],
    [s.contrast, -100, 100],
    [s.saturation, 0, 200],
    [s.radius, 0, 24],
    [s.intensity, 0, 100],
  ];
  for (const [v, min, max] of bounds)
    if (!Number.isSafeInteger(v) || v < min || v > max)
      throw new Error('Invalid version-1 pixel settings.');
  if (s.preset !== null && !Object.hasOwn(COLOR_PRESETS, s.preset))
    throw new Error('Unknown color preset.');
}
export function adjustmentLookup(s: PixelSettings, table = new Uint8ClampedArray(256)) {
  for (let i = 0; i < 256; i++)
    table[i] = byte(
      (byte(i + (s.brightness * 255) / 100) - 127.5) * (1 + s.contrast / 100) + 127.5,
    );
  return table;
}
export function presetLookup(s: PixelSettings, table = new Uint8ClampedArray(768)) {
  if (s.preset === null) return table;
  const recipe = COLOR_PRESETS[s.preset];
  for (let channel = 0; channel < 3; channel++)
    for (let i = 0; i < 256; i++)
      table[channel * 256 + i] = byte(
        ((byte(i + (recipe.offset[channel]! * 255) / 10000) - 127.5) * recipe.contrast) / 10000 +
          127.5,
      );
  return table;
}
/** Version-1 order: preset with intensity, then brightness/contrast/saturation. Alpha is retained. */
export function adjustPixels(
  data: Uint8ClampedArray,
  s: PixelSettings,
  lookup?: Uint8ClampedArray,
  presetTable?: Uint8ClampedArray,
) {
  checkPixelSettings(s);
  if (data.length % 4) throw new Error('Malformed RGBA input.');
  const preset = s.preset !== null && s.intensity > 0 ? COLOR_PRESETS[s.preset] : null;
  if (!preset && s.brightness === 0 && s.contrast === 0 && s.saturation === 100) return;
  const table = lookup ?? adjustmentLookup(s),
    pt = preset ? (presetTable ?? presetLookup(s)) : null,
    strength = s.intensity / 100;
  for (let i = 0; i < data.length; i += 4) {
    let r = data[i]!,
      g = data[i + 1]!,
      b = data[i + 2]!;
    if (preset && pt) {
      const pr = pt[r]!,
        pg = pt[256 + g]!,
        pb = pt[512 + b]!,
        l = pr * 0.2126 + pg * 0.7152 + pb * 0.0722;
      r = byte(r * (1 - strength) + byte(l + ((pr - l) * preset.saturation) / 10000) * strength);
      g = byte(g * (1 - strength) + byte(l + ((pg - l) * preset.saturation) / 10000) * strength);
      b = byte(b * (1 - strength) + byte(l + ((pb - l) * preset.saturation) / 10000) * strength);
    }
    r = table[r]!;
    g = table[g]!;
    b = table[b]!;
    const l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    data[i] = byte(l + ((r - l) * s.saturation) / 100);
    data[i + 1] = byte(l + ((g - l) * s.saturation) / 100);
    data[i + 2] = byte(l + ((b - l) * s.saturation) / 100);
  }
}
/** Blend endpoints in premultiplied alpha, then place that one result over the lower scene. */
export function weightedPairOver(
  a: Uint8ClampedArray,
  b: Uint8ClampedArray,
  below: Uint8ClampedArray,
  firstWeight: number,
  secondWeight: number,
  blackWeight: number,
  firstOpacity = 1,
  secondOpacity = 1,
) {
  if (
    a.length !== b.length ||
    a.length !== below.length ||
    a.length % 4 ||
    ![firstWeight, secondWeight, blackWeight, firstOpacity, secondOpacity].every(
      (v) => Number.isFinite(v) && v >= 0 && v <= 1,
    ) ||
    Math.abs(firstWeight + secondWeight + blackWeight - 1) > 1e-12
  )
    throw new Error('Invalid premultiplied transition weights.');
  const opaque = blackWeight === 0 && firstOpacity === 1 && secondOpacity === 1;
  for (let i = 0; i < a.length; i += 4) {
    if (opaque && a[i + 3] === 255 && b[i + 3] === 255) {
      for (let c = 0; c < 3; c++)
        below[i + c] = byte(a[i + c]! * firstWeight + b[i + c]! * secondWeight);
      below[i + 3] = 255;
      continue;
    }
    const aa = (a[i + 3]! / 255) * firstOpacity * firstWeight,
      ab = (b[i + 3]! / 255) * secondOpacity * secondWeight,
      ac = (below[i + 3]! / 255) * Math.max(0, 1 - aa - ab - blackWeight),
      alpha = aa + ab + blackWeight + ac;
    for (let c = 0; c < 3; c++)
      below[i + c] = alpha
        ? byte((a[i + c]! * aa + b[i + c]! * ab + below[i + c]! * ac) / alpha)
        : 0;
    below[i + 3] = byte(alpha * 255);
  }
}
