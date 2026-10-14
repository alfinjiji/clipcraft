/** Canonical bounded CPU pixel implementation shared by preview and original-quality export. */
import { CooperativeTent } from './tent';
import {
  adjustmentLookup,
  presetLookup,
  adjustPixels,
  weightedPairOver,
  checkPixelSettings,
} from './color';
import type { PixelSettings } from './color';
export function effectGrid(width: number, height: number, shortEdge: number | 'full') {
  if (
    !Number.isSafeInteger(width) ||
    !Number.isSafeInteger(height) ||
    width < 1 ||
    height < 1 ||
    width * height > 2073600 ||
    Math.max(width, height) > 1920 ||
    (shortEdge !== 'full' && ![240, 360, 540].includes(shortEdge))
  )
    throw new Error('Unqualified adaptive geometry or preview tier.');
  const scale = shortEdge === 'full' ? 1 : Math.min(1, shortEdge / Math.min(width, height));
  const w = Math.max(1, Math.round(width * scale)),
    h = Math.max(1, Math.round(height * scale));
  return { width: w, height: h, scale: Math.min(w / width, h / height), approximate: scale !== 1 };
}
export class EffectCpu {
  readonly canvas: OffscreenCanvas;
  readonly scale: number;
  readonly ledger: { scratchBytes: number; cacheBudget: number; width: number; height: number };
  readonly capabilities = { renderer: 'Shared TypeScript CPU + worker Canvas2D', offscreen: true };
  readonly stats = {
    cacheHits: 0,
    cacheMisses: 0,
    cacheEntries: 0,
    cacheBytes: 0,
    peakCacheBytes: 0,
    cacheEvictions: 0,
    disposed: false,
    portsOpened: 2,
    portsClosed: 0,
  };
  private workspace: CooperativeTent | null;
  private input: OffscreenCanvas | null = null;
  private current: ImageData | null = null;
  private saved: ImageData | null = null;
  private cache = new Map<string, ImageData>();
  private lookup = new Uint8ClampedArray(256);
  private lookupKey = '';
  private presetTable = new Uint8ClampedArray(768);
  private presetKey = '';
  constructor(
    readonly width: number,
    readonly height: number,
    projectWidth = width,
    projectHeight = height,
    private readonly responsive = false,
  ) {
    effectGrid(projectWidth, projectHeight, 'full');
    if (
      !Number.isSafeInteger(width) ||
      !Number.isSafeInteger(height) ||
      width < 1 ||
      height < 1 ||
      width > projectWidth ||
      height > projectHeight
    )
      throw new Error('Invalid render grid.');
    this.scale = Math.min(width / projectWidth, height / projectHeight);
    if (typeof OffscreenCanvas === 'undefined' || typeof MessageChannel === 'undefined')
      throw new Error('Effects require worker OffscreenCanvas and MessageChannel support.');
    const workBytes = width * height * 32 + 24 * Math.max(width, height) * 16 + width * 32;
    this.workspace = null;
    const cacheBudget = this.scale < 1 ? width * height * 16 : 0;
    this.ledger = {
      scratchBytes:
        workBytes +
        width * height * 16 +
        cacheBudget +
        1024 +
        (responsive ? width * Math.min(height, 32) * 4 : 0),
      cacheBudget,
      width,
      height,
    };
    if (this.ledger.scratchBytes > (this.scale < 1 ? 48 : 96) * 1024 ** 2)
      throw new Error('Software scratch budget exceeded.');
    this.canvas = new OffscreenCanvas(width, height);
    if (!this.canvas.getContext('2d', { willReadFrequently: true })) {
      this.canvas.width = 1;
      this.canvas.height = 1;
      throw new Error('Worker Canvas2D unavailable for visual effects.');
    }
    try {
      this.workspace = new CooperativeTent(width, height);
    } catch (error) {
      this.canvas.width = 1;
      this.canvas.height = 1;
      throw error;
    }
  }
  private check() {
    if (this.stats.disposed) throw new Error('Software renderer disposed.');
  }
  begin(background: [number, number, number, number]) {
    this.check();
    const c = this.canvas.getContext('2d')!;
    c.resetTransform();
    c.globalAlpha = 1;
    c.globalCompositeOperation = 'source-over';
    c.fillStyle = `rgba(${background[0] * 255},${background[1] * 255},${background[2] * 255},${background[3]})`;
    c.fillRect(0, 0, this.width, this.height);
    this.saved = null;
  }
  upload(source: OffscreenCanvas) {
    this.check();
    if (source.width !== this.width || source.height !== this.height)
      throw new Error('Unexpected software input grid.');
    this.input = source;
    this.current = null;
  }
  async process(s: PixelSettings, current: () => boolean = () => true) {
    this.check();
    const radius = Math.round(s.radius * this.scale);
    checkPixelSettings(s);
    if (
      s.brightness === 0 &&
      s.contrast === 0 &&
      s.saturation === 100 &&
      s.radius === 0 &&
      (!s.preset || s.intensity === 0)
    )
      return;
    this.current = this.responsive
      ? await this.readImage(this.input!, current)
      : this.input!.getContext('2d', { willReadFrequently: true })!.getImageData(
          0,
          0,
          this.width,
          this.height,
        );
    // Trim only provably alpha-zero work, retaining the full canonical planes/budget.
    const bounds = await this.workspace!.alphaBounds(this.current.data, current);
    if (!bounds) {
      this.current.data.fill(0);
      return;
    }
    const lookupKey = `${s.brightness}:${s.contrast}`;
    if (lookupKey !== this.lookupKey) {
      adjustmentLookup(s, this.lookup);
      this.lookupKey = lookupKey;
    }
    const presetKey = String(s.preset) + ':' + s.intensity;
    if (presetKey !== this.presetKey) {
      presetLookup(s, this.presetTable);
      this.presetKey = presetKey;
    }
    if (this.responsive) {
      const rows = bounds.width === this.width ? 32 : 1;
      for (let y = bounds.y; y < bounds.y + bounds.height; y += rows) {
        await this.workspace!.checkpoint(current);
        const from = (y * this.width + bounds.x) * 4;
        adjustPixels(
          this.current.data.subarray(
            from,
            from + bounds.width * Math.min(rows, bounds.y + bounds.height - y) * 4,
          ),
          s,
          this.lookup,
          this.presetTable,
        );
      }
    } else adjustPixels(this.current.data, s, this.lookup, this.presetTable);
    if (radius) {
      const x = Math.max(0, bounds.x - radius),
        y = Math.max(0, bounds.y - radius),
        right = Math.min(this.width, bounds.x + bounds.width + radius),
        bottom = Math.min(this.height, bounds.y + bounds.height + radius);
      await this.workspace!.blur(this.current.data, radius, current, {
        x,
        y,
        width: right - x,
        height: bottom - y,
      });
    }
  }
  private async readImage(source: OffscreenCanvas, current: () => boolean) {
    const image = new ImageData(this.width, this.height),
      context = source.getContext('2d')!;
    for (let y = 0; y < this.height; y += 32) {
      await this.workspace!.checkpoint(current);
      image.data.set(
        context.getImageData(0, y, this.width, Math.min(32, this.height - y)).data,
        y * this.width * 4,
      );
    }
    return image;
  }
  private async pairResponsive(
    firstWeight: number,
    secondWeight: number,
    blackWeight: number,
    firstOpacity: number,
    opacity: number,
    current: () => boolean,
  ) {
    const endpoint = this.moveCurrentToScratch();
    const below = await this.readImage(this.canvas, current),
      stride = this.width * 32 * 4;
    for (let i = 0; i < below.data.length; i += stride) {
      await this.workspace!.checkpoint(current);
      weightedPairOver(
        this.saved!.data.subarray(i, i + stride),
        endpoint.subarray(i, i + stride),
        below.data.subarray(i, i + stride),
        firstWeight,
        secondWeight,
        blackWeight,
        firstOpacity,
        opacity,
      );
    }
    this.canvas.getContext('2d')!.putImageData(below, 0, 0);
    this.saved = null;
    this.current = null;
  }
  saveEndpoint() {
    this.saved =
      this.current ??
      this.input!.getContext('2d', { willReadFrequently: true })!.getImageData(
        0,
        0,
        this.width,
        this.height,
      );
  }
  present(opacity = 1) {
    this.check();
    if (!Number.isFinite(opacity) || opacity < 0 || opacity > 1)
      throw new Error('Invalid opacity.');
    if (this.current) this.input!.getContext('2d')!.putImageData(this.current, 0, 0);
    const c = this.canvas.getContext('2d')!;
    c.globalAlpha = opacity;
    c.drawImage(this.input!, 0, 0);
    c.globalAlpha = 1;
  }
  presentPair(
    firstWeight: number,
    secondWeight: number,
    blackWeight: number,
    firstOpacity = 1,
    opacity = 1,
    current: () => boolean = () => true,
  ) {
    this.check();
    // Reuse finished blur workspace bytes for B before allocating the scene readback.
    // A + scene readback retain the same two owned RGBA staging-plane budget.
    if (this.responsive)
      return this.pairResponsive(
        firstWeight,
        secondWeight,
        blackWeight,
        firstOpacity,
        opacity,
        current,
      );
    const endpoint = this.moveCurrentToScratch();
    const context = this.canvas.getContext('2d')!,
      below = context.getImageData(0, 0, this.width, this.height);
    weightedPairOver(
      this.saved!.data,
      endpoint,
      below.data,
      firstWeight,
      secondWeight,
      blackWeight,
      firstOpacity,
      opacity,
    );
    context.putImageData(below, 0, 0);
    this.saved = null;
    this.current = null;
  }
  private moveCurrentToScratch() {
    const view = this.workspace!.storeRgba(
      (
        this.current ??
        this.input!.getContext('2d', { willReadFrequently: true })!.getImageData(
          0,
          0,
          this.width,
          this.height,
        )
      ).data,
    );
    this.current = null;
    return view;
  }
  useCached(key: string, source: OffscreenCanvas) {
    this.upload(source);
    const value = this.cache.get(key);
    if (!value) {
      this.stats.cacheMisses++;
      return false;
    }
    this.cache.delete(key);
    this.cache.set(key, value);
    this.current = value;
    this.stats.cacheHits++;
    return true;
  }
  cacheCurrent(key: string) {
    if (!this.ledger.cacheBudget) return;
    const value =
      this.current ??
      this.input!.getContext('2d', { willReadFrequently: true })!.getImageData(
        0,
        0,
        this.width,
        this.height,
      );
    while (
      this.cache.size >= 4 ||
      this.stats.cacheBytes + value.data.byteLength > this.ledger.cacheBudget
    ) {
      const oldest = this.cache.entries().next().value!;
      this.cache.delete(oldest[0]);
      this.stats.cacheBytes -= oldest[1].data.byteLength;
      this.stats.cacheEvictions++;
    }
    this.cache.set(key, value);
    this.stats.cacheBytes += value.data.byteLength;
    this.stats.cacheEntries = this.cache.size;
    this.stats.peakCacheBytes = Math.max(this.stats.peakCacheBytes, this.stats.cacheBytes);
  }
  async finish(current: () => boolean = () => true) {
    this.check();
    await Promise.resolve();
    if (!current()) throw new Error('Software composition cancelled.');
  }
  async bitmap(width = this.width, height = this.height) {
    this.check();
    return createImageBitmap(this.canvas, { resizeWidth: width, resizeHeight: height });
  }
  readPixels() {
    this.check();
    const data = this.canvas.getContext('2d')!.getImageData(0, 0, this.width, this.height).data;
    return new Uint8Array(data.buffer);
  }
  dispose() {
    if (this.stats.disposed) return;
    this.cache.clear();
    this.stats.cacheBytes = 0;
    this.stats.cacheEntries = 0;
    this.input = null;
    this.current = null;
    this.saved = null;
    this.lookup = new Uint8ClampedArray(0);
    this.presetTable = new Uint8ClampedArray(0);
    this.workspace?.dispose();
    this.stats.portsClosed = this.workspace?.stats.portsClosed ?? this.stats.portsClosed;
    this.workspace = null;
    this.canvas.width = 1;
    this.canvas.height = 1;
    this.stats.disposed = true;
  }
}
