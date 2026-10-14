/** Diagnostics are installed only inside the isolated source worker, never editor/native workers. */
import { EncodedPacketSink, VideoSampleSink, VideoSample } from 'mediabunny';

export const decodeProfile = { packetMs: 0, iteratorMs: 0, rasterMs: 0, cloneMs: 0 };
export function installDecodeProfile() {
  const packet = EncodedPacketSink.prototype.getPacket;
  EncodedPacketSink.prototype.getPacket = async function (...args) {
    const started = performance.now();
    try {
      return await packet.apply(this, args);
    } finally {
      decodeProfile.packetMs += performance.now() - started;
    }
  };
  const samples = VideoSampleSink.prototype.samples;
  VideoSampleSink.prototype.samples = function (...args) {
    const iterator = samples.apply(this, args),
      next = iterator.next.bind(iterator);
    iterator.next = async (...params) => {
      const started = performance.now();
      try {
        return await next(...params);
      } finally {
        decodeProfile.iteratorMs += performance.now() - started;
      }
    };
    return iterator;
  };
  const draw = VideoSample.prototype.draw;
  type Context = OffscreenCanvasRenderingContext2D | CanvasRenderingContext2D;
  function timedDraw(
    this: VideoSample,
    context: Context,
    dx: number,
    dy: number,
    dw?: number,
    dh?: number,
  ): void;
  function timedDraw(
    this: VideoSample,
    context: Context,
    sx: number,
    sy: number,
    sw: number,
    sh: number,
    dx: number,
    dy: number,
    dw?: number,
    dh?: number,
  ): void;
  function timedDraw(
    this: VideoSample,
    context: Context,
    x: number,
    y: number,
    w?: number,
    h?: number,
    dx?: number,
    dy?: number,
    dw?: number,
    dh?: number,
  ) {
    const started = performance.now(),
      run = draw.bind(this);
    try {
      if (dx !== undefined && dy !== undefined) run(context, x, y, w!, h!, dx, dy, dw, dh);
      else run(context, x, y, w, h);
    } finally {
      decodeProfile.rasterMs += performance.now() - started;
    }
  }
  VideoSample.prototype.draw = timedDraw;
  const factory = globalThis.createImageBitmap.bind(globalThis);
  function bitmap(image: ImageBitmapSource, options?: ImageBitmapOptions): Promise<ImageBitmap>;
  function bitmap(
    image: ImageBitmapSource,
    sx: number,
    sy: number,
    sw: number,
    sh: number,
    options?: ImageBitmapOptions,
  ): Promise<ImageBitmap>;
  async function bitmap(
    image: ImageBitmapSource,
    second?: number | ImageBitmapOptions,
    sy?: number,
    sw?: number,
    sh?: number,
    options?: ImageBitmapOptions,
  ) {
    const started = performance.now();
    try {
      return await (typeof second === 'number'
        ? factory(image, second, sy!, sw!, sh!, options)
        : factory(image, second));
    } finally {
      decodeProfile.cloneMs += performance.now() - started;
    }
  }
  globalThis.createImageBitmap = bitmap;
}
