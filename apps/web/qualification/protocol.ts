export interface DecodeReport {
  readonly mime: string;
  readonly codec: string;
  readonly width: number;
  readonly height: number;
  readonly durationSeconds: number;
  readonly frameTimestampSeconds: number;
  readonly decoderSupported: boolean;
  readonly frameClosed: boolean;
  readonly inputDisposed: boolean;
}
export type DecodeResponse =
  | { readonly ok: true; readonly report: DecodeReport; readonly bitmap: ImageBitmap }
  | { readonly ok: false; readonly error: string };
