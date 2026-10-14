import { EffectRenderer, effectGrid } from '@clipcraft/rendering';
import type { PreviewTier } from '@clipcraft/rendering';
import { validateProject, rational, compare, ZERO } from '@clipcraft/project-schema';
import type { Project, Rational } from '@clipcraft/project-schema';
import type { FontSetPort } from '@clipcraft/media-engine';
import { EffectMedia } from './effect-media';
export type EffectPreviewRequest = { version: 1; id: number; generation: number } & (
  | {
      kind: 'frame';
      projectId: string;
      revision: number;
      project?: Project;
      tier: PreviewTier | 'full';
      time: Rational;
      snapshotToken: number;
      files?: { assetId: string; blob: Blob }[];
    }
  | { kind: 'cancel' | 'dispose' }
);
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((e: MessageEvent<EffectPreviewRequest>) => void) | null;
  postMessage(data: unknown, transfer?: Transferable[]): void;
};
let renderer: EffectRenderer | null = null,
  media: EffectMedia | null = null,
  key = '',
  generation = 0,
  busy = false,
  queued: EffectPreviewRequest | null = null;
const stats = { produced: 0, transferred: 0, closed: 0 };
async function release() {
  renderer?.dispose();
  const r = renderer?.diagnostics() ?? null;
  renderer = null;
  key = '';
  let m: unknown;
  try {
    m = media ? await media.dispose() : null;
  } finally {
    media = null;
  }
  return { renderer: r, media: m, outputs: { ...stats } };
}
async function handle(data: EffectPreviewRequest) {
  const current = () => data.generation === generation;
  try {
    if (data.kind === 'dispose') {
      scope.postMessage({
        version: 1,
        id: data.id,
        generation: data.generation,
        released: await release(),
      });
      return;
    }
    if (data.kind !== 'frame') return;
    const started = performance.now(),
      time = rational(data.time.num, data.time.den);
    if (time.num !== data.time.num || time.den !== data.time.den || compare(time, ZERO) < 0)
      throw new Error('Invalid exact effect frame time.');
    if (
      !Number.isSafeInteger(data.snapshotToken) ||
      data.snapshotToken < 1 ||
      typeof data.projectId !== 'string' ||
      data.projectId.length > 128 ||
      !Number.isSafeInteger(data.revision) ||
      data.revision < 0 ||
      ![240, 360, 540, 'full'].includes(data.tier)
    )
      throw new Error('Invalid effect snapshot identity.');
    const nextKey = `${data.projectId}:${data.revision}:${data.snapshotToken}:${data.tier}`;
    if (nextKey !== key) {
      const project = validateProject(data.project),
        s = project.sequences[0]!;
      effectGrid(s.width, s.height, data.tier);
      if (project.id !== data.projectId || project.revision !== data.revision)
        throw new Error('Effect snapshot identity mismatch.');
      if (
        !Array.isArray(data.files) ||
        data.files.length > 1000 ||
        data.files.some((f) => !(f.blob instanceof Blob))
      )
        throw new Error('Invalid original-file bindings.');
      await release();
      if (!current()) throw new Error('Effect prepare cancelled.');
      renderer = new EffectRenderer(project, data.tier);
      media = new EffectMedia(
        renderer.project,
        data.tier,
        new Map(data.files.map((f) => [f.assetId, f.blob])),
        scope.fonts,
      );
      key = nextKey;
    }
    if (!renderer || !media || !current()) throw new Error('Effect composition cancelled.');
    const s = renderer.project.sequences[0]!,
      preparedAt = performance.now();
    const frame = await media.frame(time, current);
    const decodedAt = performance.now();
    try {
      await renderer.render(time, frame.source, current, frame.instructions);
      const renderedAt = performance.now();
      if (!current()) throw new Error('Effect composition cancelled.');
      const bitmap = await renderer.bitmap();
      stats.produced++;
      try {
        if (!current()) throw new Error('Stale completed effect frame.');
        scope.postMessage(
          {
            version: 1,
            id: data.id,
            generation: data.generation,
            preparedKey: key,
            image: {
              bitmap,
              width: bitmap.width,
              height: bitmap.height,
              timestamp: Number(time.num) / Number(time.den),
              duration: Number(s.fps.den) / Number(s.fps.num),
            },
            diagnostics: {
              timings: {
                prepareMs: preparedAt - started,
                decodeMs: decodedAt - preparedAt,
                renderMs: renderedAt - decodedAt,
                bitmapMs: performance.now() - renderedAt,
              },
              renderer: renderer.diagnostics(),
              media: media.diagnostics(),
              outputs: { ...stats, transferred: stats.transferred + 1 },
            },
          },
          [bitmap],
        );
        stats.transferred++;
      } catch (error) {
        bitmap.close();
        stats.closed++;
        throw error;
      }
    } finally {
      frame.release();
    }
  } catch (error) {
    media?.invalidate();
    scope.postMessage({
      version: 1,
      id: data.id,
      generation: data.generation,
      error: String(error),
    });
  }
}
async function drain(data: EffectPreviewRequest) {
  busy = true;
  try {
    let next: EffectPreviewRequest | null = data;
    while (next) {
      await handle(next);
      next = queued;
      queued = null;
    }
  } finally {
    busy = false;
  }
}
scope.onmessage = ({ data }) => {
  if (
    data?.version !== 1 ||
    !Number.isSafeInteger(data.id) ||
    !Number.isSafeInteger(data.generation) ||
    data.generation < 0
  )
    return;
  if (!['frame', 'cancel', 'dispose'].includes(data.kind)) return;
  if (data.generation < generation) {
    scope.postMessage({
      version: 1,
      id: data.id,
      generation: data.generation,
      error: 'Stale effect request.',
    });
    return;
  }
  generation = data.generation;
  if (data.kind === 'cancel') {
    media?.invalidate();
    queued = null;
    scope.postMessage({ version: 1, id: data.id, generation: data.generation, cancelled: true });
    return;
  }
  if (busy) {
    if (queued)
      scope.postMessage({
        version: 1,
        id: queued.id,
        generation: queued.generation,
        error: 'Superseded effect request.',
      });
    queued = data;
  } else void drain(data);
};
