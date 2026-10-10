import type { Asset } from '@clipcraft/project-schema';
import { MediaImportFailure } from '@clipcraft/media-engine';
import type { ImportProgress, ProgressCallback } from '@clipcraft/media-engine';
interface Reply {
  ok?: boolean;
  asset?: Asset;
  hash?: string;
  error?: string;
  kind?: MediaImportFailure['kind'];
  videoOnlyAvailable?: boolean;
  progress?: ImportProgress;
}
function request(
  file: File,
  id: string,
  signal: AbortSignal,
  progress: ProgressCallback,
  videoOnly: boolean,
  hashOnly: boolean,
  stage: 'hashing' | 'verifying',
): Promise<Reply> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./media.worker.ts', import.meta.url), { type: 'module' });
    let timer: ReturnType<typeof setTimeout>,
      settled = false;
    const cleanup = () => {
      clearTimeout(timer);
      worker.terminate();
      signal.removeEventListener('abort', abort);
    };
    const finish = (error: Error) => {
      if (settled) return;
      settled = true;
      cleanup();
      reject(error);
    };
    const arm = () => {
      clearTimeout(timer);
      timer = setTimeout(
        () =>
          finish(
            new Error('Media worker made no progress for 60 seconds. Check the file and retry.'),
          ),
        60000,
      );
    };
    const abort = () => finish(new DOMException('Media import cancelled.', 'AbortError'));
    signal.addEventListener('abort', abort, { once: true });
    worker.onerror = () =>
      finish(new Error('Media worker failed. Check the original file and retry.'));
    worker.onmessage = (event: MessageEvent<Reply>) => {
      if (event.data.progress) {
        arm();
        progress(event.data.progress);
        return;
      }
      if (settled) return;
      settled = true;
      cleanup();
      if (event.data.ok) resolve(event.data);
      else
        reject(
          new MediaImportFailure(
            event.data.kind ?? 'corrupt',
            event.data.error ?? 'Import failed.',
            !!event.data.videoOnlyAvailable,
          ),
        );
    };
    arm();
    if (signal.aborted) abort();
    else worker.postMessage({ file, id, videoOnly, hashOnly, stage });
  });
}
export async function readMedia(
  file: File,
  id: string,
  signal: AbortSignal,
  progress: ProgressCallback = () => {},
  videoOnly = false,
): Promise<Asset> {
  const reply = await request(file, id, signal, progress, videoOnly, false, 'hashing');
  if (!reply.asset) throw new Error('Invalid media-worker asset response.');
  return reply.asset;
}
export async function verifyMediaHash(
  blob: Blob,
  signal: AbortSignal,
  progress: ProgressCallback,
): Promise<string> {
  const reply = await request(
    new File([blob], 'stored-media'),
    '',
    signal,
    progress,
    false,
    true,
    'verifying',
  );
  if (!reply.hash) throw new Error('Invalid media-worker hash response.');
  return reply.hash;
}
