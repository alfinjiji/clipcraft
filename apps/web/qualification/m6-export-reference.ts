import type { Project } from '@clipcraft/project-schema';
import type { DecoderStats } from '@clipcraft/media-engine';
import type { EffectRenderer, StaticVisuals } from '@clipcraft/rendering';
export interface M6ReferenceRequest {
  project: Project;
  frames: number[];
  width: number;
  height: number;
  samples: number;
}
export type M6ReferenceReply =
  | { ok: false; error: string }
  | {
      ok: true;
      frames: { frame: number; sha256: string; rgba: Uint8ClampedArray }[];
      pcm: Float32Array;
      renderer: ReturnType<EffectRenderer['diagnostics']>;
      decoder: DecoderStats;
      static: StaticVisuals['stats'];
    };
async function m6ExportReference(data: M6ReferenceRequest) {
  const worker = new Worker(new URL('./m6-export-reference.worker.ts', import.meta.url), {
    type: 'module',
  });
  try {
    return await new Promise<Extract<M6ReferenceReply, { ok: true }>>((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error('M6 full-grid reference timeout.')), 120000);
      worker.onmessage = ({ data }: MessageEvent<M6ReferenceReply>) => {
        clearTimeout(timer);
        if (data.ok) resolve(data);
        else reject(new Error(data.error));
      };
      worker.onerror = ({ message }) => {
        clearTimeout(timer);
        reject(new Error(message));
      };
      worker.postMessage(data);
    });
  } finally {
    worker.terminate();
  }
}
declare global {
  interface Window {
    clipcraftM6ExportReference: typeof m6ExportReference;
  }
}
window.clipcraftM6ExportReference = m6ExportReference;
