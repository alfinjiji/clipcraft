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
import { gpuNeutral, gpuColor, gpuBlur } from './m6-webgl-renderer';
import { AdaptiveCpu, adaptiveGrid } from './m6-adaptive-renderer';
import { SourcePort } from './m6-source-port';
import { referenceEndpoint, referenceScene, pixelDifference } from './m6-webgl-reference';

export type AdaptiveMode =
  'neutral' | 'color' | 'blur' | 'crossfade' | 'dissolve' | 'blurred-pair' | 'layered';
type Request = { id: number } & (
  | { kind: 'probe' }
  | {
      kind: 'prepare';
      width: number;
      height: number;
      files: File[];
      tier: number | 'full';
      overlap?: boolean;
    }
  | {
      kind: 'frame';
      mode: AdaptiveMode;
      progress: number;
      sourceFrame?: number;
      prefetchNext?: boolean;
    }
  | { kind: 'encode'; mode: AdaptiveMode }
  | { kind: 'dispose' | 'ping' | 'cancel' }
);
const scope = self as unknown as {
  fonts: FontSetPort;
  onmessage: ((event: MessageEvent<Request>) => void) | null;
  postMessage(value: unknown, transfer?: Transferable[]): void;
};
let renderer: AdaptiveCpu | null = null,
  decoder: MediaDecoder | null = null,
  statics: StaticVisuals | null = null;
let project: Project | null = null,
  raster: OffscreenCanvas | null = null;
const sources: SourcePort[] = [];
let sourceResults: unknown[] = [];
let originalBlobs = new Map<string, File>();
let changingOpened = 0,
  changingClosed = 0;
let layers: { clip: Clip; image: DecodedImage }[] = [];
let opened = 0,
  closed = 0,
  busy = false,
  cancelled = false;
