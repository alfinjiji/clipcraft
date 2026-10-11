import type { Project } from '@clipcraft/project-schema';
export function exportReference(
  project: Project,
  frames: number[],
  width: number,
  height: number,
  samples: number,
): Promise<{ frames: { frame: number; rgba: Uint8ClampedArray }[]; pcm: Float32Array }> {
  return new Promise((resolve, reject) => {
    const worker = new Worker(new URL('./export-reference.worker.ts', import.meta.url), {
      type: 'module',
    });
    const timer = setTimeout(() => {
      worker.terminate();
      reject(new Error('Reference timed out'));
    }, 60000);
    worker.onmessage = ({ data }) => {
      clearTimeout(timer);
      worker.terminate();
      if (data.ok) resolve(data);
      else reject(new Error(data.error));
    };
    worker.onerror = () => {
      clearTimeout(timer);
      worker.terminate();
      reject(new Error('Reference worker failed'));
    };
    worker.postMessage({ project, frames, width, height, samples });
  });
}
declare global {
  interface Window {
    clipcraftExportReference: typeof exportReference;
  }
}
window.clipcraftExportReference = exportReference;
