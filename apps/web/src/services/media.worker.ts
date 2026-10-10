import { inspectMedia } from '@clipcraft/media-engine';
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<{ file: File; id: string }>) => void) | null;
  postMessage: (result: unknown) => void;
};
scope.onmessage = (event) => {
  void inspectMedia(event.data.file, event.data.id)
    .then((asset) => scope.postMessage({ ok: true, asset }))
    .catch((error) =>
      scope.postMessage({
        ok: false,
        error: error instanceof Error ? error.message : 'Import failed.',
      }),
    );
};
