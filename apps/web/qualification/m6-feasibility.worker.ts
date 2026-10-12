import { MediaDecoder, inspectMedia } from '@clipcraft/media-engine';
import type { DecodedImage, FontSetPort } from '@clipcraft/media-engine';
import { StaticVisuals, compose, geometry } from '@clipcraft/rendering';
import {
  createProject,
  sequenceOf,
  makeClip,
  makeTextClip,
  defaultTextStyle,
  rational,
} from '@clipcraft/project-schema';
import type { Project, Clip } from '@clipcraft/project-schema';
import regular from '../src/assets/fonts/NotoSans-Regular.ttf?url';
import bold from '../src/assets/fonts/NotoSans-Bold.ttf?url';
import { TentWorkspace, color, blend } from './m6-cpu';

type Mode = 'neutral' | 'color' | 'blur' | 'pair' | 'layered';
type Request = { id: number } & (
  | { kind: 'prepare'; width: number; height: number; files: File[] }
  | { kind: 'frame'; mode: Mode; readPixels: boolean }
  | { kind: 'dispose' }
);
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(value: unknown, transfer?: Transferable[]): void;
};
let project: Project | null = null;
let decoder: MediaDecoder | null = null;
let statics: StaticVisuals | null = null;
let layers: { clip: Clip; image: DecodedImage }[] = [];
let workspace: TentWorkspace | null = null;
let layerCanvas: OffscreenCanvas | null = null;
let sceneCanvas: OffscreenCanvas | null = null;
let outputWidth = 1,
  outputHeight = 1;
let opened = 0,
  closed = 0;

