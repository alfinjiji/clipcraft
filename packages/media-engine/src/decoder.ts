import {
  Input,
  MP4,
  WEBM,
  WAVE,
  MP3,
  VideoSampleSink,
  AudioSampleSink,
  EncodedPacketSink,
} from 'mediabunny';
import type { InputVideoTrack, InputAudioTrack, VideoSample } from 'mediabunny';
import { toMicroseconds, compare, sub, add, decimalTime } from '@clipcraft/project-schema';
import type { Asset, Stream, Rational } from '@clipcraft/project-schema';
import { boundedSource, checkVideoSize, checkVideoColor, IMPORT_LIMITS } from './import-policy';

export interface PcmBlock {
  timestamp: number;
  sampleRate: number;
  planes: Float32Array[];
}
export interface DecodedImage {
  bitmap: ImageBitmap;
  timestamp: number;
  duration: number;
  width: number;
  height: number;
}
export interface DecoderStats {
  inputs: number;
  openedInputs: number;
  disposedInputs: number;
  openedSamples: number;
  closedSamples: number;
  activeOperations: number;
  peakPcmBytes: number;
  cachedPcmBytes: number;
  peakCachedPcmBytes: number;
  cachedVideoBytes: number;
  peakCachedVideoBytes: number;
  cacheBitmapsOpened: number;
  cacheBitmapsClosed: number;
  videoCursorStarts: number;
  videoCursorCloses: number;
  videoCursors: number;
  videoCacheHits: number;
}
interface VideoCursor {
  prefix: string;
  entry: Entry;
  iterator: AsyncGenerator<VideoSample, void, unknown>;
  lastTimestamp: number;
}
interface Entry {
  input: Input;
  video: InputVideoTrack | null;
  audio: InputAudioTrack | null;
  origin: number;
}
/** Immutable purpose/bound: preview may downsample; original always keeps native pixels. */
export function videoRasterDimensions(
  width: number,
  height: number,
  purpose: 'preview' | 'original' = 'preview',
  previewAxis = 960,
) {
  if (
    !Number.isSafeInteger(previewAxis) ||
    previewAxis < 1 ||
    previewAxis > 960 ||
    !Number.isSafeInteger(width) ||
    !Number.isSafeInteger(height) ||
    (purpose !== 'preview' && purpose !== 'original')
  )
    throw new Error('Invalid video raster dimensions, purpose or preview bound.');
  checkVideoSize(width, height);
  const scale = purpose === 'original' ? 1 : Math.min(1, previewAxis / Math.max(width, height));
  return {
    width: Math.max(1, Math.round(width * scale)),
    height: Math.max(1, Math.round(height * scale)),
  };
}
/** Called serially by the worker. Samples belong to this adapter; returned bitmaps/PCM to its caller. */
export class MediaDecoder {
  constructor(
    private readonly resolution: 'preview' | 'original' = 'preview',
    private readonly previewRasterAxis = 960,
    private readonly videoCacheBudget = 64 * 1024 ** 2,
  ) {
    videoRasterDimensions(1, 1, resolution, previewRasterAxis);
    if (
      !Number.isSafeInteger(videoCacheBudget) ||
      videoCacheBudget < 4 * 1024 ** 2 ||
      videoCacheBudget > 64 * 1024 ** 2
    )
      throw new Error('Invalid video-cache budget.');
  }
  private entries = new Map<string, Entry>();
  private pcm = new Map<string, { blocks: PcmBlock[]; bytes: number }>();
  private images = new Map<string, { image: DecodedImage; bytes: number }>();
  private cursors = new Set<VideoCursor>();
  private videoSurface: OffscreenCanvas | null = null;
  readonly stats: DecoderStats = {
    inputs: 0,
    openedInputs: 0,
    disposedInputs: 0,
    openedSamples: 0,
    closedSamples: 0,
    activeOperations: 0,
    peakPcmBytes: 0,
    cachedPcmBytes: 0,
    peakCachedPcmBytes: 0,
    cachedVideoBytes: 0,
    peakCachedVideoBytes: 0,
    cacheBitmapsOpened: 0,
    cacheBitmapsClosed: 0,
    videoCursorStarts: 0,
    videoCursorCloses: 0,
    videoCursors: 0,
    videoCacheHits: 0,
  };
  private closeCursor(cursor: VideoCursor) {
    if (!this.cursors.delete(cursor)) return;
    // return() synchronously marks the upstream pump ended and closes queued native samples.
    // Its decoder closes asynchronously; Input disposal / worker termination also cancels I/O.
    void cursor.iterator.return().catch(() => {});
    this.stats.videoCursorCloses++;
    this.stats.videoCursors = this.cursors.size;
  }
  private async entry(asset: Asset, blob: Blob): Promise<Entry> {
    const key = `${asset.id}:${asset.hash}`;
    let entry = this.entries.get(key);
    if (entry) {
      this.entries.delete(key);
      this.entries.set(key, entry);
      return entry;
    }
    if (!blob.size || blob.size !== asset.byteLength || blob.size > IMPORT_LIMITS.fileBytes)
      throw new Error(
        'Media bytes exceed the budget or do not match the asset. Relink the original.',
      );
    if (this.entries.size >= 6) {
      const first = this.entries.entries().next().value;
      if (first) {
        for (const cursor of this.cursors) if (cursor.entry === first[1]) this.closeCursor(cursor);
        first[1].input.dispose();
        this.entries.delete(first[0]);
        this.stats.disposedInputs++;
      }
    }
    const input = new Input({ source: boundedSource(blob), formats: [MP4, WEBM, WAVE, MP3] });
    try {
      const primaryVideo = await input.getPrimaryVideoTrack(),
        primaryAudio = await input.getPrimaryAudioTrack();
      const firsts = await Promise.all([
        primaryVideo?.getFirstTimestamp(),
        primaryAudio?.getFirstTimestamp(),
      ]);
      const video = asset.streams.some((s) => s.kind === 'video') ? primaryVideo : null,
        audio = asset.streams.some((s) => s.kind === 'audio') ? primaryAudio : null;
      if (
        video &&
        (!['vp8', 'avc'].includes((await video.getCodec()) ?? '') || !(await video.canDecode()))
      )
        throw new Error('Video codec is unavailable. Use qualified VP8/WebM or H.264/MP4.');
      if (
        audio &&
        (!['opus', 'pcm-s16', 'aac', 'mp3'].includes((await audio.getCodec()) ?? '') ||
          !(await audio.canDecode()))
      )
        throw new Error('Audio codec is unavailable. Use qualified AAC, MP3, Opus or PCM WAV.');
      if (video) {
        const width = await video.getDisplayWidth(),
          height = await video.getDisplayHeight();
        checkVideoSize(width, height);
        const terminal = await new EncodedPacketSink(video).getPacket(Infinity, {
          metadataOnly: true,
        });
        if (!terminal || terminal.duration <= 0)
          throw new Error(
            'Video has an ambiguous final-frame duration. Use MP4 with explicit durations or CFR WebM.',
          );
        const config = await video.getDecoderConfig();
        if (config?.codedWidth && config.codedHeight)
          checkVideoSize(config.codedWidth, config.codedHeight);
        checkVideoColor(config?.colorSpace);
      }
      if (
        audio &&
        ((await audio.getNumberOfChannels()) > 2 ||
          ![44100, 48000].includes(await audio.getSampleRate()))
      )
        throw new Error('Only bounded mono/stereo audio is supported.');
      entry = {
        input,
        video,
        audio,
        origin: Math.min(0, ...firsts.filter((v): v is number => v !== undefined)),
      };
      this.entries.set(key, entry);
      this.stats.openedInputs++;
      this.stats.inputs = this.entries.size;
      return entry;
    } catch (e) {
      input.dispose();
      throw e;
    }
  }
  async video(asset: Asset, stream: Stream, blob: Blob, time: Rational): Promise<DecodedImage> {
    if (
      stream.kind !== 'video' ||
      compare(time, stream.start) < 0 ||
      compare(time, add(stream.start, stream.duration)) >= 0
    )
      throw new Error('Video request is outside the selected stream.');
    let activeCursor: VideoCursor | undefined;
    this.stats.activeOperations++;
    try {
      const entry = await this.entry(asset, blob);
      if (!entry.video) throw new Error('Selected video stream is missing. Relink the original.');
      // Demux APIs use seconds; keep the exact rational boundary until this conversion.
      // Quantizing to microseconds before packet lookup can select the preceding CFR frame.
      // Cancel AAC's common-origin offset exactly before crossing the finite-seconds API.
      // Adding/subtracting the offset as floats can select a preceding presentation packet.
      const native = add(time, decimalTime(entry.origin));
      const nativeTime = Number(native.num) / Number(native.den);
      const packetSink = new EncodedPacketSink(entry.video);
      const packet = await packetSink.getPacket(nativeTime, {
        metadataOnly: true,
      });
      if (!packet) throw new Error('No presentation packet at the requested video time.');
      const rasterIdentity = this.resolution === 'original' ? 'native' : this.previewRasterAxis;
      const prefix =
        JSON.stringify([asset.id, asset.hash, stream.id, this.resolution, rasterIdentity]) + ':';
      const key = prefix + Math.round(packet.timestamp * 1e6);
      let cached = this.images.get(key);
      if (!cached) {
        // A forward playback request resumes its native decoder instead of repeatedly
        // decoding the same keyframe prefix. Keep only two cursors for the two-layer budget.
        // A larger forward gap must not restart the same long keyframe prefix after
        // a slow frame. Restart only when a nearer keyframe makes the jump cheaper.
        // Exact packet identity and the scaled-image LRU still select the returned frame.
        let cursor = [...this.cursors]
          .filter((c) => c.prefix === prefix && packet.timestamp > c.lastTimestamp)
          .sort((a, b) => b.lastTimestamp - a.lastTimestamp)[0];
        if (cursor && packet.timestamp - cursor.lastTimestamp > 0.5) {
          const keyPacket = await packetSink.getKeyPacket(nativeTime, { metadataOnly: true });
          if (keyPacket && keyPacket.timestamp > cursor.lastTimestamp) cursor = undefined;
        }
        if (!cursor) {
          if (this.cursors.size >= 2) this.closeCursor(this.cursors.values().next().value!);
          cursor = {
            prefix,
            entry,
            iterator: new VideoSampleSink(entry.video).samples(nativeTime),
            lastTimestamp: packet.timestamp,
          };
          this.cursors.add(cursor);
          this.stats.videoCursorStarts++;
          this.stats.videoCursors = this.cursors.size;
        } else {
          this.cursors.delete(cursor);
          this.cursors.add(cursor);
        }
        activeCursor = cursor;
        // Native iteration predecodes ahead. Convert only the requested presentation
        // sample: 60 FPS sources on a 30 FPS sequence do not need 60 scaled bitmaps/s.
        while (!this.images.has(key)) {
          const next = await cursor.iterator.next();
          if (next.done) {
            this.closeCursor(cursor);
            break;
          }
          const sample = next.value;
          cursor.lastTimestamp = sample.timestamp;
          this.stats.openedSamples++;
          try {
            checkVideoSize(sample.displayWidth, sample.displayHeight);
            if (Math.round(sample.timestamp * 1e6) !== Math.round(packet.timestamp * 1e6)) {
              if (sample.timestamp > packet.timestamp)
                throw new Error('Decoded PTS skipped the requested presentation packet.');
              continue;
            }
            const { width, height } = videoRasterDimensions(
              sample.displayWidth,
              sample.displayHeight,
              this.resolution,
              this.previewRasterAxis,
            );
            if (width * height * 4 > this.videoCacheBudget)
              throw new Error('Decoded video frame exceeds its configured cache budget.');
            // Reuse one worker canvas/context instead of allocating a GPU surface for
            // every source frame. transferToImageBitmap gives each cache entry ownership.
            const canvas = (this.videoSurface ??= new OffscreenCanvas(width, height));
            if (canvas.width !== width) canvas.width = width;
            if (canvas.height !== height) canvas.height = height;
            const context = canvas.getContext('2d');
            if (!context) throw new Error('Worker Canvas 2D is unavailable.');
            context.resetTransform();
            context.clearRect(0, 0, width, height);
            sample.draw(context, 0, 0, width, height);
            const image = {
              bitmap: canvas.transferToImageBitmap(),
              timestamp: sample.timestamp - entry.origin,
              duration: sample.duration,
              width,
              height,
            };
            const imageKey = prefix + Math.round(sample.timestamp * 1e6),
              bytes = width * height * 4;
            const existing = this.images.get(imageKey);
            if (existing) {
              existing.image.bitmap.close();
              this.stats.cacheBitmapsClosed++;
              this.stats.cachedVideoBytes -= existing.bytes;
              this.images.delete(imageKey);
            }
            while (
              this.stats.cachedVideoBytes + bytes > this.videoCacheBudget ||
              this.images.size >= 12
            ) {
              const oldest = this.images.entries().next().value;
              if (!oldest) break;
              oldest[1].image.bitmap.close();
              this.stats.cacheBitmapsClosed++;
              this.stats.cachedVideoBytes -= oldest[1].bytes;
              this.images.delete(oldest[0]);
            }
            this.images.set(imageKey, { image, bytes });
            this.stats.cacheBitmapsOpened++;
            this.stats.cachedVideoBytes += bytes;
            this.stats.peakCachedVideoBytes = Math.max(
              this.stats.peakCachedVideoBytes,
              this.stats.cachedVideoBytes,
            );
          } finally {
            sample.close();
            this.stats.closedSamples++;
          }
        }
        cached = this.images.get(key);
      } else {
        this.stats.videoCacheHits++;
      }
      if (!cached)
        throw new Error(
          'Decoded PTS does not match the requested presentation packet. Use qualified media.',
        );
      this.images.delete(key);
      this.images.set(key, cached);
      return { ...cached.image, bitmap: await createImageBitmap(cached.image.bitmap) };
    } catch (error) {
      if (activeCursor) this.closeCursor(activeCursor);
      throw error;
    } finally {
      this.stats.activeOperations--;
    }
  }
  async audio(
    asset: Asset,
    stream: Stream,
    blob: Blob,
    start: Rational,
    end: Rational,
  ): Promise<PcmBlock[]> {
    if (
      stream.kind !== 'audio' ||
      compare(start, end) >= 0 ||
      toMicroseconds(sub(end, start)) > 1_000_100
    )
      throw new Error('Invalid bounded audio request.');
    if (compare(start, stream.start) < 0 || compare(end, add(stream.start, stream.duration)) > 0)
      throw new Error('Audio request is outside stream coverage.');
    this.stats.activeOperations++;
    try {
      const entry = await this.entry(asset, blob);
      if (!entry.audio) throw new Error('Selected audio stream is missing. Relink the original.');
      const origin = Number(stream.start.num) / Number(stream.start.den);
      const coverageEnd =
        Number(add(stream.start, stream.duration).num) /
        Number(add(stream.start, stream.duration).den);
      const from = toMicroseconds(start) / 1e6,
        until = toMicroseconds(end) / 1e6;
      const first = Math.max(0, Math.floor(from - origin)),
        last = Math.max(first, Math.floor(until - origin));
      const blocks: PcmBlock[] = [];
      for (let window = first; window <= last; window++) {
        const windowStart = origin + window;
        if (windowStart >= coverageEnd) break;
        const key = `${asset.id}:${asset.hash}:${stream.id}:${window}`;
        let cached = this.pcm.get(key);
        if (!cached) {
          const windowEnd = Math.min(windowStart + 1 + 1 / stream.sampleRate, coverageEnd);
          // Fixed source windows make seek/chunk size independent. Opus requires decoder history;
          // 200 ms exceeds its 80 ms minimum pre-roll. Never decode an unbounded asset prefix.
          const decoded = await this.audioWindow(
            entry,
            Math.max(origin, windowStart - 0.2),
            windowEnd,
          );
          const kept = decoded.filter(
            (b) =>
              b.timestamp + b.planes[0]!.length / b.sampleRate > windowStart &&
              b.timestamp < windowEnd,
          );
          const bytes = kept.reduce(
            (sum, b) => sum + b.planes.reduce((n, p) => n + p.byteLength, 0),
            0,
          );
          while (this.stats.cachedPcmBytes + bytes > 8 * 1024 * 1024 || this.pcm.size >= 12) {
            const oldest = this.pcm.entries().next().value;
            if (!oldest) break;
            this.pcm.delete(oldest[0]);
            this.stats.cachedPcmBytes -= oldest[1].bytes;
          }
          cached = { blocks: kept, bytes };
          this.pcm.set(key, cached);
          this.stats.cachedPcmBytes += bytes;
          this.stats.peakCachedPcmBytes = Math.max(
            this.stats.peakCachedPcmBytes,
            this.stats.cachedPcmBytes,
          );
        } else {
          this.pcm.delete(key);
          this.pcm.set(key, cached);
        }
        for (const b of cached.blocks)
          if (b.timestamp + b.planes[0]!.length / b.sampleRate > from && b.timestamp < until)
            blocks.push(b);
      }
      // Later canonical windows own duplicate boundary packets. Transfers copy cache buffers.
      const unique = new Map(blocks.map((b) => [b.timestamp, b]));
      const output = [...unique.values()]
        .sort((a, b) => a.timestamp - b.timestamp)
        .map((b) => ({ ...b, planes: b.planes.map((p) => p.slice()) }));
      const bytes = output.reduce(
        (sum, b) => sum + b.planes.reduce((n, p) => n + p.byteLength, 0),
        0,
      );
      if (bytes > 2 * 1024 * 1024)
        throw new Error('Decoded audio exceeded the two-MiB request budget.');
      this.stats.peakPcmBytes = Math.max(this.stats.peakPcmBytes, bytes);
      if (!output.length) throw new Error('Audio decoder returned no PCM in declared coverage.');
      return output;
    } finally {
      this.stats.activeOperations--;
    }
  }
  private async audioWindow(entry: Entry, start: number, end: number): Promise<PcmBlock[]> {
    const blocks: PcmBlock[] = [];
    let bytes = 0;
    const iterator = new AudioSampleSink(entry.audio!).samples(
      start + entry.origin,
      end + entry.origin,
    );
    for await (const sample of iterator) {
      this.stats.openedSamples++;
      try {
        if (
          sample.numberOfChannels < 1 ||
          sample.numberOfChannels > 2 ||
          sample.sampleRate > 192000
        )
          throw new Error('Only bounded mono/stereo audio is supported.');
        bytes += sample.numberOfFrames * sample.numberOfChannels * 4;
        if (bytes > 2 * 1024 * 1024)
          throw new Error('Decoded audio window exceeded its two-MiB budget.');
        const planes = Array.from({ length: sample.numberOfChannels }, (_, planeIndex) => {
          const plane = new Float32Array(sample.numberOfFrames);
          sample.copyTo(plane, { planeIndex, format: 'f32-planar' });
          return plane;
        });
        blocks.push({
          timestamp: sample.timestamp - entry.origin,
          sampleRate: sample.sampleRate,
          planes,
        });
      } finally {
        sample.close();
        this.stats.closedSamples++;
      }
    }
    if (!blocks.length) throw new Error('Audio decoder returned no PCM in declared coverage.');
    return blocks;
  }
  dispose() {
    for (const cursor of this.cursors) this.closeCursor(cursor);
    if (this.videoSurface) {
      this.videoSurface.width = 1;
      this.videoSurface.height = 1;
      this.videoSurface = null;
    }
    for (const entry of this.entries.values()) {
      entry.input.dispose();
      this.stats.disposedInputs++;
    }
    this.entries.clear();
    this.stats.inputs = 0;
    this.pcm.clear();
    this.stats.cachedPcmBytes = 0;
    for (const cached of this.images.values()) {
      cached.image.bitmap.close();
      this.stats.cacheBitmapsClosed++;
    }
    this.images.clear();
    this.stats.cachedVideoBytes = 0;
  }
}
