/** Actual native source sizing, unchanged-purpose checks and independent RGB downscale reference. */
import { Input, MP4, WEBM, VideoSampleSink } from 'mediabunny';
import type { VideoSample } from 'mediabunny';
import {
  MediaDecoder,
  inspectMedia,
  videoRasterDimensions,
  boundedSource,
} from '@clipcraft/media-engine';
import type { DecodedImage } from '@clipcraft/media-engine';
import {
  createProject,
  sequenceOf,
  defaultTransform,
  rational,
  add,
  decimalTime,
} from '@clipcraft/project-schema';
import { sourceRasterBound } from './m6-source-raster';
import { pixelDifference } from './m6-webgl-reference';

const scope = self as unknown as {
  onmessage:
    ((e: MessageEvent<{ id: number; file: File; width: number; height: number }>) => void) | null;
  postMessage(data: unknown): void;
};
function pixels(image: DecodedImage) {
  const canvas = new OffscreenCanvas(image.width, image.height),
    context = canvas.getContext('2d')!;
  try {
    context.drawImage(image.bitmap, 0, 0);
    return new Uint8Array(context.getImageData(0, 0, image.width, image.height).data.buffer);
  } finally {
    canvas.width = 1;
    canvas.height = 1;
  }
}
scope.onmessage = async ({ data }) => {
  const images: DecodedImage[] = [],
    decoders: MediaDecoder[] = [],
    cases: unknown[] = [];
  let error: string | undefined;
  let input: Input | null = null,
    nativeSample: VideoSample | null = null;
  try {
    const asset = await inspectMedia(data.file, 'raster-source'),
      stream = asset.streams.find((s) => s.kind === 'video')!;
    const sequence = sequenceOf(
      createProject('raster-reference', 'sequence', '2026-10-13T00:00:00.000Z'),
    );
    sequence.width = data.width;
    sequence.height = data.height;
    const scale = 240 / Math.min(data.width, data.height),
      gw = Math.round(data.width * scale),
      gh = Math.round(data.height * scale);
    const decode = async (purpose: 'preview' | 'original', bound?: number) => {
      const decoder =
        bound === undefined ? new MediaDecoder(purpose) : new MediaDecoder(purpose, bound);
      decoders.push(decoder);
      const image = await decoder.video(asset, stream, data.file, rational(14, 30));
      images.push(image);
      const expected = videoRasterDimensions(stream.width, stream.height, purpose, bound ?? 960);
      if (image.width !== expected.width || image.height !== expected.height)
        throw new Error('Native source dimensions mismatch');
      return { decoder, image };
    };
    input = new Input({ source: boundedSource(data.file), formats: [MP4, WEBM] });
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    if (!video) throw new Error('Independent native video track unavailable');
    const firsts = await Promise.all([video.getFirstTimestamp(), audio?.getFirstTimestamp()]);
    const origin = Math.min(0, ...firsts.filter((t): t is number => t !== undefined));
    const nativeTime = add(rational(14, 30), decimalTime(origin));
    nativeSample = await new VideoSampleSink(video).getSample(
      Number(nativeTime.num) / Number(nativeTime.den),
    );
    if (!nativeSample) throw new Error('Independent native sample unavailable');
    const original = await decode('original'),
      explicitOriginal = await decode('original', 427);
    if (Math.abs(nativeSample.timestamp - origin - original.image.timestamp) > 0.000001)
      throw new Error('Independent native PTS differs');
    const originalDiff = pixelDifference(pixels(original.image), pixels(explicitOriginal.image));
    if (originalDiff.maximum !== 0) throw new Error('Preview bound changed original export pixels');
    cases.push({
      kind: 'original-ignores-preview-bound',
      width: original.image.width,
      height: original.image.height,
      diff: originalDiff,
    });
    const legacy = await decode('preview'),
      explicitLegacy = await decode('preview', 960);
    const defaultDiff = pixelDifference(pixels(legacy.image), pixels(explicitLegacy.image));
    if (defaultDiff.maximum !== 0) throw new Error('Existing default preview changed');
    cases.push({
      kind: 'existing-default-960',
      width: legacy.image.width,
      height: legacy.image.height,
      diff: defaultDiff,
    });
    const transforms = [
      defaultTransform(),
      { ...defaultTransform(), fit: 'cover' as const, rotation: Math.PI / 6 },
      { ...defaultTransform(), scaleX: 2, scaleY: 2 },
      {
        ...defaultTransform(),
        fit: 'cover' as const,
        crop: { left: 0.25, right: 0.25, top: 0, bottom: 0 },
      },
    ];
    for (const transform of transforms) {
      const bound = sourceRasterBound(stream.width, stream.height, sequence, [transform], gw, gh);
      const source = await decode('preview', bound.axis),
        again = await source.decoder.video(asset, stream, data.file, rational(14, 30));
      images.push(again);
      const repeat = pixelDifference(pixels(source.image), pixels(again));
      if (repeat.maximum !== 0 || source.decoder.stats.videoCacheHits < 1)
        throw new Error('Same-purpose cached source differs');
      if (Math.abs(source.image.timestamp - original.image.timestamp) > 0.000001)
        throw new Error('Raster bound changed frame identity');
      const canvas = new OffscreenCanvas(bound.width, bound.height),
        context = canvas.getContext('2d')!;
      try {
        context.drawImage(original.image.bitmap, 0, 0, bound.width, bound.height);
        const expected = new Uint8Array(
            context.getImageData(0, 0, bound.width, bound.height).data.buffer,
          ),
          actual = pixels(source.image);
        const rgbAfterConversionDiff = pixelDifference(actual, expected);
        // Independent native-frame resize uses the decoder's actual order: sample first, RGB conversion at target.
        // Resizing already-converted RGB is a different operator; retain that diagnostic without conflating it.
        const nativeCanvas = new OffscreenCanvas(bound.width, bound.height),
          nc = nativeCanvas.getContext('2d')!;
        nc.translate(bound.width / 2, bound.height / 2);
        if (nativeSample.flip) nc.scale(-1, 1);
        nc.rotate((nativeSample.rotation * Math.PI) / 180);
        const rotated = nativeSample.rotation % 180 !== 0;
        nc.drawImage(
          nativeSample.toCanvasImageSource(),
          -(rotated ? bound.height : bound.width) / 2,
          -(rotated ? bound.width : bound.height) / 2,
          rotated ? bound.height : bound.width,
          rotated ? bound.width : bound.height,
        );
        const nativeExpected = new Uint8Array(
          nc.getImageData(0, 0, bound.width, bound.height).data.buffer,
        );
        const diff = pixelDifference(actual, nativeExpected);
        nativeCanvas.width = 1;
        nativeCanvas.height = 1;
        cases.push({
          kind: 'rgb-after-conversion-diagnostic',
          bound,
          diff: rgbAfterConversionDiff,
        });
        // Approximate spatial preview: independently resized native RGB may quantize differently.
        // All full-grid/CPU maximum-channel <=1 assertions remain unchanged.
        cases.push({
          kind: 'preview-reference-diagnostic',
          bound,
          diff,
          timestamp: source.image.timestamp,
          originalTimestamp: original.image.timestamp,
        });
        if (diff.mean > 1 || diff.maximum > 1)
          throw new Error('Source RGB resize exceeds the added <=1 mean preview target');
        for (let i = 3; i < actual.length; i += 4)
          if (actual[i] !== nativeExpected[i]) throw new Error('Source resize changed alpha');
        cases.push({
          kind: 'independent-original-native-frame-downscale',
          transform,
          bound,
          diff,
          repeat,
          cacheHits: source.decoder.stats.videoCacheHits,
          timestamp: source.image.timestamp,
        });
      } finally {
        canvas.width = 1;
        canvas.height = 1;
      }
    }
  } catch (e) {
    error = String(e);
  } finally {
    nativeSample?.close();
    input?.dispose();
    for (const image of images) image.bitmap.close();
    for (const decoder of decoders) decoder.dispose();
    scope.postMessage({
      id: data.id,
      error,
      cases,
      imagesOpened: images.length,
      imagesClosed: images.length,
      decoders: decoders.map((d) => ({ ...d.stats })),
    });
  }
};
