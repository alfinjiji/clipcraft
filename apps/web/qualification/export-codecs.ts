export function qualifyExportCodecs(): Promise<unknown> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./export-codecs.worker.ts', import.meta.url), {
      type: 'module',
    });
    const timer = setTimeout(() => {
      worker.terminate();
      reject(new Error('Encoder qualification timed out'));
    }, 180000);
    worker.onmessage = ({ data }) => {
      clearTimeout(timer);
      worker.terminate();
      resolve(data);
    };
    worker.onerror = () => {
      clearTimeout(timer);
      worker.terminate();
      reject(new Error('Encoder qualification worker failed'));
    };
    worker.postMessage({});
  });
}
