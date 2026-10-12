import type { Asset } from '@clipcraft/project-schema';
import { hashMedia, MediaImportFailure } from './import-policy';
import type { ProgressCallback } from './import-policy';
export const IMAGE_LIMITS = { bytes: 32 * 1024 ** 2, axis: 8192, pixels: 16000000 } as const;
export function checkImageSize(width: number, height: number) {
  if (
    !Number.isSafeInteger(width) ||
    !Number.isSafeInteger(height) ||
    width < 1 ||
    height < 1 ||
    width > IMAGE_LIMITS.axis ||
    height > IMAGE_LIMITS.axis ||
    width * height > IMAGE_LIMITS.pixels
  )
    throw new MediaImportFailure(
      'resource',
      'Images support at most 8192 pixels per axis and 16 megapixels.',
    );
}
export function rasterMetadata(bytes: Uint8Array): {
  format: 'png' | 'jpeg';
  width: number;
  height: number;
} {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const tag = (start: number, length: number) =>
    String.fromCharCode(...bytes.subarray(start, start + length));
  if (bytes.length >= 33 && tag(1, 3) === 'PNG' && bytes[0] === 137 && tag(12, 4) === 'IHDR') {
    const width = view.getUint32(16),
      height = view.getUint32(20);
    checkImageSize(width, height);
    if (bytes[24] !== 8 || ![0, 2, 3, 4, 6].includes(bytes[25]!))
      throw new Error('Only 8-bit SDR PNG is supported.');
    let end = false;
    for (let offset = 8; offset + 12 <= bytes.length;) {
      const length = view.getUint32(offset),
        name = tag(offset + 4, 4);
      if (length > bytes.length - offset - 12) throw new Error('Truncated PNG chunk.');
      if (['acTL', 'fcTL', 'fdAT', 'iCCP', 'cICP'].includes(name))
        throw new Error('Animated/profile-tagged PNG is unqualified; use a static sRGB PNG.');
      if (name === 'gAMA' && (length !== 4 || view.getUint32(offset + 8) !== 45455))
        throw new Error('Non-sRGB PNG gamma is unqualified.');
      offset += length + 12;
      if (name === 'IEND') {
        end = length === 0 && offset === bytes.length;
        break;
      }
    }
    if (!end) throw new Error('Incomplete PNG.');
    return { format: 'png', width, height };
  }
  if (bytes[0] === 255 && bytes[1] === 216) {
    let width = 0,
      height = 0;
    for (let offset = 2; offset + 4 <= bytes.length;) {
      if (bytes[offset] !== 255) throw new Error('Invalid JPEG marker.');
      while (bytes[offset] === 255) offset++;
      const marker = bytes[offset++]!;
      if (marker === 217 || marker === 218) break;
      const length = view.getUint16(offset);
      if (length < 2 || offset + length > bytes.length) throw new Error('Truncated JPEG segment.');
      if (
        marker === 226 &&
        ['ICC_PROFILE', 'MPF'].some((prefix) => tag(offset + 2, prefix.length) === prefix)
      )
        throw new Error('ICC/MPO JPEG is unqualified; use a static sRGB JPEG.');
      if ([192, 193, 194].includes(marker)) {
        if (length < 8 || bytes[offset + 2] !== 8 || ![1, 3].includes(bytes[offset + 7]!))
          throw new Error('Only 8-bit grayscale/RGB JPEG is supported.');
        height = view.getUint16(offset + 3);
        width = view.getUint16(offset + 5);
        checkImageSize(width, height);
      }
      offset += length;
    }
    if (!width || !height || bytes.at(-2) !== 255 || bytes.at(-1) !== 217)
      throw new Error('Incomplete/unsupported JPEG.');
    return { format: 'jpeg', width, height };
  }
  throw new Error(
    'Choose a static PNG or JPEG; SVG, animated and other image formats are unsupported.',
  );
}
export async function inspectImage(
  file: File,
  id: string,
  progress?: ProgressCallback,
): Promise<Asset> {
  if (file.size < 1 || file.size > IMAGE_LIMITS.bytes)
    throw new MediaImportFailure('resource', 'Choose a nonempty PNG/JPEG up to 32 MiB.');
  progress?.({ stage: 'inspecting', completedBytes: 0, totalBytes: file.size });
  rasterMetadata(new Uint8Array(await file.arrayBuffer()));
  const bitmap = await createImageBitmap(file, { imageOrientation: 'from-image' });
  try {
    checkImageSize(bitmap.width, bitmap.height);
    return {
      id,
      name: file.name.slice(0, 1024) || 'Image',
      kind: 'image',
      hash: await hashMedia(file, progress),
      byteLength: file.size,
      streams: [],
      width: bitmap.width,
      height: bitmap.height,
    };
  } finally {
    bitmap.close();
  }
}
export async function decodeImage(asset: Asset, blob: Blob, maxAxis = 8192): Promise<ImageBitmap> {
  if (asset.kind !== 'image' || blob.size !== asset.byteLength || blob.size > IMAGE_LIMITS.bytes)
    throw new Error('Invalid image binding. Relink the original.');
  checkImageSize(asset.width, asset.height);
  rasterMetadata(new Uint8Array(await blob.arrayBuffer()));
  const scale = Math.min(1, maxAxis / Math.max(asset.width, asset.height));
  const bitmap = await createImageBitmap(blob, {
    imageOrientation: 'from-image',
    resizeWidth: Math.max(1, Math.round(asset.width * scale)),
    resizeHeight: Math.max(1, Math.round(asset.height * scale)),
    resizeQuality: 'high',
  });
  return bitmap;
}
