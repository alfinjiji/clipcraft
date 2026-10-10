import type { ProjectReference } from '@clipcraft/project-schema';

export type Availability =
  { readonly available: true } | { readonly available: false; readonly reason: string };
export interface CommandPort {
  readonly project: ProjectReference;
  readonly undo: Availability;
  readonly redo: Availability;
}
/** Capability contract only; timeline commands and history arrive in M2. */
export function createFoundationCommands(project: ProjectReference): CommandPort {
  return {
    project,
    undo: {
      available: false,
      reason: 'Undo becomes available when timeline editing is implemented.',
    },
    redo: {
      available: false,
      reason: 'Redo becomes available when timeline editing is implemented.',
    },
  };
}
