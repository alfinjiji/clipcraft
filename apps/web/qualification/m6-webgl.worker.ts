import {
  MediaDecoder,
  inspectMedia,
  encodingOutput,
  validateExport,
  probeExport,
} from '@clipcraft/media-engine';
import type { DecodedImage, FontSetPort, ExportProfile } from '@clipcraft/media-engine';
import { StaticVisuals, geometry } from '@clipcraft/rendering';
import {
  createProject,
  sequenceOf,
  makeClip,
  makeTextClip,
  defaultTextStyle,
  rational,
} from '@clipcraft/project-schema';
import type { Project, Clip } from '@clipcraft/project-schema';
import { BufferTarget } from 'mediabunny';
import regular from '../src/assets/fonts/NotoSans-Regular.ttf?url';
import bold from '../src/assets/fonts/NotoSans-Bold.ttf?url';
import { CanonicalWebGL, gpuNeutral, gpuColor, gpuBlur } from './m6-webgl-renderer';
import { referenceEndpoint, referenceScene, pixelDifference } from './m6-webgl-reference';

export type GpuMode =
  'neutral' | 'color' | 'blur' | 'crossfade' | 'dissolve' | 'blurred-pair' | 'layered';
type Request = { id: number } & (
  | { kind: 'probe' }
  | { kind: 'prepare'; width: number; height: number; files: File[] }
  | { kind: 'frame'; mode: GpuMode; progress: number }
  | { kind: 'encode'; mode: GpuMode }
  | { kind: 'dispose' | 'ping' | 'cancel' | 'loss' }
);
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(value: unknown, transfer?: Transferable[]): void;
};
let renderer: CanonicalWebGL | null = null,
  decoder: MediaDecoder | null = null,
  statics: StaticVisuals | null = null;
let project: Project | null = null,
  raster: OffscreenCanvas | null = null;
let layers: { clip: Clip; image: DecodedImage }[] = [];
let opened = 0,
  closed = 0,
  busy = false,
  cancelled = false;
