/** Isolated shared software renderer: explicit approximate preview or full-quality export. */
import { CooperativeTent } from './m6-cooperative-tent';
import type { GpuAdjustments } from './m6-webgl-renderer';

export function adaptiveGrid(width: number, height: number, shortEdge: number | 'full') {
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
const byte = (v: number) => Math.max(0, Math.min(255, Math.floor(v + 0.5)));
export function adjustmentLookup(s: GpuAdjustments, table = new Uint8ClampedArray(256)) {
  for (let i = 0; i < 256; i++)
    table[i] = byte(
      (byte(i + (s.brightness * 255) / 100) - 127.5) * (1 + s.contrast / 100) + 127.5,
    );
  return table;
}
export function adaptiveAdjust(
  data: Uint8ClampedArray,
  s: GpuAdjustments,
  lookup?: Uint8ClampedArray,
) {
  if (
    !Number.isInteger(s.brightness) ||
    !Number.isInteger(s.contrast) ||
    !Number.isInteger(s.saturation) ||
    !Number.isInteger(s.radius) ||
    s.brightness < -100 ||
    s.brightness > 100 ||
    s.contrast < -100 ||
    s.contrast > 100 ||
    s.saturation < 0 ||
    s.saturation > 200 ||
    s.radius < 0 ||
    s.radius > 24
  )
    throw new Error('Invalid software effects settings.');
  if (s.brightness === 0 && s.contrast === 0 && s.saturation === 100) return;
  const table = lookup ?? adjustmentLookup(s);
  for (let i = 0; i < data.length; i += 4) {
    const r = table[data[i]!]!,
      g = table[data[i + 1]!]!,
      b = table[data[i + 2]!]!;
    const l = r * 0.2126 + g * 0.7152 + b * 0.0722;
    data[i] = byte(l + ((r - l) * s.saturation) / 100);
    data[i + 1] = byte(l + ((g - l) * s.saturation) / 100);
    data[i + 2] = byte(l + ((b - l) * s.saturation) / 100);
  }
}
export function adaptivePair(
  a: Uint8ClampedArray,
  b: Uint8ClampedArray,
  progress: number,
  kind: 'crossfade' | 'dissolve',
  firstOpacity = 1,
  opacity = 1,
) {
  if (
    a.length !== b.length ||
    ![progress, firstOpacity, opacity].every((v) => Number.isFinite(v) && v >= 0 && v <= 1)
  )
    throw new Error('Invalid pair evaluation.');
  const weight = kind === 'dissolve' ? progress * progress * (3 - 2 * progress) : progress;
  for (let i = 0; i < a.length; i += 4) {
    const aa = a[i + 3]! * firstOpacity * (1 - weight),
      ab = b[i + 3]! * opacity * weight,
      alpha = aa + ab;
    for (let c = 0; c < 3; c++)
      a[i + c] = alpha ? byte((a[i + c]! * aa + b[i + c]! * ab) / alpha) : 0;
    a[i + 3] = byte(alpha);
  }
}
export function adaptivePairOver(
  a: Uint8ClampedArray,
  b: Uint8ClampedArray,
  below: Uint8ClampedArray,
  progress: number,
  kind: 'crossfade' | 'dissolve',
  firstOpacity = 1,
  opacity = 1,
) {
  if (
    a.length !== b.length ||
    a.length !== below.length ||
    ![progress, firstOpacity, opacity].every((v) => Number.isFinite(v) && v >= 0 && v <= 1)
  )
    throw new Error('Invalid pair source-over.');
  const weight = kind === 'dissolve' ? progress * progress * (3 - 2 * progress) : progress;
  const opaque = firstOpacity === 1 && opacity === 1;
  for (let i = 0; i < a.length; i += 4) {
    if (opaque && a[i + 3] === 255 && b[i + 3] === 255) {
      for (let c = 0; c < 3; c++)
        below[i + c] = byte(a[i + c]! * (1 - weight) + b[i + c]! * weight);
      below[i + 3] = 255;
      continue;
    }

    const aa = (a[i + 3]! / 255) * firstOpacity * (1 - weight),
      ab = (b[i + 3]! / 255) * opacity * weight,
      ac = (below[i + 3]! / 255) * (1 - aa - ab),
      alpha = aa + ab + ac;
    for (let c = 0; c < 3; c++)
      below[i + c] = alpha
        ? byte((a[i + c]! * aa + b[i + c]! * ab + below[i + c]! * ac) / alpha)
        : 0;
    below[i + 3] = byte(alpha * 255);
  }
}
export class AdaptiveCpu {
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
  constructor(
    readonly width: number,
    readonly height: number,
    projectWidth = width,
    projectHeight = height,
    private readonly responsive = false,
  ) {
    adaptiveGrid(projectWidth, projectHeight, 'full');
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
    this.workspace = new CooperativeTent(width, height);
    const cacheBudget = this.scale < 1 ? width * height * 16 : 0;
    this.ledger = {
      scratchBytes:
        this.workspace.bytes +
        width * height * 16 +
        cacheBudget +
        256 +
        (responsive ? width * Math.min(height, 32) * 4 : 0),
      cacheBudget,
      width,
      height,
    };
    if (this.ledger.scratchBytes > (this.scale < 1 ? 48 : 96) * 1024 ** 2)
      throw new Error('Software scratch budget exceeded.');
    this.canvas = new OffscreenCanvas(width, height);
    if (!this.canvas.getContext('2d', { willReadFrequently: true }))
      throw new Error('Worker Canvas2D unavailable.');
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
  async process(s: GpuAdjustments, current: () => boolean = () => true) {
    this.check();
    const radius = Math.round(s.radius * this.scale);
    if (s.brightness === 0 && s.contrast === 0 && s.saturation === 100 && s.radius === 0) return;
    this.current = this.responsive
      ? await this.readImage(this.input!, current)
      : this.input!.getContext('2d', { willReadFrequently: true })!.getImageData(
          0,
          0,
          this.width,
          this.height,
        );
    const lookupKey = `${s.brightness}:${s.contrast}`;
    if (lookupKey !== this.lookupKey) {
      adjustmentLookup(s, this.lookup);
      this.lookupKey = lookupKey;
    }
    if (this.responsive) {
      const stride = this.width * 32 * 4;
      for (let i = 0; i < this.current.data.length; i += stride) {
        await this.workspace!.checkpoint(current);
        adaptiveAdjust(this.current.data.subarray(i, i + stride), s, this.lookup);
      }
    } else adaptiveAdjust(this.current.data, s, this.lookup);
    if (radius) await this.workspace!.blur(this.current.data, radius, current);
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
    progress: number,
    kind: 'crossfade' | 'dissolve',
    firstOpacity: number,
    opacity: number,
    current: () => boolean,
  ) {
    const endpoint = this.moveCurrentToScratch();
    const below = await this.readImage(this.canvas, current),
      stride = this.width * 32 * 4;
    for (let i = 0; i < below.data.length; i += stride) {
      await this.workspace!.checkpoint(current);
      adaptivePairOver(
        this.saved!.data.subarray(i, i + stride),
        endpoint.subarray(i, i + stride),
        below.data.subarray(i, i + stride),
        progress,
        kind,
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
    progress: number,
    kind: 'crossfade' | 'dissolve',
    firstOpacity = 1,
    opacity = 1,
    current: () => boolean = () => true,
  ) {
    // Reuse finished blur workspace bytes for B before allocating the scene readback.
    // A + scene readback retain the same two owned RGBA staging-plane budget.
    if (this.responsive) return this.pairResponsive(progress, kind, firstOpacity, opacity, current);
    const endpoint = this.moveCurrentToScratch();
    const context = this.canvas.getContext('2d')!,
      below = context.getImageData(0, 0, this.width, this.height);
    adaptivePairOver(this.saved!.data, endpoint, below.data, progress, kind, firstOpacity, opacity);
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
    this.workspace?.dispose();
    this.stats.portsClosed = this.workspace?.stats.portsClosed ?? this.stats.portsClosed;
    this.workspace = null;
    this.canvas.width = 1;
    this.canvas.height = 1;
    this.stats.disposed = true;
  }
}
