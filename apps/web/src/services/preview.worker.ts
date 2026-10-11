import { MediaDecoder } from '@clipcraft/media-engine';
import type { DecodeRequest, DecodeReply } from '@clipcraft/media-engine';
const decoder = new MediaDecoder();
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<DecodeRequest>) => void) | null;
  postMessage(reply: DecodeReply, transfer?: Transferable[]): void;
};
let queue = Promise.resolve(),
  queued = 0;
scope.onmessage = ({ data: request }) => {
  if (
    request?.version !== 1 ||
    !Number.isSafeInteger(request.id) ||
    !Number.isSafeInteger(request.generation) ||
    !Number.isSafeInteger(request.revision) ||
    !['video', 'audio'].includes(request.kind) ||
    !(request.blob instanceof Blob) ||
    !request.asset?.streams?.some((s) => s.id === request.stream?.id)
  )
    return;
  const base = {
    version: 1 as const,
    id: request.id,
    generation: request.generation,
    revision: request.revision,
  };
  if (queued >= 8) {
    scope.postMessage({
      ...base,
      ok: false,
      error: 'Preview request queue exceeded its bound. Pause and retry.',
    });
    return;
  }
  queued++;
  queue = queue.then(async () => {
    try {
      if (request.kind === 'video') {
        const image = await decoder.video(
          request.asset,
          request.stream,
          request.blob,
          request.time,
        );
        try {
          scope.postMessage(
            { ...base, ok: true, kind: 'video', image, stats: { ...decoder.stats } },
            [image.bitmap],
          );
        } catch (e) {
          image.bitmap.close();
          throw e;
        }
      } else {
        const blocks = await decoder.audio(
          request.asset,
          request.stream,
          request.blob,
          request.start,
          request.end,
        );
        scope.postMessage(
          { ...base, ok: true, kind: 'audio', blocks, stats: { ...decoder.stats } },
          blocks.flatMap((b) => b.planes.map((p) => p.buffer as ArrayBuffer)),
        );
      }
    } catch (e) {
      scope.postMessage({
        ...base,
        ok: false,
        error: e instanceof Error ? e.message : 'Decode failed.',
      });
    } finally {
      queued--;
    }
  });
};
