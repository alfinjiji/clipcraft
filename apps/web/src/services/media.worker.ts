import { inspectMedia, hashMedia, MediaImportFailure } from '@clipcraft/media-engine';
import type { ImportProgress } from '@clipcraft/media-engine';
const scope = self as unknown as {
  onmessage:
    | ((
        event: MessageEvent<{
          file: File;
          id: string;
          hashOnly?: boolean;
          videoOnly?: boolean;
          stage: 'hashing' | 'verifying';
        }>,
      ) => void)
    | null;
  postMessage: (result: unknown) => void;
};
scope.onmessage = (event) => {
  let lastStage: ImportProgress['stage'] | null = null,
    lastSent = 0;
  const progress = (value: ImportProgress) => {
    const now = performance.now();
    if (
      lastStage !== value.stage ||
      now - lastSent >= 100 ||
      value.completedBytes === value.totalBytes
    ) {
      lastStage = value.stage;
      lastSent = now;
      scope.postMessage({ progress: value });
    }
  };
  void (
    event.data.hashOnly
      ? hashMedia(event.data.file, progress, event.data.stage).then((hash) => ({ hash }))
      : inspectMedia(event.data.file, event.data.id, {
          videoOnly: !!event.data.videoOnly,
          progress,
        }).then((asset) => ({ asset }))
  )
    .then((result) => scope.postMessage({ ok: true, ...result }))
    .catch((error) =>
      scope.postMessage({
        ok: false,
        error: error instanceof Error ? error.message : 'Import failed.',
        kind: error instanceof MediaImportFailure ? error.kind : 'corrupt',
        videoOnlyAvailable: error instanceof MediaImportFailure && error.videoOnlyAvailable,
      }),
    );
};
