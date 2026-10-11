export type Availability =
  { readonly available: true } | { readonly available: false; readonly reason: string };
export * from './timeline';
export * from './history';
