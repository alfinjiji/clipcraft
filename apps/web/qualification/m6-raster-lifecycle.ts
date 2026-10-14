/** Actual worker/media checks, separate from timed capacity measurements. */
import { defaultTransform } from '@clipcraft/project-schema';
import { pixelDifference } from './m6-webgl-reference';

type Reply = {
  id: number;
  error?: string;
  bitmap?: ImageBitmap;
  operation?: string;
  released?: Record<string, unknown>;
};
function client() {
  const worker = new Worker(new URL('./m6-raster.worker.ts', import.meta.url), { type: 'module' });
  let serial = 0,
    progress: (() => void) | null = null;
  const pending = new Map<
    number,
    {
      resolve: (r: Reply) => void;
      reject: (e: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  worker.onmessage = ({ data }: MessageEvent<Reply>) => {
    if (data.operation) {
      progress?.();
      progress = null;
      return;
    }
    const task = pending.get(data.id);
    if (!task) {
      data.bitmap?.close();
      return;
    }
    clearTimeout(task.timer);
    pending.delete(data.id);
    task.resolve(data);
  };
  return {
    request: (payload: object) =>
      new Promise<Reply>((resolve, reject) => {
        const id = ++serial;
        const timer = setTimeout(() => {
          pending.delete(id);
          reject(new Error('Lifecycle worker timeout'));
        }, 60000);
        pending.set(id, { resolve, reject, timer });
        worker.postMessage({ ...payload, id });
      }),
    operationStarted: () =>
      new Promise<void>((resolve) => {
        progress = resolve;
      }),
    terminate: () => {
      worker.terminate();
      for (const task of pending.values()) {
        clearTimeout(task.timer);
        task.reject(new Error('Lifecycle disposed'));
      }
      pending.clear();
    },
  };
}
export async function qualifyM6RasterLifecycle(files: File[], width: number, height: number) {
  const result: {
    frames: { frame: number; maximum: number; mean: number }[];
    transforms: { kind: string; maximum: number; mean: number }[];
    releases: unknown[];
    previewCancelAckMs?: number;
    previewCancelled?: boolean;
    cancelAckMs?: number;
    cancelCompletionMs?: number;
    cancelled?: boolean;
    fullPingMs?: number[];
    error?: string;
    passed?: boolean;
  } = { frames: [], transforms: [], releases: [] };
  const parallel = client(),
    serial = client();
  const pixels = (reply: Reply) => {
    if (reply.error || !reply.bitmap) throw new Error(reply.error ?? 'Missing lifecycle bitmap');
    const canvas = new OffscreenCanvas(reply.bitmap.width, reply.bitmap.height),
      context = canvas.getContext('2d')!;
    try {
      context.drawImage(reply.bitmap, 0, 0);
      return new Uint8Array(context.getImageData(0, 0, canvas.width, canvas.height).data.buffer);
    } finally {
      reply.bitmap.close();
      canvas.width = 1;
      canvas.height = 1;
    }
  };
  try {
    const prepared = await Promise.allSettled([
      parallel.request({ kind: 'prepare', files, width, height, tier: 240 }),
      serial.request({ kind: 'prepare', files, width, height, tier: 240, overlap: false }),
    ]);
    for (const item of prepared)
      if (item.status === 'rejected' || item.value.error)
        throw new Error('Lifecycle prepare failed');
    for (const frame of [0, 1, 14, 2, 29]) {
      const payload = {
        kind: 'frame',
        mode: 'layered',
        progress: 0.37,
        sourceFrame: frame,
        prefetchNext: true,
      };
      const a = await parallel.request(payload),
        b = await serial.request(payload);
      const diff = pixelDifference(pixels(a), pixels(b));
      result.frames.push({ frame, ...diff });
      if (diff.maximum > 1) throw new Error('Prefetch/seek differs from exact serial frame');
    }
    const previewStarted = parallel.operationStarted();
    const preview = parallel.request({
      kind: 'frame',
      mode: 'layered',
      progress: 0.5,
      sourceFrame: 8,
      prefetchNext: true,
    });
    await Promise.race([
      previewStarted,
      preview.then((reply) => {
        throw new Error(reply.error ?? 'Preview ended before progress');
      }),
    ]);
    const previewCancelledAt = performance.now();
    await parallel.request({ kind: 'cancel' });
    result.previewCancelAckMs = performance.now() - previewCancelledAt;
    const previewCancelled = await preview;
    if (previewCancelled.bitmap) {
      previewCancelled.bitmap.close();
      throw new Error('Cancelled preview presented a frame');
    }
    result.previewCancelled = Boolean(
      previewCancelled.error?.includes('Stale') || previewCancelled.error?.includes('cancelled'),
    );
    result.releases.push(previewCancelled.released);
    if (!result.previewCancelled || result.previewCancelAckMs > 50)
      throw new Error('Preview cancellation failed its target');
    const afterPreviewCancel = await parallel.request({
      kind: 'prepare',
      files,
      width,
      height,
      tier: 240,
    });
    if (afterPreviewCancel.error) throw new Error(afterPreviewCancel.error);
    result.releases.push(
      (await parallel.request({ kind: 'dispose' })).released,
      (await serial.request({ kind: 'dispose' })).released,
    );
    const configurations = [
      { kind: 'zoom', transform: { ...defaultTransform(), scaleX: 2, scaleY: 2 } },
      {
        kind: 'crop-cover',
        transform: {
          ...defaultTransform(),
          fit: 'cover' as const,
          crop: { left: 0.25, right: 0.25, top: 0, bottom: 0 },
        },
      },
      {
        kind: 'rotate-alpha',
        transform: { ...defaultTransform(), rotation: Math.PI / 6, opacity: 0.73 },
      },
    ];
    for (const { kind, transform } of configurations) {
      const transforms = [transform, transform];
      const prepared = await Promise.allSettled([
        parallel.request({ kind: 'prepare', files, width, height, tier: 240, transforms }),
        serial.request({
          kind: 'prepare',
          files,
          width,
          height,
          tier: 240,
          transforms,
          overlap: false,
        }),
      ]);
      for (const r of prepared)
        if (r.status === 'rejected' || r.value.error)
          throw new Error('Transformed source prepare failed');
      const request = { kind: 'frame', mode: 'layered', progress: 0.37, sourceFrame: 14 };
      const diff = pixelDifference(
        pixels(await parallel.request(request)),
        pixels(await serial.request(request)),
      );
      result.transforms.push({ kind, ...diff });
      if (diff.maximum > 1) throw new Error('Transformed source differs between serial/parallel');
      result.releases.push(
        (await parallel.request({ kind: 'dispose' })).released,
        (await serial.request({ kind: 'dispose' })).released,
      );
    }
    const preparation = await parallel.request({
      kind: 'prepare',
      files,
      width,
      height,
      tier: 'full',
    });
    if (preparation.error) throw new Error(preparation.error);
    const started = parallel.operationStarted();
    const encoding = parallel.request({ kind: 'encode', mode: 'layered' });
    await Promise.race([
      started,
      encoding.then((reply) => {
        throw new Error(reply.error ?? 'Encoding ended before progress');
      }),
    ]);
    const cancelledAt = performance.now();
    await parallel.request({ kind: 'cancel' });
    result.cancelAckMs = performance.now() - cancelledAt;
    const cancelled = await encoding;
    result.cancelCompletionMs = performance.now() - cancelledAt;
    result.cancelled = Boolean(cancelled.error?.includes('cancelled'));
    result.releases.push(cancelled.released);
    if (!result.cancelled) throw new Error('Actual encoding did not cancel');
    if (result.cancelAckMs > 50)
      throw new Error('Cancel acknowledgement exceeds interaction target');
    // Reprepare the same composition worker after cancellation and verify it can render again.
    const reopened = await parallel.request({ kind: 'prepare', files, width, height, tier: 240 });
    if (reopened.error) throw new Error(reopened.error);
    pixels(
      await parallel.request({
        kind: 'frame',
        mode: 'layered',
        progress: 0.5,
        sourceFrame: 3,
        prefetchNext: true,
      }),
    );
    result.releases.push((await parallel.request({ kind: 'dispose' })).released);
    result.passed = true;
    return result;
  } catch (error) {
    result.passed = false;
    result.error = String(error);
    return result;
  } finally {
    parallel.terminate();
    serial.terminate();
  }
}
(
  globalThis as unknown as { qualifyM6RasterLifecycle: typeof qualifyM6RasterLifecycle }
).qualifyM6RasterLifecycle = qualifyM6RasterLifecycle;
