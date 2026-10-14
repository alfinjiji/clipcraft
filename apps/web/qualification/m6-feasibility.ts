/** Isolated, optimistic first-stage feasibility gate, not an editor implementation. */
type Reply = {
  id: number;
  error?: string;
  bitmap?: ImageBitmap;
  workerMs?: number;
  pixelMs?: number;
  rasterMs?: number;
  prepared?: unknown;
  released?: { opened: number; closed: number; held: number; decoder: unknown; static: unknown };
};
export async function measureM6Cpu(
  sources: { name: string; bytes: number[] }[],
  width: number,
  height: number,
  samples = 40,
) {
  if (!Number.isInteger(samples) || samples < 10 || samples > 120)
    throw new Error('Invalid sample count.');
  const worker = new Worker(new URL('./m6-feasibility.worker.ts', import.meta.url), {
    type: 'module',
  });
  let serial = 0,
    pending: {
      id: number;
      resolve: (value: Reply) => void;
      reject: (error: Error) => void;
    } | null = null;
  let outputsOpened = 0,
    outputsClosed = 0;
  worker.onmessage = ({ data }: MessageEvent<Reply>) => {
    const request = pending;
    if (!request || data.id !== request.id) {
      data.bitmap?.close();
      return;
    }
    pending = null;
    if (data.error) request.reject(new Error(data.error));
    else request.resolve(data);
  };
  worker.onerror = (event) => {
    pending?.reject(new Error(event.message));
    pending = null;
  };
  const request = (payload: object) => {
    if (pending) throw new Error('One active scene only.');
    return new Promise<Reply>((resolve, reject) => {
      const id = ++serial;
      pending = { id, resolve, reject };
      worker.postMessage({ ...payload, id });
    });
  };
  const files = sources.map(
    ({ name, bytes }) =>
      new File([new Uint8Array(bytes)], name, {
        type: name.endsWith('.png') ? 'image/png' : 'video/mp4',
      }),
  );
  const display = document.createElement('canvas');
  const scale = Math.min(1, 960 / Math.max(width, height));
  display.width = Math.round(width * scale);
  display.height = Math.round(height * scale);
  display.setAttribute('aria-label', 'M6 isolated feasibility presentation');
  document.body.append(display);
  const context = display.getContext('2d')!;
  const results = [];
  let lastTick = performance.now();
  const heartbeatDelays: number[] = [];
  const heartbeat = setInterval(() => {
    const now = performance.now();
    heartbeatDelays.push(Math.max(0, now - lastTick - 16));
    lastTick = now;
  }, 16);
  try {
    const prepareStarted = performance.now();
    const prepared = await request({ kind: 'prepare', width, height, files });
    const prepareMs = performance.now() - prepareStarted;
    for (const mode of ['neutral', 'color', 'blur', 'pair', 'layered']) {
      const times = [];
      for (let i = -5; i < samples; i++) {
        const start = performance.now();
        const reply = await request({ kind: 'frame', mode, readPixels: false });
        if (!reply.bitmap) throw new Error('No completed scene.');
        outputsOpened++;
        try {
          context.drawImage(reply.bitmap, 0, 0);
          if (i >= 0)
            times.push({
              totalMs: performance.now() - start,
              workerMs: reply.workerMs!,
              pixelMs: reply.pixelMs!,
              rasterMs: reply.rasterMs!,
            });
        } finally {
          reply.bitmap.close();
          outputsClosed++;
        }
      }
      results.push({ mode, times });
    }
    // Verify deterministic completed-scene bytes through the actual worker/bitmap boundary.
    const deterministic = [];
    for (let i = 0; i < 2; i++) {
      const reply = await request({ kind: 'frame', mode: 'pair', readPixels: false });
      outputsOpened++;
      try {
        context.drawImage(reply.bitmap!, 0, 0);
        const pixels = context.getImageData(0, 0, display.width, display.height).data;
        const digest = await crypto.subtle.digest('SHA-256', pixels);
        deterministic.push(
          Array.from(new Uint8Array(digest))
            .map((n) => n.toString(16).padStart(2, '0'))
            .join(''),
        );
      } finally {
        reply.bitmap!.close();
        outputsClosed++;
      }
    }
    if (deterministic[0] !== deterministic[1]) throw new Error('Non-deterministic worker pixels.');
    const released = await request({ kind: 'dispose' });
    if (released.released?.held !== 0 || outputsOpened !== outputsClosed)
      throw new Error('Owned bitmap leak.');
    return {
      width,
      height,
      samples,
      prepareMs,
      prepared: prepared.prepared,
      results,
      deterministic,
      heartbeatDelays,
      released: released.released,
      outputsOpened,
      outputsClosed,
    };
  } finally {
    clearInterval(heartbeat);
    worker.terminate();
    display.remove();
    display.width = 1;
    display.height = 1;
  }
}
(globalThis as unknown as { measureM6Cpu: typeof measureM6Cpu }).measureM6Cpu = measureM6Cpu;
