export async function qualifyM6RasterSources(file: File, width: number, height: number) {
  const worker = new Worker(new URL('./m6-raster-reference.worker.ts', import.meta.url), {
    type: 'module',
  });
  try {
    return await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('Source raster reference timeout')), 60000);
      worker.onmessage = ({ data }) => {
        clearTimeout(timer);
        resolve(data);
      };
      worker.onerror = ({ message }) => {
        clearTimeout(timer);
        reject(new Error(message));
      };
      worker.postMessage({ id: 1, file, width, height });
    });
  } finally {
    worker.terminate();
  }
}
(
  globalThis as unknown as { qualifyM6RasterSources: typeof qualifyM6RasterSources }
).qualifyM6RasterSources = qualifyM6RasterSources;
