import { describe, expect, it } from 'vitest';
import { Blob as NodeBlob } from 'node:buffer';
import { createHash } from 'node:crypto';
import { hashMedia, IMPORT_LIMITS } from '@clipcraft/media-engine';
describe('streamed asset identity', () => {
  it('matches independent SHA-256 across chunk boundaries without a whole-file read', async () => {
    const bytes = new Uint8Array(IMPORT_LIMITS.chunkBytes * 3 + 31);
    for (let i = 0; i < bytes.length; i++) bytes[i] = i % 251;
    const native = new NodeBlob([bytes]);
    let largestRead = 0;
    const blob = {
      size: native.size,
      arrayBuffer: () => {
        throw new Error('Whole-file read');
      },
      slice: (start: number, end: number) => {
        largestRead = Math.max(largestRead, end - start);
        return native.slice(start, end);
      },
    } as unknown as Blob;
    const progress: number[] = [];
    expect(await hashMedia(blob, (value) => progress.push(value.completedBytes))).toBe(
      createHash('sha256').update(bytes).digest('hex'),
    );
    expect(largestRead).toBe(IMPORT_LIMITS.chunkBytes);
    expect(progress).toEqual([1048576, 2097152, 3145728, bytes.length]);
  });
  it('cancels between chunks and releases hashing state without reading the remainder', async () => {
    const controller = new AbortController();
    const blob = new NodeBlob([new Uint8Array(IMPORT_LIMITS.chunkBytes * 2)]) as unknown as Blob;
    let completed = 0;
    await expect(
      hashMedia(
        blob,
        (value) => {
          completed = value.completedBytes;
          controller.abort();
        },
        'hashing',
        controller.signal,
      ),
    ).rejects.toMatchObject({ name: 'AbortError' });
    expect(completed).toBe(IMPORT_LIMITS.chunkBytes);
  });
});
