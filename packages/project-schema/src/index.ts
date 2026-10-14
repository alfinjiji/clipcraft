/** Foundation identity only: not the versioned timeline document or a saved project. */
export interface ProjectReference {
  readonly id: string;
  readonly name: string;
}
export type ClipId = string;
export type AspectRatio = '16:9' | '9:16' | '1:1';

export function normalizeProjectName(value: string): string {
  return value.trim().slice(0, 120) || 'Untitled project';
}
export * from './time';
export * from './model';
export * from './validation';
export * from './captions';

export * from './effects';
