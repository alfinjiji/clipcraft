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
import type { InputVideoTrack, InputAudioTrack } from 'mediabunny';
import { toMicroseconds, compare, sub, add, decimalTime } from '@clipcraft/project-schema';
import type { Asset, Stream, Rational } from '@clipcraft/project-schema';
import { boundedSource, checkVideoSize, IMPORT_LIMITS } from './import-policy';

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
}
interface Entry {
  input: Input;
  video: InputVideoTrack | null;
  audio: InputAudioTrack | null;
  origin: number;
}
/** Called serially by the worker. Samples belong to this adapter; returned bitmaps/PCM to its caller. */
export class MediaDecoder {
  private entries = new Map<string, Entry>();
  private pcm = new Map<string, { blocks: PcmBlock[]; bytes: number }>();
  private images = new Map<string, { image: DecodedImage; bytes: number }>();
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
  };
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
        const color = (await video.getDecoderConfig())?.colorSpace;
        const config = await video.getDecoderConfig();
        if (config?.codedWidth && config.codedHeight)
          checkVideoSize(config.codedWidth, config.codedHeight);
        if (
          (color?.primaries && !['bt709', 'smpte170m'].includes(color.primaries)) ||
          (color?.transfer && !['bt709', 'smpte170m', 'iec61966-2-1'].includes(color.transfer)) ||
          (color?.matrix && !['bt709', 'smpte170m', 'rgb'].includes(color.matrix))
        )
          throw new Error('HDR/wide-gamut input is outside this preview release.');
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
      const packet = await new EncodedPacketSink(entry.video).getPacket(nativeTime, {
        metadataOnly: true,
      });
      if (!packet) throw new Error('No presentation packet at the requested video time.');
      const prefix = `${asset.id}:${asset.hash}:${stream.id}:`;
      const key = prefix + Math.round(packet.timestamp * 1e6);
      let cached = this.images.get(key);
      if (!cached) {
        // Cache at most six natural presentation frames per bounded lookahead. Close native
        // samples immediately; the global bitmap LRU owns ≤64 MiB / 12 decoded images.
        let count = 0;
        const maxFrames = Math.max(
          1,
          Math.min(6, Math.floor((32 * 1024 * 1024) / (stream.width * stream.height * 4))),
        );
        for await (const sample of new VideoSampleSink(entry.video).samples(
          nativeTime,
          nativeTime + 0.2,
        )) {
          this.stats.openedSamples++;
          try {
            checkVideoSize(sample.displayWidth, sample.displayHeight);
            const scale = Math.min(1, 960 / Math.max(sample.displayWidth, sample.displayHeight));
            const width = Math.max(1, Math.round(sample.displayWidth * scale)),
              height = Math.max(1, Math.round(sample.displayHeight * scale));
            const canvas = new OffscreenCanvas(width, height),
              context = canvas.getContext('2d');
            if (!context) throw new Error('Worker Canvas 2D is unavailable.');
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
              this.stats.cachedVideoBytes + bytes > 64 * 1024 * 1024 ||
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
          if (++count >= maxFrames) break;
        }
        cached = this.images.get(key);
      }
      if (!cached)
        throw new Error(
          'Decoded PTS does not match the requested presentation packet. Use qualified media.',
        );
      this.images.delete(key);
      this.images.set(key, cached);
      return { ...cached.image, bitmap: await createImageBitmap(cached.image.bitmap) };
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
