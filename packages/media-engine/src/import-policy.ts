import { CustomSource } from 'mediabunny';
import { sha256 } from '@noble/hashes/sha2.js';

export const IMPORT_LIMITS = Object.freeze({
  fileBytes: 2 * 1024 ** 3,
  fallbackBytes: 10 * 1024 ** 2,
  chunkBytes: 1024 ** 2,
  inputCacheBytes: 8 * 1024 ** 2,
  readWindowBytes: 32 * 1024 ** 2,
  videoAxis: 3840,
  videoPixels: 3840 * 2160,
  durationSeconds: 86400,
});
export interface ImportProgress {
  stage: 'inspecting' | 'hashing' | 'writing' | 'verifying' | 'committing';
  completedBytes: number;
  totalBytes: number;
}
export type ProgressCallback = (progress: ImportProgress) => void;
export class MediaImportFailure extends Error {
  constructor(
    public readonly kind: 'container' | 'video' | 'audio' | 'resource' | 'corrupt',
    message: string,
    public readonly videoOnlyAvailable = false,
  ) {
    super(message);
    this.name = 'MediaImportFailure';
  }
}
export function checkFileSize(size: number) {
  if (!Number.isSafeInteger(size) || size <= 0 || size > IMPORT_LIMITS.fileBytes)
    throw new MediaImportFailure(
      'resource',
      'Choose a nonempty media file up to 2 GiB; larger files exceed this release’s tested I/O limit.',
    );
}
export function checkVideoSize(width: number, height: number) {
  if (
    width <= 0 ||
    height <= 0 ||
    width > IMPORT_LIMITS.videoAxis ||
    height > IMPORT_LIMITS.videoAxis ||
    width * height > IMPORT_LIMITS.videoPixels
  )
    throw new MediaImportFailure(
      'resource',
      `Video ${width}×${height} exceeds the 4K pixel budget (3840×2160, portrait allowed). Reduce resolution locally.`,
    );
}
/** Legacy PAL/NTSC SDR metadata must not be mistaken for HDR or wide gamut. */
export function checkVideoColor(
  color?: { primaries?: string | null; transfer?: string | null; matrix?: string | null } | null,
) {
  if (
    (color?.primaries && !['bt709', 'smpte170m', 'bt470bg'].includes(color.primaries)) ||
    (color?.transfer && !['bt709', 'smpte170m', 'iec61966-2-1'].includes(color.transfer)) ||
    (color?.matrix && !['bt709', 'smpte170m', 'bt470bg', 'rgb'].includes(color.matrix))
  )
    throw new MediaImportFailure(
      'video',
      'HDR/wide-gamut video is not supported yet. Convert locally to SDR before import.',
    );
}
export function checkCancelled(signal?: AbortSignal) {
  if (signal?.aborted) throw new DOMException('Media import cancelled.', 'AbortError');
}
/** Every physical read is ≤1 MiB; malformed giant packet/header requests fail before allocation. */
export function boundedSource(blob: Blob) {
  return new CustomSource({
    getSize: () => blob.size,
    maxCacheSize: IMPORT_LIMITS.inputCacheBytes,
    prefetchProfile: 'fileSystem',
    read: (start, end) => {
      if (end - start > IMPORT_LIMITS.readWindowBytes)
        throw new MediaImportFailure(
          'resource',
          'Container header or packet exceeds the 32 MiB read budget. Remux or reduce bitrate locally.',
        );
      let offset = start,
        cancelled = false;
      return new ReadableStream<Uint8Array>(
        {
          async pull(controller) {
            if (offset >= end) {
              controller.close();
              return;
            }
            const stop = Math.min(end, offset + IMPORT_LIMITS.chunkBytes);
            const bytes = new Uint8Array(await blob.slice(offset, stop).arrayBuffer());
            if (cancelled) return;
            offset = stop;
            controller.enqueue(bytes);
          },
          cancel() {
            cancelled = true;
          },
        },
        { highWaterMark: 0 },
      );
    },
  });
}
/** Runs in the import worker. No whole-file JS buffer or second decoder pass. */
export async function hashMedia(
  blob: Blob,
  progress: ProgressCallback = () => {},
  stage: 'hashing' | 'verifying' = 'hashing',
  signal?: AbortSignal,
): Promise<string> {
  checkFileSize(blob.size);
  const hash = sha256.create();
  try {
    for (let offset = 0; offset < blob.size; offset += IMPORT_LIMITS.chunkBytes) {
      checkCancelled(signal);
      const end = Math.min(blob.size, offset + IMPORT_LIMITS.chunkBytes);
      hash.update(new Uint8Array(await blob.slice(offset, end).arrayBuffer()));
      checkCancelled(signal);
      progress({ stage, completedBytes: end, totalBytes: blob.size });
    }
    return Array.from(hash.digest(), (b) => b.toString(16).padStart(2, '0')).join('');
  } finally {
    hash.destroy();
  }
}
