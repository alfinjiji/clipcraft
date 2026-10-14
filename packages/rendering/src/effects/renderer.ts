import { sequenceOf, clipFadeGain, validateProject } from '@clipcraft/project-schema';
import type { Project, Rational, Clip } from '@clipcraft/project-schema';
import type { DecodedImage } from '@clipcraft/media-engine';
import { geometry } from '../evaluator';
import { compositionPlanAt } from '../visual-plan';
import { instructionLayers } from '../visual-plan';
import { sourceRasterBound } from '../source-raster';
import type { VisualLayer, VisualInstruction } from '../visual-plan';
import { EffectCpu, effectGrid } from './cpu';
import { pixelSettings } from './color';

export interface VisualLease {
  image: DecodedImage;
  release(): void;
}
export interface EffectVisualSource {
  prepare(project: Project, maxAxis: number): Promise<void>;
  visual(layer: VisualLayer, maxAxis: number): Promise<VisualLease>;
}
/** Reserve declared active inputs before decoding/cloning, then verify actual dimensions on receipt. */
export function effectInputReservation(
  project: Project,
  instructions: readonly VisualInstruction[],
  grid: ReturnType<typeof effectGrid>,
) {
  const s = sequenceOf(project),
    axis = Math.max(grid.width, grid.height);
  let bytes = 0;
  for (const layer of instructionLayers([...instructions])) {
    if (layer.kind === 'video') {
      bytes += grid.approximate
        ? sourceRasterBound(
            layer.stream.width,
            layer.stream.height,
            s,
            [layer.clip.transform],
            grid.width,
            grid.height,
          ).bytes
        : layer.stream.width * layer.stream.height * 4;
    } else if (layer.clip.kind === 'image') {
      const asset = project.assets.find((a) => a.id === layer.clip.assetId)!;
      const scale = grid.approximate ? Math.min(1, axis / Math.max(asset.width, asset.height)) : 1;
      bytes +=
        Math.max(1, Math.round(asset.width * scale)) *
        Math.max(1, Math.round(asset.height * scale)) *
        4;
    } else bytes += grid.width * grid.height * 4;
  }
  if (bytes > 128 * 1024 ** 2)
    throw new Error('Effect source inputs exceed 128 MiB. Reduce the enabled source layers.');
  return bytes;
}
export type PreviewTier = 240 | 360 | 540;
/** One immutable snapshot/grid; no source decoding or encoder logic lives in this compositor. */
export class EffectRenderer {
  readonly project: Project;
  readonly grid: ReturnType<typeof effectGrid>;
  readonly cpu: EffectCpu;
  private raster: OffscreenCanvas;
  private disposed = false;
  readonly stats = { frames: 0, imagesOpened: 0, imagesReleased: 0, peakInputBytes: 0 };
  constructor(value: Project, tier: PreviewTier | 'full') {
    this.project = validateProject(structuredClone(value));
    const s = sequenceOf(this.project);
    this.grid = effectGrid(s.width, s.height, tier);
    this.cpu = new EffectCpu(this.grid.width, this.grid.height, s.width, s.height, true);
    try {
      this.raster = new OffscreenCanvas(this.grid.width, this.grid.height);
    } catch (error) {
      this.cpu.dispose();
      throw error;
    }
    if (!this.raster.getContext('2d', { willReadFrequently: true })) {
      this.cpu.dispose();
      this.raster.width = 1;
      this.raster.height = 1;
      throw new Error('Effects require worker Canvas2D support.');
    }
  }
  private rasterize(clip: Clip, image: DecodedImage) {
    const s = sequenceOf(this.project),
      c = this.raster.getContext('2d')!;
    c.resetTransform();
    c.globalAlpha = 1;
    c.globalCompositeOperation = 'source-over';
    c.filter = 'none';
    c.clearRect(0, 0, this.raster.width, this.raster.height);
    c.setTransform(this.grid.scale, 0, 0, this.grid.scale, 0, 0);
    const text = clip.kind === 'text' || clip.kind === 'caption',
      asset = this.project.assets.find((a) => a.id === clip.assetId),
      stream = asset?.streams.find((st) => st.id === clip.streamId);
    const nw = text
        ? s.width
        : !this.grid.approximate && clip.kind === 'video'
          ? image.width
          : (stream?.width ?? asset?.width ?? image.width),
      nh = text
        ? s.height
        : !this.grid.approximate && clip.kind === 'video'
          ? image.height
          : (stream?.height ?? asset?.height ?? image.height),
      g = geometry(nw, nh, s, clip.transform),
      sx = image.width / nw,
      sy = image.height / nh;
    c.save();
    try {
      c.translate(g.x, g.y);
      c.rotate(g.rotation);
      c.drawImage(
        image.bitmap,
        g.sx * sx,
        g.sy * sy,
        g.sw * sx,
        g.sh * sy,
        -g.dw / 2,
        -g.dh / 2,
        g.dw,
        g.dh,
      );
    } finally {
      c.restore();
    }
  }
  private blank() {
    const c = this.raster.getContext('2d')!;
    c.resetTransform();
    c.globalAlpha = 1;
    c.clearRect(0, 0, this.raster.width, this.raster.height);
    this.cpu.upload(this.raster);
  }
  async render(
    time: Rational,
    source: EffectVisualSource,
    current: () => boolean = () => true,
    instructions: readonly VisualInstruction[] = compositionPlanAt(this.project, time),
  ) {
    if (this.disposed) throw new Error('Effect renderer disposed.');
    const s = sequenceOf(this.project),
      maxAxis = Math.max(this.grid.width, this.grid.height),
      rgb = s.background
        .slice(1)
        .match(/../g)!
        .map((x) => parseInt(x, 16) / 255);
    effectInputReservation(this.project, instructions, this.grid);
    await source.prepare(this.project, maxAxis);
    if (!current()) throw new Error('Effect composition cancelled.');
    this.cpu.begin([rgb[0]!, rgb[1]!, rgb[2]!, 1]);
    const leases: VisualLease[] = [];
    let inputBytes = 0;
    const endpoint = async (layer: VisualLayer | null) => {
      if (!current()) throw new Error('Effect composition cancelled.');
      if (!layer) {
        this.blank();
        return;
      }
      const settings = pixelSettings(layer.clip),
        key = layer.clip.id + ':' + JSON.stringify(settings);
      if (layer.kind === 'static' && this.cpu.useCached(key, this.raster)) return;
      const lease = await source.visual(layer, maxAxis);
      leases.push(lease);
      this.stats.imagesOpened++;
      inputBytes += lease.image.width * lease.image.height * 4;
      this.stats.peakInputBytes = Math.max(this.stats.peakInputBytes, inputBytes);
      if (inputBytes > 128 * 1024 ** 2)
        throw new Error('Effect source inputs exceed 128 MiB. Reduce the enabled source layers.');
      this.rasterize(layer.clip, lease.image);
      this.cpu.upload(this.raster);
      await this.cpu.process(settings, current);
      if (layer.kind === 'static') this.cpu.cacheCurrent(key);
    };
    const opacity = (layer: VisualLayer | null) =>
      layer ? layer.clip.transform.opacity * clipFadeGain(layer.clip, time, s) : 1;
    try {
      for (const instruction of instructions) {
        if (instruction.kind === 'single') {
          await endpoint(instruction.layer);
          this.cpu.present(opacity(instruction.layer));
        } else {
          await endpoint(instruction.first);
          this.cpu.saveEndpoint();
          await endpoint(instruction.second);
          const w = instruction.weights;
          await this.cpu.presentPair(
            w.first,
            w.second,
            w.black,
            opacity(instruction.first),
            opacity(instruction.second),
            current,
          );
        }
      }
      await this.cpu.finish(current);
      this.stats.frames++;
      return this.cpu.canvas;
    } finally {
      for (const lease of leases) {
        lease.release();
        this.stats.imagesReleased++;
      }
    }
  }
  async bitmap() {
    return this.cpu.bitmap();
  }
  diagnostics() {
    return {
      grid: this.grid,
      ledger: this.cpu.ledger,
      stats: { ...this.stats },
      cpu: { ...this.cpu.stats },
    };
  }
  dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.cpu.dispose();
    this.raster.width = 1;
    this.raster.height = 1;
  }
}
