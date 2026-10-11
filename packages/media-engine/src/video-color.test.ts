import { describe, expect, it } from 'vitest';
import { checkVideoColor, MediaImportFailure } from './import-policy';

describe('SDR color qualification', () => {
  it('accepts the PAL primaries / NTSC transfer and matrix found in a real portrait MP4', () => {
    expect(() =>
      checkVideoColor({ primaries: 'bt470bg', transfer: 'smpte170m', matrix: 'smpte170m' }),
    ).not.toThrow();
  });
  it('accepts a complete PAL SDR configuration and unspecified legacy metadata', () => {
    expect(() =>
      checkVideoColor({ primaries: 'bt470bg', transfer: 'bt709', matrix: 'bt470bg' }),
    ).not.toThrow();
    expect(() => checkVideoColor(null)).not.toThrow();
  });
  it.each([
    { primaries: 'bt2020', transfer: 'pq', matrix: 'bt2020-ncl' },
    { primaries: 'bt2020', transfer: 'hlg', matrix: 'bt2020-ncl' },
    { primaries: 'smpte432', transfer: 'iec61966-2-1', matrix: 'rgb' },
    { primaries: 'bt709', transfer: 'pq', matrix: 'bt709' },
  ])('rejects HDR or wide gamut as unsupported video, not corrupt media: %j', (color) => {
    try {
      checkVideoColor(color);
      expect.fail('Unsupported color configuration was accepted.');
    } catch (error) {
      expect(error).toBeInstanceOf(MediaImportFailure);
      expect((error as MediaImportFailure).kind).toBe('video');
      expect((error as Error).message).toContain('Convert locally to SDR');
    }
  });
});
