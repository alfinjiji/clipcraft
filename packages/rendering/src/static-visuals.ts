import { validateProject, sequenceOf } from '@clipcraft/project-schema';
import type { Project, Clip, Asset, FontId } from '@clipcraft/project-schema';
import { BundledFonts, decodeImage } from '@clipcraft/media-engine';
import type { FontSetPort, DecodedImage } from '@clipcraft/media-engine';
import { drawText } from './text';
/** Cache owns originals; each caller owns a bitmap clone. Combined with video/PCM, <=120 MiB cached bytes. */
export class StaticVisuals {
  private fonts: BundledFonts;
  private cache = new Map<string, ImageBitmap>();
  private prepared: Project | null = null;
  private blobs = new Map<string, Blob>();
  readonly stats = { cachedBytes: 0, opened: 0, closed: 0, fontFaces: 0 };
  constructor(
    urls: Record<FontId, string>,
    fonts: FontSetPort,
    private readonly resolve: (asset: Asset) => Promise<Blob | null>,
    private readonly maxAxis = 8192,
    private readonly originalImages = false,
  ) {
    this.fonts = new BundledFonts(urls, fonts);
  }
  async prepare(value: Project) {
    if (this.prepared?.id === value.id && this.prepared.revision === value.revision) return;
    this.clear();
    const project = validateProject(value),
      seq = sequenceOf(project);
    for (const clip of seq.clips) {
      const track = seq.tracks.find((t) => t.id === clip.trackId)!;
      if (!clip.enabled || !track.visible || clip.kind === 'audio' || clip.kind === 'video')
        continue;
      if (clip.kind === 'image') {
        const asset = project.assets.find((a) => a.id === clip.assetId)!;
        if (!this.blobs.has(asset.id)) {
          const blob = await this.resolve(asset);
          if (!blob) throw new Error(`Missing image: ${asset.name}. Relink the original.`);
          const bitmap = await decodeImage(asset, blob, this.originalImages ? 8192 : this.maxAxis);
          bitmap.close();
          this.blobs.set(asset.id, blob);
        }
      } else if (clip.kind === 'text' || clip.kind === 'caption') {
        const style =
          clip.kind === 'text'
            ? clip.style
            : seq.captionStyles.find((s) => s.id === clip.captionGroupId)!.style;
        await this.fonts.prepare(style.fontId, clip.text);
        const canvas = new OffscreenCanvas(1, 1),
          ctx = canvas.getContext('2d')!;
        // Validate every enabled cue, including future cues, before rendering success.
        drawText(ctx, seq.width, seq.height, clip.text, style);
      }
    }
    this.stats.fontFaces = this.fonts.count;
    this.prepared = project;
  }
  async visual(value: Project, clipId: string): Promise<DecodedImage> {
    await this.prepare(value);
    const project = this.prepared!,
      seq = sequenceOf(project),
      clip = seq.clips.find((c) => c.id === clipId)!;
    if (!clip || !['image', 'text', 'caption'].includes(clip.kind))
      throw new Error('Invalid static visual request.');
    const style =
      clip.kind === 'text'
        ? clip.style
        : clip.kind === 'caption'
          ? seq.captionStyles.find((s) => s.id === clip.captionGroupId)!.style
          : null;
    const key =
      clip.kind === 'image'
        ? `${clip.assetId}:${this.maxAxis}`
        : JSON.stringify([
            clip.kind === 'text' || clip.kind === 'caption' ? clip.text : '',
            style,
            seq.width,
            seq.height,
            this.maxAxis,
          ]);
    let bitmap = this.cache.get(key);
    if (bitmap) {
      this.cache.delete(key);
      this.cache.set(key, bitmap);
    } else {
      if (clip.kind === 'image')
        bitmap = await decodeImage(
          project.assets.find((a) => a.id === clip.assetId)!,
          this.blobs.get(clip.assetId)!,
          this.originalImages ? 8192 : this.maxAxis,
        );
      else {
        if (!style || !(clip.kind === 'text' || clip.kind === 'caption'))
          throw new Error('Missing text style.');
        const scale = Math.min(1, this.maxAxis / Math.max(seq.width, seq.height)),
          canvas = new OffscreenCanvas(
            Math.max(1, Math.round(seq.width * scale)),
            Math.max(1, Math.round(seq.height * scale)),
          ),
          ctx = canvas.getContext('2d')!;
        ctx.scale(canvas.width / seq.width, canvas.height / seq.height);
        drawText(ctx, seq.width, seq.height, clip.text, style);
        bitmap = canvas.transferToImageBitmap();
      }
      const bytes = bitmap.width * bitmap.height * 4;
      if (bytes > 48 * 1024 ** 2)
        return {
          bitmap,
          width: bitmap.width,
          height: bitmap.height,
          timestamp: 0,
          duration: Infinity,
        };
      while (this.stats.cachedBytes + bytes > 48 * 1024 ** 2 && this.cache.size) {
        const id = this.cache.keys().next().value!,
          old = this.cache.get(id)!;
        this.stats.cachedBytes -= old.width * old.height * 4;
        old.close();
        this.stats.closed++;
        this.cache.delete(id);
      }
      this.cache.set(key, bitmap);
      this.stats.cachedBytes += bytes;
      this.stats.opened++;
    }
    return {
      bitmap: await createImageBitmap(bitmap),
      width: bitmap.width,
      height: bitmap.height,
      timestamp: 0,
      duration: Infinity,
    };
  }
  private clear() {
    for (const b of this.cache.values()) {
      b.close();
      this.stats.closed++;
    }
    this.cache.clear();
    this.stats.cachedBytes = 0;
    this.blobs.clear();
    this.fonts.dispose();
    this.stats.fontFaces = 0;
    this.prepared = null;
  }
  dispose() {
    this.clear();
  }
}
export const staticKind = (clip: Clip) =>
  clip.kind === 'image' || clip.kind === 'text' || clip.kind === 'caption';
