import type { Asset } from '@clipcraft/project-schema';
export function readMedia(file: File, id: string, signal: AbortSignal): Promise<Asset> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./media.worker.ts', import.meta.url), { type: 'module' });
    const timer = setTimeout(
      () => finish(new Error('Media inspection timed out after 30 seconds.')),
      30000,
    );
    const abort = () => finish(new Error('Media import cancelled.'));
    const cleanup = () => {
      clearTimeout(timer);
      worker.terminate();
      signal.removeEventListener('abort', abort);
    };
    function finish(error: Error) {
      cleanup();
      reject(error);
    }
    signal.addEventListener('abort', abort, { once: true });
    worker.onerror = () =>
      finish(new Error('Media worker failed. Try a supported MP4, WebM, WAV or MP3.'));
    worker.onmessage = (event: MessageEvent<{ ok: boolean; asset: Asset; error: string }>) => {
      cleanup();
      if (event.data.ok) resolve(event.data.asset);
      else reject(new Error(event.data.error));
    };
    if (signal.aborted) abort();
    else worker.postMessage({ file, id });
  });
}
