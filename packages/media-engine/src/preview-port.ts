import type { Asset, Stream, Rational, Project } from '@clipcraft/project-schema';
import type { DecodedImage, PcmBlock, DecoderStats } from './decoder';
export type EffectsPreviewQuality = 'auto' | 'quality' | 'performance' | 'full';
export interface EffectsPreviewState {
  quality: EffectsPreviewQuality;
  tier: 240 | 360 | 540 | 'full';
  measuring: boolean;
  grid: { width: number; height: number; approximate: boolean } | null;
  sourceLimited: boolean;
  measurements: { tier: 240 | 360 | 540; fps: number; passed: boolean }[];
  latest: unknown;
  released: unknown;
  outputs: {
    outputsOpened: number;
    staleOutputsClosed: number;
    contextsReleased: number;
    forcedReleases: number;
  };
  pending: number;
  workers: number;
}

export type DecodeRequest = {
  version: 1;
  id: number;
  generation: number;
  revision: number;
  asset: Asset;
  stream: Stream;
  blob: Blob;
} & ({ kind: 'video'; time: Rational } | { kind: 'audio'; start: Rational; end: Rational });
export type DecodeReply = { version: 1; id: number; generation: number; revision: number } & (
  | { ok: true; kind: 'video'; image: DecodedImage; stats: DecoderStats }
  | { ok: true; kind: 'audio'; blocks: PcmBlock[]; stats: DecoderStats }
  | { ok: false; error: string }
);
export interface PreviewMedia {
  /** Optional complete composition worker; returned image belongs to the caller. */
  renderVisual?(project: Project, time: Rational): Promise<DecodedImage>;
  useCompleteComposition?(): boolean;
  preparePlayback?(project: Project, frame: number): Promise<void>;
  staticVisual?(project: Project, clipId: string, maxAxis?: number): Promise<DecodedImage>;
  prepareStatic?(project: Project, maxAxis?: number): Promise<void>;
  video(asset: Asset, stream: Stream, time: Rational, revision: number): Promise<DecodedImage>;
  audio(
    asset: Asset,
    stream: Stream,
    start: Rational,
    end: Rational,
    revision: number,
  ): Promise<PcmBlock[]>;
  reset(): void;
  dispose(): void;
  diagnostics(): {
    workers: number;
    pending: number;
    generation: number;
    decoder: DecoderStats | null;
    static?: { cachedBytes: number; opened: number; closed: number; fontFaces: number } | null;
    effects?: EffectsPreviewState;
  };
}
