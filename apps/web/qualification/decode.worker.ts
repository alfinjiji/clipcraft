import { Input, BlobSource, MP4, WEBM, VideoSampleSink } from 'mediabunny';
import type { VideoSample } from 'mediabunny';
import type { DecodeReport, DecodeResponse } from './protocol';

const scope = self as unknown as {
  onmessage: ((event: MessageEvent<{ file: File }>) => void) | null;
  postMessage: (message: DecodeResponse, transfer?: Transferable[]) => void;
};
scope.onmessage = (event) => {
  void decode(event.data.file);
};
async function decode(file: File) {
  let input: Input | undefined;
  let sample: VideoSample | null = null;
  let bitmap: ImageBitmap | undefined;
  try {
    if (!(file instanceof Blob) || file.size === 0 || file.size > 10 * 1024 * 1024)
      throw new Error('Choose a nonempty MP4/WebM file no larger than 10 MiB.');
    if (
      !globalThis.isSecureContext ||
      typeof VideoDecoder === 'undefined' ||
      typeof OffscreenCanvas === 'undefined'
    )
      throw new Error(
        'This exercise requires a secure context, WebCodecs VideoDecoder, and OffscreenCanvas.',
      );
    input = new Input({ source: new BlobSource(file), formats: [MP4, WEBM] });
    const track = await input.getPrimaryVideoTrack();
    if (!track) throw new Error('The file has no readable video track.');
    const [config, width, height, durationSeconds, firstTimestamp] = await Promise.all([
      track.getDecoderConfig(),
      track.getDisplayWidth(),
      track.getDisplayHeight(),
      track.computeDuration(),
      track.getFirstTimestamp(),
    ]);
    if (!config) throw new Error('The video codec could not be identified.');
    if (
      width <= 0 ||
      height <= 0 ||
      width > 1920 ||
      height > 1080 ||
      !Number.isFinite(durationSeconds) ||
      durationSeconds > 10
    )
      throw new Error('Use a short fixture (≤10 seconds, ≤1920×1080).');
    const support = await VideoDecoder.isConfigSupported(config);
    if (!support.supported || !(await track.canDecode()))
      throw new Error(`Decoder unavailable for ${config.codec} on this browser/device.`);
    sample = await new VideoSampleSink(track).getSample(firstTimestamp);
    if (!sample) throw new Error('No frame was decoded at the first presentation timestamp.');
    const canvas = new OffscreenCanvas(sample.displayWidth, sample.displayHeight);
    const context = canvas.getContext('2d');
    if (!context) throw new Error('Could not create a worker 2D canvas.');
    sample.draw(context, 0, 0);
    bitmap = canvas.transferToImageBitmap();
    const report: DecodeReport = {
      mime: await input.getMimeType(),
      codec: config.codec,
      width,
      height,
      durationSeconds,
      frameTimestampSeconds: sample.timestamp,
      decoderSupported: true,
      frameClosed: false,
      inputDisposed: false,
    };
    sample.close();
    sample = null;
    input.dispose();
    input = undefined;
    scope.postMessage(
      { ok: true, report: { ...report, frameClosed: true, inputDisposed: true }, bitmap },
      [bitmap],
    );
    bitmap = undefined; // ownership transferred to the page, which closes it after drawing
  } catch (error) {
    scope.postMessage({
      ok: false,
      error: error instanceof Error ? error.message : 'Unknown media qualification failure.',
    });
  } finally {
    sample?.close();
    input?.dispose();
    bitmap?.close();
  }
}