const background: [number, number, number, number] = [30 / 255, 50 / 255, 80 / 255, 1];
function release() {
  for (const { image } of layers) {
    image.bitmap.close();
    closed++;
  }
  layers = [];
  decoder?.dispose();
  statics?.dispose();
  renderer?.dispose();
  const result = {
    sourceClonesOpened: opened,
    sourceClonesClosed: closed,
    gpu: renderer ? { ...renderer.stats } : null,
    decoder: decoder ? { ...decoder.stats } : null,
    static: statics ? { ...statics.stats } : null,
  };
  renderer = null;
  decoder = null;
  statics = null;
  project = null;
  if (raster) {
    raster.width = 1;
    raster.height = 1;
  }
  raster = null;
  return result;
}
async function probe() {
  const gpu = new CanonicalWebGL(64, 48);
  const cases = [];
  try {
    const a = new Uint8ClampedArray(64 * 48 * 4),
      b = new Uint8ClampedArray(a.length);
    for (let y = 0; y < 48; y++)
      for (let x = 0; x < 64; x++) {
        const i = (y * 64 + x) * 4;
        a.set(
          [
            (x * 47 + y * 3) % 256,
            (x * 11 + y * 61) % 256,
            (x + y) % 2 ? 255 : 0,
            x < 4 || y < 3 ? 0 : (x * 13 + y * 17) % 256,
          ],
          i,
        );
        b.set([255 - a[i]!, 255 - a[i + 1]!, 31, (x * 7 + y * 29) % 256], i);
      }
    for (const settings of [
      gpuNeutral,
      gpuColor,
      { ...gpuColor, brightness: -100, contrast: 100, saturation: 0 },
      { ...gpuColor, brightness: 100, contrast: -100, saturation: 200 },
      ...[1, 2, 3, 12, 23, 24].map((radius) => ({ ...gpuColor, radius })),
    ]) {
      gpu.begin(background);
      gpu.upload(new Uint8Array(a.buffer));
      gpu.process(settings);
      gpu.present(0.73);
      await gpu.finish();
      const expected = referenceScene(
        referenceEndpoint(a, 64, 48, settings),
        null,
        0,
        'crossfade',
        1,
        0.73,
        background,
      );
      const diff = pixelDifference(gpu.readPixels(), expected);
      cases.push({ settings, diff });
      if (diff.mean > 1 || diff.maximum > 1)
        throw new Error(
          `Independent color/alpha/tent reference failed: ${JSON.stringify(cases.at(-1))}`,
        );
    }
    for (const kind of ['crossfade', 'dissolve'] as const)
      for (const progress of [0, 0.25, 0.5, 0.75, 1]) {
        gpu.begin(background);
        gpu.upload(new Uint8Array(a.buffer));
        gpu.process(gpuBlur);
        gpu.saveEndpoint();
        gpu.upload(new Uint8Array(b.buffer));
        gpu.process(gpuBlur);
        gpu.presentPair(progress, kind, 0.73, 0.41);
        await gpu.finish();
        const expected = referenceScene(
          referenceEndpoint(a, 64, 48, gpuBlur),
          referenceEndpoint(b, 64, 48, gpuBlur),
          progress,
          kind,
          0.41,
          0.73,
          background,
        );
        const diff = pixelDifference(gpu.readPixels(), expected);
        cases.push({ kind, progress, diff });
        if (diff.mean > 1 || diff.maximum > 1)
          throw new Error(
            `Independent transition reference failed: ${JSON.stringify(cases.at(-1))}`,
          );
      }
    // Exercise actual DOM-source upload conversion, not only typed-array texture input.
    const uploadCanvas = new OffscreenCanvas(64, 48),
      uploadContext = uploadCanvas.getContext('2d')!;
    uploadContext.putImageData(new ImageData(a, 64, 48), 0, 0);
    const uploaded = uploadContext.getImageData(0, 0, 64, 48).data;
    gpu.begin(background);
    gpu.upload(uploadCanvas);
    gpu.process(gpuBlur);
    gpu.present(0.73);
    await gpu.finish();
    const uploadExpected = referenceScene(
      referenceEndpoint(uploaded, 64, 48, gpuBlur),
      null,
      0,
      'crossfade',
      1,
      0.73,
      background,
    );
    const canvasUpload = pixelDifference(gpu.readPixels(), uploadExpected);
    if (canvasUpload.mean > 1 || canvasUpload.maximum > 1)
      throw new Error(`Canvas alpha upload failed: ${JSON.stringify(canvasUpload)}`);
    // Default framebuffer -> owned bitmap -> real Canvas presentation must preserve orientation/color.
    const expected = gpu.readPixels(),
      bitmap = await gpu.bitmap(),
      canvas = new OffscreenCanvas(64, 48),
      context = canvas.getContext('2d')!;
    try {
      context.drawImage(bitmap, 0, 0);
    } finally {
      bitmap.close();
    }
    const transfer = pixelDifference(
      new Uint8Array(context.getImageData(0, 0, 64, 48).data.buffer),
      expected,
    );
    if (transfer.mean > 1 || transfer.maximum > 0)
      throw new Error('Image transfer color/orientation failed.');
    return {
      capabilities: gpu.capabilities,
      cases,
      transfer,
      canvasUpload,
      ledger: gpu.ledger,
      cleanup: gpu.stats,
    };
  } finally {
    gpu.dispose();
  }
}
async function prepare(data: Extract<Request, { kind: 'prepare' }>) {
  release();
  cancelled = false;
  renderer = new CanonicalWebGL(data.width, data.height);
  project = createProject('m6-gpu-feasibility', 'sequence', '2026-10-12T00:00:00.000Z');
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
    const asset = project.assets.find((a) => a.id === clip.assetId);
    const image =
      clip.kind === 'video'
        ? await decoder.video(
            asset!,
            asset!.streams.find((s) => s.id === clip.streamId)!,
            blobs.get(clip.assetId)!,
            rational(clip.id === 'video-0' ? 1 : 3, 2),
          )
        : await statics.visual(project, clip.id);
    layers.push({ clip, image });
    opened++;
  }
  raster = new OffscreenCanvas(seq.width, seq.height);
  const inputBytes = layers.reduce(
    (n, l) => n + l.image.width * l.image.height * 4,
    renderer.ledger.uploadedInputBytes,
  );
  if (inputBytes > 128 * 1024 ** 2) throw new Error('Input ownership exceeds 128 MiB.');
  // Full canonical grids exercise exact row/orientation/color/halo addressing against the independent CPU oracle.
  const canonical = new Uint8ClampedArray(data.width * data.height * 4);
  for (let y = 0; y < data.height; y++)
    for (let x = 0; x < data.width; x++) {
      const i = (y * data.width + x) * 4;
      canonical.set(
        [
          (x * 11 + y * 3) % 256,
          (x * 7 + y * 13) % 256,
          (x + y) % 2 ? 240 : 10,
          x < 8 || y < 8 ? 0 : (x * 17 + y * 29) % 256,
        ],
        i,
      );
    }
  const canonicalReferences = [];
  for (const settings of [gpuNeutral, gpuColor, gpuBlur]) {
    renderer.begin(background);
    renderer.upload(new Uint8Array(canonical.buffer));
    renderer.process(settings);
    renderer.present(0.73);
    await renderer.finish();
    const expected = referenceScene(
      referenceEndpoint(canonical, data.width, data.height, settings),
      null,
      0,
      'crossfade',
      1,
      0.73,
      background,
    );
    const diff = pixelDifference(renderer.readPixels(), expected);
    canonicalReferences.push({ settings, diff });
    if (diff.mean > 1 || diff.maximum > 1)
      throw new Error(`Canonical GPU oracle failed: ${JSON.stringify(canonicalReferences.at(-1))}`);
  }
  return {
    capabilities: renderer.capabilities,
    ledger: renderer.ledger,
    inputBytes,
    canonicalReferences,
    dimensions: layers.map((l) => [l.image.width, l.image.height]),
  };
}
function rasterize(clip: Clip, image: DecodedImage) {
  const seq = sequenceOf(project!),
    context = raster!.getContext('2d')!;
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
}
async function draw(mode: GpuMode, progress: number) {
  if (!renderer || !project || !raster) throw new Error('Not prepared.');
  const started = performance.now(),
    paired = ['crossfade', 'dissolve', 'blurred-pair', 'layered'].includes(mode);
  renderer.begin(background);
  for (const [index, { clip, image }] of layers.entries()) {
    if (cancelled) throw new Error('Composition cancelled.');
    rasterize(clip, image);
    renderer.upload(raster);
    const settings =
      mode === 'neutral'
        ? gpuNeutral
        : index === 0 || (paired && index === 1) || mode === 'layered'
          ? ['blur', 'blurred-pair', 'layered'].includes(mode)
            ? gpuBlur
            : gpuColor
          : gpuNeutral;
    renderer.process(settings);
    if (paired && index === 0) renderer.saveEndpoint();
    else if (paired && index === 1)
      renderer.presentPair(progress, mode === 'dissolve' ? 'dissolve' : 'crossfade');
    else renderer.present(clip.transform.opacity);
  }
  const submitMs = performance.now() - started;
  await renderer.finish(() => !cancelled);
  return { submitMs, completedMs: performance.now() - started };
}
async function encode(mode: GpuMode) {
  const gpu = renderer!,
    width = gpu.width,
    height = gpu.height;
  const profile: ExportProfile = {
    format: 'webm-vp9',
    width,
    height,
    fps: 30,
    bitrate: Math.min(width, height) === 720 ? 5000000 : 8000000,
  };
  const capability = await probeExport(profile, false);
  if (!capability.available) throw new Error(`Encoder unavailable: ${capability.reason}`);
  const target = new BufferTarget(),
    encoder = encodingOutput(profile, false, target),
    frames = 9;
  await encoder.output.start();
  const referenceFrames: { frame: number; pixels: Uint8Array }[] = [];
  try {
    for (let frame = 0; frame < frames; frame++) {
      await draw(mode, frame / (frames - 1));
      if ([0, 4, 8].includes(frame)) referenceFrames.push({ frame, pixels: gpu.readPixels() });
      await encoder.video(gpu.canvas, frame);
    }
    await encoder.finalize();
    const file = new Blob([target.buffer!], { type: 'video/webm' });
    const validation = await validateExport(file, profile, frames, false);
    return { file, referenceFrames, validation, encoding: encoder.diagnostics(), profile };
  } catch (error) {
    await encoder.output.cancel().catch(() => {});
    throw error;
  }
}
scope.onmessage = async ({ data }) => {
  if (data.kind === 'ping') {
    scope.postMessage({ id: data.id, pong: performance.now() });
    return;
  }
  if (data.kind === 'cancel') {
    cancelled = true;
    scope.postMessage({ id: data.id, cancelled: true });
    return;
  }
  if (busy) {
    scope.postMessage({ id: data.id, error: 'One active heavy GPU request is permitted.' });
    return;
  }
  busy = true;
  try {
    if (data.kind === 'probe') scope.postMessage({ id: data.id, probe: await probe() });
    else if (data.kind === 'prepare')
      scope.postMessage({ id: data.id, prepared: await prepare(data) });
    else if (data.kind === 'dispose') scope.postMessage({ id: data.id, released: release() });
    else if (data.kind === 'loss') {
      renderer?.loseContext();
      await new Promise<void>((resolve) => setTimeout(resolve, 50));
      let rejected = false;
      try {
        renderer?.begin(background);
      } catch {
        rejected = true;
      }
      scope.postMessage({ id: data.id, lossRejected: rejected, released: release() });
    } else if (data.kind === 'encode') {
      const result = await encode(data.mode);
      scope.postMessage(
        { id: data.id, encoded: result },
        result.referenceFrames.map((f) => f.pixels.buffer),
      );
    } else if (data.kind === 'frame') {
      const timing = await draw(data.mode, data.progress),
        gpu = renderer!,
        scale = Math.min(1, 960 / Math.max(gpu.width, gpu.height));
      const bitmap = await gpu.bitmap(
        Math.round(gpu.width * scale),
        Math.round(gpu.height * scale),
      );
      try {
        scope.postMessage({ id: data.id, timing, bitmap }, [bitmap]);
      } catch (error) {
        bitmap.close();
        throw error;
      }
    }
  } catch (error) {
    scope.postMessage({ id: data.id, error: String(error), released: release() });
  } finally {
    busy = false;
  }
};
