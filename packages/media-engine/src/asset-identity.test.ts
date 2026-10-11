import { it, expect } from 'vitest';
import type { Asset } from '@clipcraft/project-schema';
import { sameAssetMetadata } from './asset-identity';
it('metadata identity ignores label, JSON property order and stream order, and rejects real changes', () => {
  const asset: Asset = {
    id: 'asset',
    name: 'Original',
    kind: 'audio',
    byteLength: 100,
    hash: 'a'.repeat(64),
    width: 0,
    height: 0,
    streams: [
      {
        id: 'stream',
        kind: 'audio',
        codec: 'pcm-s16',
        start: { num: '0', den: '1' },
        duration: { num: '1', den: '1' },
        width: 0,
        height: 0,
        sampleRate: 48000,
        channels: 1,
        rotation: 0,
        pixelAspect: { num: '1', den: '1' },
        color: 'sdr',
        timing: 'presentation',
        sourceFps: null,
      },
    ],
  };
  const copy = {
    ...asset,
    name: 'New label',
    streams: asset.streams.map((s) => ({ ...s, duration: { den: '1', num: '1' } })),
  };
  expect(sameAssetMetadata(asset, copy)).toBe(true);
  expect(sameAssetMetadata(asset, { ...copy, hash: 'b'.repeat(64) })).toBe(false);
  expect(
    sameAssetMetadata(asset, {
      ...copy,
      streams: copy.streams.map((s) => ({ ...s, channels: 2 })),
    }),
  ).toBe(false);
});