function release() {
  for (const { image } of layers) {
    image.bitmap.close();
    closed++;
  }
  layers = [];
  statics?.dispose();
  decoder?.dispose();
  const result = {
    opened,
    closed,
    held: opened - closed,
    decoder: decoder ? { ...decoder.stats } : null,
    static: statics ? { ...statics.stats } : null,
  };
  statics = null;
  decoder = null;
  project = null;
  workspace = null;
  for (const canvas of [layerCanvas, sceneCanvas])
    if (canvas) {
      canvas.width = 1;
      canvas.height = 1;
    }
  layerCanvas = null;
  sceneCanvas = null;
  return result;
}
async function prepare(data: Extract<Request, { kind: 'prepare' }>) {
  release();
  workspace = new TentWorkspace(data.width, data.height);
  project = createProject('m6-feasibility', 'sequence', '2026-10-12T00:00:00.000Z');
  const seq = sequenceOf(project);
  seq.width = data.width;
  seq.height = data.height;
  decoder = new MediaDecoder('original');
  const blobs = new Map<string, File>();
  for (const [i, file] of data.files.entries()) {
    const asset = await inspectMedia(file, `source-${i}`);
    project.assets.push(asset);
    blobs.set(asset.id, file);
  }
  const add = (clip: Clip) => {
    seq.clips.push(clip);
    seq.tracks.push({
      id: clip.trackId,
      name: clip.id,
      kind: 'visual',
      visible: true,
      muted: false,
      locked: false,
      clipIds: [clip.id],
    });
    seq.trackOrder.push(clip.trackId);
  };
  for (let i = 0; i < 2; i++) {
    const asset = project.assets[i]!,
      stream = asset.streams.find((s) => s.kind === 'video')!;
    add(makeClip(`video-${i}`, asset, stream, `track-${i}`, 0, 60, seq.fps));
  }
  for (let i = 0; i < 2; i++) {
    const clip = makeClip(
      `image-${i}`,
      project.assets[2]!,
      null,
      `image-track-${i}`,
      0,
      60,
      seq.fps,
    );
    clip.transform.scaleX = 0.3;
    clip.transform.scaleY = 0.3;
    clip.transform.x = (i ? 1 : -1) * seq.width * 0.2;
    add(clip);
  }
  const style = defaultTextStyle(seq.width, seq.height);
  add(makeTextClip('title', 'title-track', 0, 60, 'ClipCraft Café', style));
  seq.captionStyles.push({ id: 'caption-style', style });
  const caption = makeTextClip(
    'caption',
    'caption-track',
    0,
    60,
    'Owned caption',
    style,
    'caption-style',
  );
  caption.transform.y = seq.height * 0.3;
  add(caption);
  statics = new StaticVisuals(
    { 'noto-sans-regular': regular, 'noto-sans-bold': bold },
    scope.fonts,
    async (a) => blobs.get(a.id) ?? null,
    Math.max(seq.width, seq.height),
    true,
  );
  await statics.prepare(project);
  for (const clip of seq.clips) {
    const image =
      clip.kind === 'video'
        ? await decoder.video(
            project.assets.find((a) => a.id === clip.assetId)!,
            project.assets
              .find((a) => a.id === clip.assetId)!
              .streams.find((s) => s.id === clip.streamId)!,
            blobs.get(clip.assetId)!,
            rational(clip.id === 'video-0' ? 1 : 3, 2),
          )
        : await statics.visual(project, clip.id);
    layers.push({ clip, image });
    opened++;
  }
  layerCanvas = new OffscreenCanvas(seq.width, seq.height);
  sceneCanvas = new OffscreenCanvas(seq.width, seq.height);
  const scale = Math.min(1, 960 / Math.max(seq.width, seq.height));
  outputWidth = Math.round(seq.width * scale);
  outputHeight = Math.round(seq.height * scale);
  return {
    dimensions: layers.map((l) => [l.image.width, l.image.height]),
    inputBytes: layers.reduce((n, l) => n + l.image.width * l.image.height * 4, 0),
    scratchWorstCaseBytes: workspace.bytes + seq.width * seq.height * 16,
    decoder: { ...decoder.stats },
    static: { ...statics.stats },
  };
}
async function frame(mode: Mode, readPixels: boolean) {
  if (!project || !workspace || !sceneCanvas || !layerCanvas) throw new Error('Not prepared.');
  const seq = sequenceOf(project),
    started = performance.now();
  const scene = sceneCanvas.getContext('2d')!,
    context = layerCanvas.getContext('2d', { willReadFrequently: true })!;

  let pixelMs = 0,
    rasterMs = 0,
    saved: ImageData | null = null;
  if (mode === 'neutral') compose(scene, seq.width, seq.height, seq, layers);
  else {
    scene.resetTransform();
    scene.globalAlpha = 1;
    scene.globalCompositeOperation = 'source-over';
    scene.fillStyle = seq.background;
    scene.fillRect(0, 0, seq.width, seq.height);
    for (const [index, { clip, image }] of layers.entries()) {
      const rasterStarted = performance.now();
      context.resetTransform();
      context.globalAlpha = 1;
      context.globalCompositeOperation = 'source-over';
      context.filter = 'none';
      context.clearRect(0, 0, seq.width, seq.height);
      const text = clip.kind === 'text' || clip.kind === 'caption';
      const g = geometry(
        text ? seq.width : image.width,
        text ? seq.height : image.height,
        seq,
        clip.transform,
      );
      const sx = text ? image.width / seq.width : 1,
        sy = text ? image.height / seq.height : 1;
      context.save();
      context.translate(g.x, g.y);
      context.rotate(g.rotation);
      context.drawImage(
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
      context.restore();
      const processed =
        index === 0 ||
        ((mode === 'pair' || mode === 'layered') && index === 1) ||
        mode === 'layered';
      let data: ImageData | null = processed
        ? context.getImageData(0, 0, seq.width, seq.height)
        : null;
      rasterMs += performance.now() - rasterStarted;
      if (data) {
        const pixelStarted = performance.now();
        color(data.data);
        if (mode !== 'color') workspace.blur(data.data, 24);
        pixelMs += performance.now() - pixelStarted;
      }
      if ((mode === 'pair' || mode === 'layered') && index === 0) {
        saved = data;
        continue;
      }
      if ((mode === 'pair' || mode === 'layered') && index === 1) {
        const pixelStarted = performance.now();
        blend(saved!.data, data!.data, 0.5);
        pixelMs += performance.now() - pixelStarted;
        data = saved;
        saved = null;
      }
      if (data) context.putImageData(data, 0, 0);
      scene.globalAlpha = clip.transform.opacity;
      scene.drawImage(layerCanvas, 0, 0);
    }
  }
  // The owned presentation bitmap belongs to the existing lookahead budget, not the scratch pool.
  // Only the completed canonical scene is downsampled. No second full-resolution output canvas.
  if (readPixels) throw new Error('Read returned presentation bitmap in the qualification page.');
  const pixels = null;
  const bitmap = await createImageBitmap(sceneCanvas, {
    resizeWidth: outputWidth,
    resizeHeight: outputHeight,
  });
  return { bitmap, pixels, workerMs: performance.now() - started, pixelMs, rasterMs };
}
let busy = false;
scope.onmessage = async ({ data }) => {
  if (busy) {
    scope.postMessage({ id: data.id, error: 'Only one active feasibility request is permitted.' });
    return;
  }
  busy = true;
  try {
    if (data.kind === 'prepare') scope.postMessage({ id: data.id, prepared: await prepare(data) });
    else if (data.kind === 'dispose') scope.postMessage({ id: data.id, released: release() });
    else {
      const result = await frame(data.mode, data.readPixels);
      scope.postMessage({ id: data.id, ...result }, [result.bitmap]);
    }
  } catch (error) {
    scope.postMessage({ id: data.id, error: String(error), released: release() });
  } finally {
    busy = false;
  }
};
