export interface PixelBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}
/** Same exact sliding tent algorithm, cooperatively scheduled for software export/cancellation. */
export class CooperativeTent {
  private channel: MessageChannel;
  private lastYield = performance.now();
  private current: () => boolean = () => true;
  private wake: (() => void) | null = null;
  readonly stats = { yields: 0, portsOpened: 2, portsClosed: 0 };
  async checkpoint(current: () => boolean = this.current) {
    if (this.stats.portsClosed || !current())
      throw new Error('Software blur cancelled or disposed.');
    if (performance.now() - this.lastYield < 6) return;
    await new Promise<void>((resolve) => {
      this.wake = resolve;
      this.channel.port1.onmessage = () => {
        this.wake = null;
        resolve();
      };
      this.channel.port2.postMessage(null);
    });
    this.stats.yields++;
    this.lastYield = performance.now();
    if (this.stats.portsClosed || !current())
      throw new Error('Software blur cancelled or disposed.');
  }
  storeRgba(data: Uint8ClampedArray) {
    if (this.stats.portsClosed || data.length !== this.width * this.height * 4)
      throw new Error('Invalid composition scratch.');
    const view = new Uint8ClampedArray(this.a.buffer, 0, data.length);
    view.set(data);
    return view;
  }
  dispose() {
    if (this.stats.portsClosed) return;
    this.channel.port1.close();
    this.channel.port2.close();
    this.stats.portsClosed = 2;
    this.channel.port1.onmessage = null;
    this.wake?.();
    this.wake = null;
    this.a = new Float32Array(0);
    this.b = new Float32Array(0);
    this.sums = new Float64Array(0);
    this.current = () => false;
  }
  private a: Float32Array;
  private b: Float32Array;
  private sums: Float64Array;
  constructor(
    readonly width: number,
    readonly height: number,
  ) {
    if (
      !Number.isSafeInteger(width) ||
      !Number.isSafeInteger(height) ||
      width < 1 ||
      height < 1 ||
      width * height > 2073600 ||
      Math.max(width, height) > 1920
    )
      throw new Error('Outside the approved effects grid.');
    this.a = new Float32Array(width * height * 4);
    this.b = new Float32Array((width * height + 24 * Math.max(width, height)) * 4);
    this.sums = new Float64Array(width * 4);
    this.channel = new MessageChannel();
  }
  get bytes() {
    return this.a.byteLength + this.b.byteLength + this.sums.byteLength;
  }
  async alphaBounds(data: Uint8ClampedArray, current: () => boolean): Promise<PixelBounds | null> {
    if (data.length !== this.width * this.height * 4) throw new Error('Invalid alpha plane.');
    let minX = this.width,
      minY = this.height,
      maxX = -1,
      maxY = -1;
    for (let y = 0; y < this.height; y++) {
      if (y % 16 === 0) await this.checkpoint(current);
      const row = y * this.width * 4;
      let left = 0,
        right = this.width - 1;
      while (left < this.width && data[row + left * 4 + 3] === 0) left++;
      if (left === this.width) continue;
      while (right > left && data[row + right * 4 + 3] === 0) right--;
      minX = Math.min(minX, left);
      maxX = Math.max(maxX, right);
      minY = Math.min(minY, y);
      maxY = y;
    }
    return maxX < 0 ? null : { x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1 };
  }
  private async horizontal(
    input: Float32Array,
    output: Float32Array,
    inputWidth: number,
    outputWidth: number,
    start: number,
    before: number,
    after: number,
    height = this.height,
  ) {
    const h = height,
      divisor = before + after + 1;
    for (let y = 0; y < h; y++) {
      if (y % 16 === 0) await this.checkpoint();
      const base = y * inputWidth * 4,
        target = y * outputWidth * 4;
      let r = 0,
        g = 0,
        b = 0,
        a = 0;
      for (let x = Math.max(0, start - before); x <= Math.min(start + after, inputWidth - 1); x++) {
        const i = base + x * 4;
        r += input[i]!;
        g += input[i + 1]!;
        b += input[i + 2]!;
        a += input[i + 3]!;
      }
      for (let x = 0; x < outputWidth; x++) {
        const i = target + x * 4,
          center = start + x;
        output[i] = r / divisor;
        output[i + 1] = g / divisor;
        output[i + 2] = b / divisor;
        output[i + 3] = a / divisor;
        const leaving = center - before,
          entering = center + after + 1;
        if (leaving >= 0 && leaving < inputWidth) {
          const leave = base + leaving * 4;
          r -= input[leave]!;
          g -= input[leave + 1]!;
          b -= input[leave + 2]!;
          a -= input[leave + 3]!;
        }
        if (entering >= 0 && entering < inputWidth) {
          const enter = base + entering * 4;
          r += input[enter]!;
          g += input[enter + 1]!;
          b += input[enter + 2]!;
          a += input[enter + 3]!;
        }
      }
    }
  }
  private async vertical(
    input: Float32Array,
    output: Float32Array,
    inputHeight: number,
    outputHeight: number,
    start: number,
    before: number,
    after: number,
    width = this.width,
  ) {
    const stride = width * 4,
      divisor = before + after + 1,
      sums = this.sums;
    sums.fill(0);
    // Rows stay contiguous; retain the first box's halo so the exact tent has zero extension once.
    for (let y = Math.max(0, start - before); y <= Math.min(start + after, inputHeight - 1); y++)
      for (let x = 0; x < stride; x++) sums[x] = sums[x]! + input[y * stride + x]!;
    for (let y = 0; y < outputHeight; y++) {
      if (y % 16 === 0) await this.checkpoint();
      const base = y * stride,
        leaving = start + y - before,
        entering = start + y + after + 1;
      for (let x = 0; x < stride; x++) output[base + x] = sums[x]! / divisor;
      if (leaving >= 0 && leaving < inputHeight)
        for (let x = 0; x < stride; x++) sums[x] = sums[x]! - input[leaving * stride + x]!;
      if (entering >= 0 && entering < inputHeight)
        for (let x = 0; x < stride; x++) sums[x] = sums[x]! + input[entering * stride + x]!;
    }
  }
  async blur(
    data: Uint8ClampedArray,
    radius: number,
    current: () => boolean = () => true,
    bounds: PixelBounds = { x: 0, y: 0, width: this.width, height: this.height },
  ) {
    if (this.stats.portsClosed || data.length !== this.width * this.height * 4)
      throw new Error('Invalid or disposed software workspace.');
    if (!Number.isInteger(radius) || radius < 0 || radius > 24) throw new Error('Invalid blur.');
    if (data.length !== this.a.length) throw new Error('Invalid raster length.');
    if (
      ![bounds.x, bounds.y, bounds.width, bounds.height].every(Number.isSafeInteger) ||
      bounds.x < 0 ||
      bounds.y < 0 ||
      bounds.width < 1 ||
      bounds.height < 1 ||
      bounds.x + bounds.width > this.width ||
      bounds.y + bounds.height > this.height
    )
      throw new Error('Invalid exact blur region.');
    if (!radius) return;
    this.current = current;
    this.lastYield = performance.now();
    const a = this.a,
      b = this.b,
      w = bounds.width,
      h = bounds.height;
    for (let i = 0; i < w * h * 4; i += 4) {
      if (i % 32768 === 0) await this.checkpoint();
      const pixel = i / 4,
        source =
          bounds.x === 0 && bounds.y === 0 && w === this.width
            ? i
            : ((bounds.y + Math.floor(pixel / w)) * this.width + bounds.x + (pixel % w)) * 4;
      const alpha = data[source + 3]!;
      if (alpha === 255) {
        a[i] = data[source]!;
        a[i + 1] = data[source + 1]!;
        a[i + 2] = data[source + 2]!;
        a[i + 3] = 255;
        continue;
      }
      a[i] = (data[source]! * alpha) / 255;
      a[i + 1] = (data[source + 1]! * alpha) / 255;
      a[i + 2] = (data[source + 2]! * alpha) / 255;
      a[i + 3] = alpha;
    }
    const before = Math.floor(radius / 2),
      after = radius - before;
    // The complementary boxes of length radius+1 give symmetric tent support [-radius,+radius].
    await this.horizontal(a, b, w, w + radius, -after, before, after, h);
    await this.horizontal(b, a, w + radius, w, after, after, before, h);
    await this.vertical(a, b, h, h + radius, -after, before, after, w);
    await this.vertical(b, a, h + radius, h, after, after, before, w);
    data.fill(0);
    for (let i = 0; i < w * h * 4; i += 4) {
      if (i % 32768 === 0) await this.checkpoint();
      const pixel = i / 4,
        target =
          bounds.x === 0 && bounds.y === 0 && w === this.width
            ? i
            : ((bounds.y + Math.floor(pixel / w)) * this.width + bounds.x + (pixel % w)) * 4;
      const alpha = a[i + 3]!;
      if (alpha === 255) {
        data[target] = Math.floor(a[i]! + 0.5);
        data[target + 1] = Math.floor(a[i + 1]! + 0.5);
        data[target + 2] = Math.floor(a[i + 2]! + 0.5);
        data[target + 3] = 255;
        continue;
      }
      data[target] = alpha > 0 ? Math.floor((a[i]! * 255) / alpha + 0.5) : 0;
      data[target + 1] = alpha > 0 ? Math.floor((a[i + 1]! * 255) / alpha + 0.5) : 0;
      data[target + 2] = alpha > 0 ? Math.floor((a[i + 2]! * 255) / alpha + 0.5) : 0;
      data[target + 3] = Math.floor(alpha + 0.5);
    }
  }
}
