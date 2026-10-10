/** Byte resources belong to a future injected runtime adapter, never UI/project state. */
export interface AssetPort {
  readonly importAvailability: { readonly available: false; readonly reason: string };
}
export interface SaveState {
  readonly status: 'session-only';
  readonly explanation: string;
}
export const foundationAssets: AssetPort = {
  importAvailability: {
    available: false,
    reason: 'Media import is not available in this foundation release.',
  },
};
export const foundationSaveState: SaveState = {
  status: 'session-only',
  explanation: 'Not saved. Project persistence is not available yet; changes clear on reload.',
};
