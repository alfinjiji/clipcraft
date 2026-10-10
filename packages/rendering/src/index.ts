import type { Availability } from '@clipcraft/editor-core';

export interface TransportPort {
  readonly playback: Availability;
  readonly export: Availability;
}
/** Export remains unavailable until M4. Playback availability is checked per real project/browser. */
export const foundationTransport: TransportPort = {
  playback: {
    available: true,
  },
  export: { available: false, reason: 'Video export is not implemented yet.' },
};
export * from './evaluator';
export * from './playback';
