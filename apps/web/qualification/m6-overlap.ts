import type { ExportProfile } from '@clipcraft/media-engine';
import type { AdaptiveMode } from './m6-overlap.worker';
import { adaptiveGrid } from './m6-adaptive-renderer';
type Reply = {
  id: number;
  error?: string;
  probe?: unknown;
  prepared?: {
    capabilities: unknown;
    ledger: { scratchBytes: number; cacheBudget: number };
    inputBytes: number;
  };
  bitmap?: ImageBitmap;
  timing?: { submitMs: number; completedMs: number };
  encoded?: {
    file: Blob;
    referenceFrames: { frame: number; pixels: Uint8Array }[];
    validation: unknown;
    encoding: unknown;
    profile: ExportProfile;
  };
  released?: {
    sourceClonesOpened: number;
    sourceClonesClosed: number;
    renderer: Record<string, number | boolean>;
    decoder: unknown;
    static: unknown;
  };
  lossRejected?: boolean;
};
export async function measureM6Overlap(
  files: File[],
  width: number,
  height: number,
  tier: number | 'full',
  samples = 20,
  changing = false,
) {
  if (files.length !== 3 || !Number.isSafeInteger(samples) || samples < 10 || samples > 120)
    throw new Error('Invalid software qualification workload.');
  const worker = new Worker(new URL('./m6-overlap.worker.ts', import.meta.url), {
    type: 'module',
  });
  let serial = 0,
    outputsOpened = 0,
    outputsClosed = 0;
  const pending = new Map<
    number,
    {
      resolve: (reply: Reply) => void;
      reject: (error: Error) => void;
      timer: ReturnType<typeof setTimeout>;
    }
  >();
  worker.onmessage = ({ data }: MessageEvent<Reply>) => {
    const task = pending.get(data.id);
    if (!task) {
      data.bitmap?.close();
      return;
    }
    clearTimeout(task.timer);
    pending.delete(data.id);
    if (data.error) task.reject(new Error(data.error));
    else task.resolve(data);
  };
  worker.onerror = ({ message }) => {
    for (const task of pending.values()) {
      clearTimeout(task.timer);
      task.reject(new Error(message));
    }
    pending.clear();
  };
  const request = (payload: object) =>
    new Promise<Reply>((resolve, reject) => {
      const id = ++serial;
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error('software qualification request timed out.'));
      }, 60000);
      pending.set(id, { resolve, reject, timer });
      worker.postMessage({ ...payload, id });
    });
  const grid = adaptiveGrid(width, height, tier);
  const display = document.createElement('canvas'),
    scale = Math.min(1, 960 / Math.max(grid.width, grid.height));
  display.width = Math.round(grid.width * scale);
  display.height = Math.round(grid.height * scale);
  document.body.append(display);
  const context = display.getContext('2d')!;
  const pings: number[] = [],
    heartbeat: number[] = [];
  let pingPending = false,
    last = performance.now();
  const interval = setInterval(() => {
    const now = performance.now();
    heartbeat.push(Math.max(0, now - last - 16));
    last = now;
    if (pingPending) return;
    pingPending = true;
    const start = performance.now();
    void request({ kind: 'ping' })
      .then(
        () => pings.push(performance.now() - start),
        () => {},
      )
      .finally(() => {
        pingPending = false;
      });
  }, 16);
  try {
    const probe = await request({ kind: 'probe' });
    const started = performance.now(),
      prepared = await request({ kind: 'prepare', files, width, height, tier });
    const prepareMs = performance.now() - started;
    pings.length = 0;
    heartbeat.length = 0;
    const results = [];
    const modes: AdaptiveMode[] =
      tier === 'full'
        ? []
        : changing
          ? ['blurred-pair', 'layered']
          : ['neutral', 'color', 'blur', 'crossfade', 'dissolve', 'blurred-pair', 'layered'];
    for (const mode of modes) {
      const times = [];
      for (let i = -5; i < samples; i++) {
        const start = performance.now();
        const reply = await request({
          kind: 'frame',
          mode,
          progress: ((i + 5) % 5) / 4,
          sourceFrame: changing ? Math.max(0, i) : undefined,
          prefetchNext: changing && i >= 0,
        });
        if (!reply.bitmap || !reply.timing) throw new Error('Incomplete software scene.');
        outputsOpened++;
        try {
          context.drawImage(reply.bitmap, 0, 0);
          if (i >= 0) times.push({ ...reply.timing, totalMs: performance.now() - start });
        } finally {
          reply.bitmap.close();
          outputsClosed++;
        }
      }
      results.push({ mode, times });
      console.log(`M6 adaptive ${width}x${height} ${mode} measured`);
    }
    const deterministic = [];
    for (let i = 0; i < 2; i++) {
      const reply = await request({ kind: 'frame', mode: 'blurred-pair', progress: 0.5 });
      outputsOpened++;
      try {
        context.drawImage(reply.bitmap!, 0, 0);
        const digest = await crypto.subtle.digest(
          'SHA-256',
          context.getImageData(0, 0, display.width, display.height).data,
        );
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
    if (deterministic[0] !== deterministic[1])
      throw new Error('Non-deterministic software completed scene.');
    const pingTimes = [...pings],
      heartbeatTimes = [...heartbeat];
    const encodingPingStart = pings.length;
    const encoded = tier === 'full' ? await request({ kind: 'encode', mode: 'layered' }) : null;
    const encodingPings = pings.slice(encodingPingStart);
    const disposed = await request({ kind: 'dispose' });
    if (
      disposed.released?.sourceClonesOpened !== disposed.released?.sourceClonesClosed ||
      outputsOpened !== outputsClosed
    )
      throw new Error('Software source/presentation ownership failed.');
    if (
      !disposed.released?.renderer.disposed ||
      disposed.released.renderer.cacheBytes !== 0 ||
      disposed.released.renderer.cacheEntries !== 0
    )
      throw new Error('Software renderer/cache release failed.');
    return {
      width,
      height,
      grid,
      tier,
      changing,
      samples,
      probe: probe.probe,
      prepared: prepared.prepared,
      prepareMs,
      results,
      pings: pingTimes,
      encodingPings,
      heartbeat: heartbeatTimes,
      deterministic,
      encoded: encoded?.encoded,
      released: disposed.released,
      outputsOpened,
      outputsClosed,
    };
  } finally {
    clearInterval(interval);
    worker.terminate();
    for (const task of pending.values()) {
      clearTimeout(task.timer);
      task.reject(new Error('Qualification released.'));
    }
    pending.clear();
    display.remove();
    display.width = 1;
    display.height = 1;
  }
}
(globalThis as unknown as { measureM6Overlap: typeof measureM6Overlap }).measureM6Overlap =
  measureM6Overlap;
