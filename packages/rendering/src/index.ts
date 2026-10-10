import type { Availability } from '@clipcraft/editor-core';

export interface TransportPort {
  readonly playback: Availability;
  readonly export: Availability;
}
/** No playback clock or export job is simulated by the foundation. */
export const foundationTransport: TransportPort = {
  playback: {
    available: false,
    reason: 'Playback requires imported media and the preview engine, which are not available yet.',
  },
  export: { available: false, reason: 'Video export is not implemented yet.' },
};
