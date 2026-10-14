import { describe, expect, it } from 'vitest';
import { CooperativeTent } from './tent';
describe('exact alpha support without changing the canonical grid or kernel', () => {
  it('agrees with an independent Float64 two-dimensional triangular convolution', async () => {
    const width = 17,
      height = 13,
      source = new Uint8ClampedArray(width * height * 4);
    for (let y = 2; y < 8; y++)
      for (let x = 3; x < 10; x++)
        source.set([x * 23, y * 31, (x + y) * 11, 11 + x * y * 3], (y * width + x) * 4);
    for (const radius of [1, 2, 5, 23, 24]) {
      const workspace = new CooperativeTent(width, height),
        actual = source.slice(),
        expected = source.slice();
      try {
        const bound = (await workspace.alphaBounds(source, () => true))!,
          left = Math.max(0, bound.x - radius),
          top = Math.max(0, bound.y - radius);
        await workspace.blur(actual, radius, () => true, {
          x: left,
          y: top,
          width: Math.min(width, bound.x + bound.width + radius) - left,
          height: Math.min(height, bound.y + bound.height + radius) - top,
        });
        const divisor = (radius + 1) ** 4;
        for (let y = 0; y < height; y++)
          for (let x = 0; x < width; x++) {
            const sums = [0, 0, 0, 0];
            for (let sy = Math.max(0, y - radius); sy <= Math.min(height - 1, y + radius); sy++)
              for (let sx = Math.max(0, x - radius); sx <= Math.min(width - 1, x + radius); sx++) {
                const i = (sy * width + sx) * 4,
                  weight =
                    ((radius + 1 - Math.abs(x - sx)) * (radius + 1 - Math.abs(y - sy))) / divisor,
                  alpha = source[i + 3]!;
                sums[3] = sums[3]! + alpha * weight;
                for (let c = 0; c < 3; c++)
                  sums[c] = sums[c]! + ((source[i + c]! * alpha) / 255) * weight;
              }
            const i = (y * width + x) * 4;
            for (let c = 0; c < 3; c++)
              expected[i + c] = sums[3]! > 0 ? Math.floor((sums[c]! * 255) / sums[3]! + 0.5) : 0;
            expected[i + 3] = Math.floor(sums[3]! + 0.5);
          }
        let maximum = 0;
        for (let i = 0; i < actual.length; i++)
          maximum = Math.max(maximum, Math.abs(actual[i]! - expected[i]!));
        expect(maximum).toBeLessThanOrEqual(1);
      } finally {
        workspace.dispose();
      }
    }
  });
  it('matches full-plane processing for sparse, edge, opaque and disjoint alpha at every radius', async () => {
    const width = 53,
      height = 47;
    for (const kind of ['center', 'edge', 'opaque', 'disjoint'] as const) {
      const source = new Uint8ClampedArray(width * height * 4);
      for (let y = 0; y < height; y++)
        for (let x = 0; x < width; x++) {
          const active =
            kind === 'opaque' ||
            (kind === 'center' && x >= 23 && x <= 27 && y >= 20 && y <= 24) ||
            (kind === 'edge' && x < 4 && y > 40) ||
            (kind === 'disjoint' && ((x < 5 && y < 5) || (x > 46 && y > 40)));
          if (active)
            source.set(
              [
                (x * 4) % 256,
                (y * 5) % 256,
                ((x + y) * 3) % 256,
                kind === 'opaque' ? 255 : 17 + ((x * y) % 239),
              ],
              (y * width + x) * 4,
            );
        }
      for (const radius of [1, 2, 5, 8, 23, 24]) {
        const full = new CooperativeTent(width, height),
          clipped = new CooperativeTent(width, height);
        try {
          const a = source.slice(),
            b = source.slice(),
            bound = (await clipped.alphaBounds(b, () => true))!;
          const x = Math.max(0, bound.x - radius),
            y = Math.max(0, bound.y - radius);
          await full.blur(a, radius);
          await clipped.blur(b, radius, () => true, {
            x,
            y,
            width: Math.min(width, bound.x + bound.width + radius) - x,
            height: Math.min(height, bound.y + bound.height + radius) - y,
          });
          let maximum = 0;
          for (let i = 0; i < a.length; i++) maximum = Math.max(maximum, Math.abs(a[i]! - b[i]!));
          expect(maximum).toBeLessThanOrEqual(1);
          expect(clipped.bytes).toBe(full.bytes);
        } finally {
          full.dispose();
          clipped.dispose();
        }
      }
    }
  });
  it('reports empty alpha, validates regions and cancels with both message ports released', async () => {
    const w = new CooperativeTent(32, 24),
      data = new Uint8ClampedArray(32 * 24 * 4);
    try {
      expect(await w.alphaBounds(data, () => true)).toBeNull();
      await expect(
        w.blur(data, 24, () => true, { x: -1, y: 0, width: 20, height: 20 }),
      ).rejects.toThrow('region');
      await expect(w.alphaBounds(data, () => false)).rejects.toThrow('cancelled');
    } finally {
      w.dispose();
    }
    expect(w.bytes).toBe(0);
    expect(w.stats.portsClosed).toBe(2);
  });
});
