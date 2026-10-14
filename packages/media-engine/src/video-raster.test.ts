import { describe, expect, it } from 'vitest';
import { MediaDecoder, videoRasterDimensions } from './decoder';

describe('immutable native/preview video raster policy', () => {
  it('preserves existing 960 defaults, native export and bounded integer portrait/landscape grids', () => {
    expect(videoRasterDimensions(1920, 1080)).toEqual({ width: 960, height: 540 });
    expect(videoRasterDimensions(1080, 1920)).toEqual({ width: 540, height: 960 });
    expect(videoRasterDimensions(1920, 1080, 'preview', 427)).toEqual({ width: 427, height: 240 });
    expect(videoRasterDimensions(1080, 1920, 'preview', 427)).toEqual({ width: 240, height: 427 });
    expect(videoRasterDimensions(1920, 1080, 'original', 427)).toEqual({
      width: 1920,
      height: 1080,
    });
    expect(videoRasterDimensions(320, 180)).toEqual({ width: 320, height: 180 });
    expect(videoRasterDimensions(1001, 563, 'preview', 427)).toEqual({ width: 427, height: 240 });
  });
  it('rejects malformed/over-budget dimensions and bounds before native allocation', () => {
    for (const bound of [0, -1, 1.5, 961, Infinity, NaN]) {
      expect(() => new MediaDecoder('preview', bound)).toThrow();
      expect(() => new MediaDecoder('original', bound)).toThrow();
    }
    for (const [w, h] of [
      [0, 1080],
      [1920, -1],
      [1920.5, 1080],
      [NaN, 1080],
      [4096, 2160],
    ])
      expect(() => videoRasterDimensions(w!, h!)).toThrow();
    const decoder = new MediaDecoder('original', 427);
    expect(decoder.stats.inputs).toBe(0);
    decoder.dispose();
  });
  it('validates explicit cache budgets without changing default/original raster policy', () => {
    for (const budget of [0, 4 * 1024 ** 2 - 1, 64 * 1024 ** 2 + 1, NaN, Infinity, 1.5])
      expect(() => new MediaDecoder('original', 960, budget)).toThrow('budget');
    const decoder = new MediaDecoder('original', 960, 32 * 1024 ** 2);
    expect(decoder.stats.cachedVideoBytes).toBe(0);
    decoder.dispose();
  });
});
