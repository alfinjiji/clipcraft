import { TentWorkspace } from './m6-cpu';
import type { GpuAdjustments } from './m6-webgl-renderer';
/** Independent Float64 scalar color evaluation, with the independently tested CPU tent oracle. */
export function referenceEndpoint(
  input: Uint8ClampedArray,
  width: number,
  height: number,
  settings: GpuAdjustments,
) {
  const data = input.slice();
  const byte = (value: number) => Math.max(0, Math.min(255, Math.floor(value + 0.5)));
  for (let i = 0; i < data.length; i += 4) {
    const rgb = [data[i]!, data[i + 1]!, data[i + 2]!]
      .map((v) => byte(v + (settings.brightness * 255) / 100))
      .map((v) => byte((v - 127.5) * (1 + settings.contrast / 100) + 127.5));
    const luminance = rgb[0]! * 0.2126 + rgb[1]! * 0.7152 + rgb[2]! * 0.0722;
    for (let c = 0; c < 3; c++)
      data[i + c] = byte(luminance + ((rgb[c]! - luminance) * settings.saturation) / 100);
  }
  if (settings.radius) new TentWorkspace(width, height).blur(data, settings.radius);
  return data;
}
export function referenceScene(
  first: Uint8ClampedArray,
  second: Uint8ClampedArray | null,
  progress: number,
  kind: 'crossfade' | 'dissolve',
  opacity: number,
  firstOpacity: number,
  background: [number, number, number, number],
) {
  const output = new Uint8Array(first.length);
  const weight = kind === 'dissolve' ? progress ** 2 * (3 - 2 * progress) : progress;
  for (let i = 0; i < first.length; i += 4) {
    const aa = (first[i + 3]! / 255) * firstOpacity * (second ? 1 - weight : 1);
    const ab = second ? (second[i + 3]! / 255) * opacity * weight : 0;
    for (let c = 0; c < 3; c++)
      output[i + c] = Math.floor(
        first[i + c]! * aa +
          (second ? second[i + c]! * ab : 0) +
          background[c]! * 255 * (1 - aa - ab) +
          0.5,
      );
    output[i + 3] = 255;
  }
  return output;
}
export function pixelDifference(actual: Uint8Array, expected: Uint8Array | Uint8ClampedArray) {
  if (actual.length !== expected.length) throw new Error('Reference size mismatch.');
  let sum = 0,
    maximum = 0;
  for (let i = 0; i < actual.length; i++) {
    const d = Math.abs(actual[i]! - expected[i]!);
    sum += d;
    maximum = Math.max(maximum, d);
  }
  return { mean: sum / actual.length, maximum };
}