const background: [number, number, number, number] = [30 / 255, 50 / 255, 80 / 255, 1];
async function release() {
  sourceResults = await Promise.all(sources.splice(0).map((s) => s.dispose()));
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
    changingOpened,
    changingClosed,
    sources: sourceResults,
    renderer: renderer ? { ...renderer.stats } : null,
    decoder: decoder ? { ...decoder.stats } : null,
    static: statics ? { ...statics.stats } : null,
  };
  renderer = null;
  decoder = null;
  statics = null;
  project = null;
  originalBlobs.clear();
  if (raster) {
    raster.width = 1;
    raster.height = 1;
  }
  raster = null;
  return result;
}
async function probe() {
  const cpu = new AdaptiveCpu(64, 48, 64, 48, true),
    source = new OffscreenCanvas(64, 48);
  const context = source.getContext('2d', { willReadFrequently: true })!;
  const a = new Uint8ClampedArray(64 * 48 * 4),
    b = new Uint8ClampedArray(a.length);
  for (let i = 0; i < a.length; i += 4) {
    a.set([(i * 37) % 256, (i * 19) % 256, 240, i % 12 ? 128 : 0], i);
    b.set([230, (i * 7) % 256, 30, i % 20 ? 190 : 0], i);
  }
  const cases = [];
  try {
    for (const settings of [
      gpuNeutral,
      gpuColor,
      { ...gpuColor, brightness: -100, contrast: 100, saturation: 0 },
      { ...gpuColor, brightness: 100, contrast: -100, saturation: 200 },
      ...[1, 2, 3, 12, 23, 24].map((radius) => ({ ...gpuColor, radius })),
    ]) {
      context.putImageData(new ImageData(a, 64, 48), 0, 0);
      const input = context.getImageData(0, 0, 64, 48).data;
      cpu.begin(background);
      cpu.upload(source);
      await cpu.process(settings);
      cpu.present(0.73);
      const expected = referenceScene(
        referenceEndpoint(input, 64, 48, settings),
        null,
        0,
        'crossfade',
        1,
        0.73,
        background,
      );
      const diff = pixelDifference(cpu.readPixels(), expected);
      cases.push({ settings, diff });
      if (diff.maximum > 1)
        throw new Error(
          'Software scalar/alpha/tent reference failed: ' + JSON.stringify(cases.at(-1)),
        );
    }
    for (const kind of ['crossfade', 'dissolve'] as const)
      for (const progress of [0, 0.25, 0.5, 0.75, 1]) {
        cpu.begin(background);
        context.putImageData(new ImageData(a, 64, 48), 0, 0);
        const ia = context.getImageData(0, 0, 64, 48).data;
        cpu.upload(source);
        await cpu.process(gpuBlur);
        cpu.saveEndpoint();
        context.putImageData(new ImageData(b, 64, 48), 0, 0);
        const ib = context.getImageData(0, 0, 64, 48).data;
        cpu.upload(source);
        await cpu.process(gpuBlur);
        await cpu.presentPair(progress, kind, 0.73, 0.41);
        const expected = referenceScene(
          referenceEndpoint(ia, 64, 48, gpuBlur),
          referenceEndpoint(ib, 64, 48, gpuBlur),
          progress,
          kind,
          0.41,
          0.73,
          background,
        );
        const diff = pixelDifference(cpu.readPixels(), expected);
        cases.push({ kind, progress, diff });
        if (diff.maximum > 1)
          throw new Error('Software pair reference failed: ' + JSON.stringify(cases.at(-1)));
      }
    const pixels = cpu.readPixels(),
      bitmap = await cpu.bitmap();
    const transfer = new OffscreenCanvas(64, 48),
      tc = transfer.getContext('2d')!;
    try {
      tc.drawImage(bitmap, 0, 0);
      const diff = pixelDifference(
        new Uint8Array(tc.getImageData(0, 0, 64, 48).data.buffer),
        pixels,
      );
      if (diff.maximum !== 0) throw new Error('Software bitmap transfer differs.');
    } finally {
      bitmap.close();
    }
    return { capabilities: cpu.capabilities, cases, ledger: cpu.ledger };
  } finally {
    cpu.dispose();
    source.width = 1;
    source.height = 1;
  }
}
async function prepare(data: Extract<Request, { kind: 'prepare' }>) {
  await release();
  cancelled = false;
  const grid = adaptiveGrid(data.width, data.height, data.tier);
  renderer = new AdaptiveCpu(grid.width, grid.height, data.width, data.height, true);
  project = createProject('m6-overlap-feasibility', 'sequence', '2026-10-12T00:00:00.000Z');
  const seq = sequenceOf(project);
  seq.width = data.width;
  seq.height = data.height;
  decoder = new MediaDecoder(data.tier === 'full' ? 'original' : 'preview');
  const blobs = new Map<string, File>();
  originalBlobs = blobs;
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
    data.tier === 'full'
      ? Math.max(seq.width, seq.height)
      : Math.max(renderer.width, renderer.height),
    data.tier === 'full',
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
  if (data.tier !== 'full' && data.overlap !== false) {
    for (let i = 0; i < 2; i++) {
      const asset = project.assets[i]!,
        source = new SourcePort();
      sources.push(source);
      await source.prepare(
        asset,
        asset.streams.find((s) => s.kind === 'video')!,
        blobs.get(asset.id)!,
        i * 30,
      );
    }
  }
  raster = new OffscreenCanvas(renderer.width, renderer.height);
  const inputBytes = layers.reduce((n, l) => n + l.image.width * l.image.height * 4, 0);
  if (inputBytes > 128 * 1024 ** 2) throw new Error('Input ownership exceeds 128 MiB.');
  const canonicalReferences = [];
  if (data.tier === 'full') {
    const dataPixels = new Uint8ClampedArray(data.width * data.height * 4);
    for (let i = 0; i < dataPixels.length; i += 4)
      dataPixels.set([(i * 11) % 256, (i * 7) % 256, 240, i % 20 ? 200 : 0], i);
    for (const settings of [gpuNeutral, gpuColor, gpuBlur]) {
      raster
        .getContext('2d', { willReadFrequently: true })!
        .putImageData(new ImageData(dataPixels, data.width, data.height), 0, 0);
      const actualInput = raster.getContext('2d')!.getImageData(0, 0, data.width, data.height).data;
      renderer.begin(background);
      renderer.upload(raster);
      await renderer.process(settings);
      renderer.present(0.73);
      const diff = pixelDifference(
        renderer.readPixels(),
        referenceScene(
          referenceEndpoint(actualInput, data.width, data.height, settings),
          null,
          0,
          'crossfade',
          1,
          0.73,
          background,
        ),
      );
      canonicalReferences.push({ settings, diff });
      if (diff.maximum > 1)
        throw new Error(
          'Full quality software reference failed: ' + JSON.stringify(canonicalReferences.at(-1)),
        );
    }
  }
  return {
    capabilities: renderer.capabilities,
    ledger: renderer.ledger,
    inputBytes,
    decodeTransferReservationBytes: sources.length * 3 * 960 * 540 * 4,
    combinedInputReservationBytes: inputBytes + sources.length * 3 * 960 * 540 * 4,
    decoderWorkers: sources.length,
    canonicalReferences,
    dimensions: layers.map((l) => [l.image.width, l.image.height]),
  };
}
function rasterize(clip: Clip, image: DecodedImage, pictureInPicture = false) {
  const seq = sequenceOf(project!),
    context = raster!.getContext('2d', { willReadFrequently: true })!;
  context.resetTransform();
  context.globalAlpha = 1;
  context.globalCompositeOperation = 'source-over';
  context.filter = 'none';
  context.clearRect(0, 0, raster!.width, raster!.height);
  context.setTransform(renderer!.scale, 0, 0, renderer!.scale, 0, 0);
  const text = clip.kind === 'text' || clip.kind === 'caption';
  const g = geometry(
    text ? seq.width : image.width,
    text ? seq.height : image.height,
    seq,
    pictureInPicture
      ? { ...clip.transform, scaleX: 0.4, scaleY: 0.4, x: seq.width * 0.25, y: seq.height * 0.25 }
      : clip.transform,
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
async function draw(
  mode: AdaptiveMode,
  progress: number,
  sourceFrame?: number,
  prefetchNext = false,
) {
  if (!renderer || !project || !raster) throw new Error('Not prepared.');
  const started = performance.now(),
    paired = ['crossfade', 'dissolve', 'blurred-pair', 'layered'].includes(mode);
  let decodeMs = 0,
    rasterMs = 0,
    effectMs = 0,
    compositeMs = 0;
  renderer.begin(background);
  const leases: Awaited<ReturnType<SourcePort['lane']['acquire']>>[] = [];
  try {
    if (sourceFrame !== undefined && sources.length) {
      const started = performance.now();
      const outcomes = await Promise.allSettled(sources.map((s) => s.lane.acquire(sourceFrame)));
      for (const outcome of outcomes)
        if (outcome.status === 'fulfilled') leases.push(outcome.value);
      const failed = outcomes.find((o) => o.status === 'rejected');
      if (failed?.status === 'rejected') throw failed.reason;
      if (cancelled) throw new Error('Composition cancelled.');
      decodeMs += performance.now() - started;
      if (prefetchNext && sourceFrame < 59)
        for (const source of sources) source.lane.prefetch(sourceFrame + 1);
    }
    for (const [index, { clip, image }] of layers.entries()) {
      if (cancelled) throw new Error('Composition cancelled.');
      const settings =
        mode === 'neutral'
          ? gpuNeutral
          : index === 0 || (paired && index === 1) || mode === 'layered'
            ? ['blur', 'blurred-pair', 'layered'].includes(mode)
              ? gpuBlur
              : gpuColor
            : gpuNeutral;
      const key = clip.id + ':' + JSON.stringify(settings);
      const isStatic = clip.kind !== 'video';
      if (!(isStatic && renderer.useCached(key, raster))) {
        let owned: DecodedImage | null = null;
        try {
          if (!isStatic && sourceFrame !== undefined && !sources.length) {
            const asset = project.assets.find((a) => a.id === clip.assetId)!;
            const decodingStarted = performance.now();
            owned = await decoder!.video(
              asset,
              asset.streams.find((s) => s.id === clip.streamId)!,
              originalBlobs.get(clip.assetId)!,
              rational(sourceFrame + (index ? 30 : 0), 30),
            );
            decodeMs += performance.now() - decodingStarted;
          }
          const rasterStarted = performance.now();
          rasterize(clip, leases[index]?.value ?? owned ?? image, !paired && index === 1);
          renderer.upload(raster);
          rasterMs += performance.now() - rasterStarted;
          const effectStarted = performance.now();
          await renderer.process(settings, () => !cancelled);
          effectMs += performance.now() - effectStarted;
          if (isStatic) renderer.cacheCurrent(key);
        } finally {
          if (owned) {
            owned.bitmap.close();
            changingOpened++;
            changingClosed++;
          }
        }
      }
      const compositingStarted = performance.now();
      if (paired && index === 0) renderer.saveEndpoint();
      else if (paired && index === 1)
        await renderer.presentPair(
          progress,
          mode === 'dissolve' ? 'dissolve' : 'crossfade',
          1,
          1,
          () => !cancelled,
        );
      else renderer.present(clip.transform.opacity);
      compositeMs += performance.now() - compositingStarted;
    }
    const submitMs = performance.now() - started;
    await renderer.finish(() => !cancelled);
    return {
      submitMs,
      completedMs: performance.now() - started,
      decodeMs,
      rasterMs,
      effectMs,
      compositeMs,
    };
  } finally {
    for (const lease of leases) lease.release();
  }
}
async function encode(mode: AdaptiveMode) {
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
      scope.postMessage({ id: 0, operation: 'encode', frame });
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
    for (const source of sources) source.lane.invalidate();
    scope.postMessage({ id: data.id, cancelled: true });
    return;
  }
  if (busy) {
    scope.postMessage({ id: data.id, error: 'One active heavy composition request is permitted.' });
    return;
  }
  busy = true;
  try {
    if (data.kind === 'probe') scope.postMessage({ id: data.id, probe: await probe() });
    else if (data.kind === 'prepare')
      scope.postMessage({ id: data.id, prepared: await prepare(data) });
    else if (data.kind === 'dispose') scope.postMessage({ id: data.id, released: await release() });
    else if (data.kind === 'encode') {
      const result = await encode(data.mode);
      scope.postMessage(
        { id: data.id, encoded: result },
        result.referenceFrames.map((f) => f.pixels.buffer),
      );
    } else if (data.kind === 'frame') {
      scope.postMessage({ id: 0, operation: 'preview', frame: data.sourceFrame });
      const timing = await draw(data.mode, data.progress, data.sourceFrame, data.prefetchNext),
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
    scope.postMessage({ id: data.id, error: String(error), released: await release() });
  } finally {
    busy = false;
  }
};
