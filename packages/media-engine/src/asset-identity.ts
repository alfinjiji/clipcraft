import type { Asset, Stream } from '@clipcraft/project-schema';
const streamIdentity = (s: Stream) => [
  s.id,
  s.kind,
  s.codec,
  s.start.num,
  s.start.den,
  s.duration.num,
  s.duration.den,
  s.width,
  s.height,
  s.sampleRate,
  s.channels,
  s.rotation,
  s.pixelAspect.num,
  s.pixelAspect.den,
  s.color,
  s.timing,
  s.sourceFps?.num ?? null,
  s.sourceFps?.den ?? null,
];
/** Labels and JSON property/stream ordering never determine byte/metadata identity. */
export function sameAssetMetadata(a: Asset, b: Asset): boolean {
  try {
    const identity = (asset: Asset) => [
      asset.hash,
      asset.byteLength,
      asset.kind,
      asset.width,
      asset.height,
      asset.streams
        .slice()
        .sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0))
        .map(streamIdentity),
    ];
    return JSON.stringify(identity(a)) === JSON.stringify(identity(b));
  } catch {
    return false;
  }
}
