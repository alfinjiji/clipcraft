import type { Availability } from '@clipcraft/editor-core';

export interface TransportPort {
  readonly playback: Availability;
  readonly export: Availability;
}
/** Actual output profiles are probed per project/browser by the export worker. */
export const foundationTransport: TransportPort = {
  playback: {
    available: true,
  },
  export: { available: true },
};
export * from './evaluator';
export * from './playback';
export * from './export';
export * from './text';
export * from './static-visuals';

export * from './visual-plan';

export * from './effects/color';
export * from './effects/cpu';
export * from './effects/renderer';

export * from './source-raster';
