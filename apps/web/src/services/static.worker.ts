import { LocalRepository } from '@clipcraft/media-engine';
import type { FontSetPort } from '@clipcraft/media-engine';
import { StaticVisuals } from '@clipcraft/rendering';
import type { Project } from '@clipcraft/project-schema';
import { bundledFontUrls } from './font-assets';
export type StaticRequest = {
  id: number;
  generation: number;
  project?: Project;
  clipId: string;
  maxAxis: number;
};
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((event: MessageEvent<StaticRequest>) => void) | null;
  postMessage(value: unknown, transfer?: Transferable[]): void;
};
const repository = new LocalRepository();
let axis = 960,
  visuals = new StaticVisuals(bundledFontUrls, scope.fonts, (a) => repository.resolveAsset(a), 960);
let project: Project | null = null,
  queue = Promise.resolve(),
  pending = 0;
scope.onmessage = ({ data }) => {
  if (
    !Number.isSafeInteger(data?.id) ||
    !Number.isSafeInteger(data.generation) ||
    typeof data.clipId !== 'string' ||
    pending >= 8
  )
    return;
  pending++;
  queue = queue.then(async () => {
    try {
      if (!Number.isSafeInteger(data.maxAxis) || data.maxAxis < 1 || data.maxAxis > 960)
        throw new Error('Invalid static preview size.');
      if (data.maxAxis !== axis) {
        visuals.dispose();
        axis = data.maxAxis;
        visuals = new StaticVisuals(
          bundledFontUrls,
          scope.fonts,
          (a) => repository.resolveAsset(a),
          axis,
        );
      }
      if (data.project) {
        await visuals.prepare(data.project);
        project = data.project;
      }
      if (!project) throw new Error('Static project is not prepared.');
      const image = await visuals.visual(project, data.clipId);
      try {
        scope.postMessage(
          {
            id: data.id,
            generation: data.generation,
            ok: true,
            image,
            stats: { ...visuals.stats },
          },
          [image.bitmap],
        );
      } catch (error) {
        image.bitmap.close();
        throw error;
      }
    } catch (error) {
      visuals.dispose();
      project = null;
      scope.postMessage({
        id: data.id,
        generation: data.generation,
        ok: false,
        error: error instanceof Error ? error.message : 'Static render failed.',
      });
    } finally {
      pending--;
    }
  });
};
