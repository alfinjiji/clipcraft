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
import { decimalTime, sub, compare, ZERO, ONE } from '@clipcraft/project-schema';
import type { Asset, Stream } from '@clipcraft/project-schema';
import {
  boundedSource,
  checkFileSize,
  checkVideoSize,
  hashMedia,
  IMPORT_LIMITS,
  MediaImportFailure,
} from './import-policy';
import type { ProgressCallback } from './import-policy';
export interface InspectOptions {
  videoOnly?: boolean;
  progress?: ProgressCallback;
}
export async function inspectMedia(
  file: File,
  id: string,
  options: InspectOptions = {},
): Promise<Asset> {
  checkFileSize(file.size);
  options.progress?.({ stage: 'inspecting', completedBytes: 0, totalBytes: file.size });
  const input = new Input({ source: boundedSource(file), formats: [MP4, WEBM, WAVE, MP3] });
  try {
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    if (!video && !audio) throw new Error('No supported video/audio stream.');
    const streams: Stream[] = [];
    const firsts = await Promise.all([video?.getFirstTimestamp(), audio?.getFirstTimestamp()]);
    const origin = Math.min(0, ...firsts.filter((v): v is number => v !== undefined));
    const originTime = decimalTime(origin);
    for (const track of [video, options.videoOnly && video ? null : audio])
      if (track) {
        const isVideo = track === video;
        const start = sub(decimalTime(await track.getFirstTimestamp()), originTime);
        const end = sub(decimalTime(await track.computeDuration()), originTime);
        const duration = sub(end, start);
        if (compare(duration, ZERO) <= 0) throw new Error('No positive stream duration.');
        if (Number(end.num) / Number(end.den) > IMPORT_LIMITS.durationSeconds)
          throw new MediaImportFailure(
            'resource',
            'Media exceeds the 24-hour project time limit. Split it locally before import.',
          );
        const codec = await track.getCodecParameterString();
        if (!codec)
          throw new MediaImportFailure(
            isVideo ? 'video' : 'audio',
            `Unknown ${isVideo ? 'video' : 'audio'} codec. Convert locally to a qualified format.`,
            !isVideo && !!video,
          );
        let width = 0,
          height = 0,
          rotation = 0,
          sampleRate = 0,
          channels = 0;
        if (isVideo && video) {
          width = await video.getDisplayWidth();
          height = await video.getDisplayHeight();
          // Reject container dimensions before allocating a native decoder/sample.
          checkVideoSize(width, height);
          rotation = await video.getRotation();
          const config = await video.getDecoderConfig();
          if (config?.codedWidth && config.codedHeight)
            checkVideoSize(config.codedWidth, config.codedHeight);
          const color = config?.colorSpace;
          if (
            (color?.primaries && !['bt709', 'smpte170m'].includes(color.primaries)) ||
            (color?.transfer && !['bt709', 'smpte170m', 'iec61966-2-1'].includes(color.transfer)) ||
            (color?.matrix && !['bt709', 'smpte170m', 'rgb'].includes(color.matrix))
          )
            throw new Error('HDR/wide-gamut input is outside this release.');
          if (!['vp8', 'avc'].includes((await video.getCodec()) ?? ''))
            throw new MediaImportFailure(
              'video',
              `Unsupported video codec ${codec}. Preview supports qualified VP8/WebM or H.264/MP4 video.`,
            );
          if (!(await video.canDecode()))
            throw new MediaImportFailure(
              'video',
              `This browser cannot decode video ${codec} at ${width}×${height}. Convert locally or use a qualified browser.`,
            );
          const sink = new VideoSampleSink(video);
          const terminal = await new EncodedPacketSink(video).getPacket(Infinity, {
            metadataOnly: true,
          });
          if (!terminal || terminal.duration <= 0)
            throw new Error(
              'Video has an ambiguous frame duration. Use MP4 with explicit durations or CFR WebM.',
            );
          for (const time of [
            await video.getFirstTimestamp(),
            (await video.computeDuration()) - 0.000001,
          ]) {
            const sample = await sink.getSample(time);
            try {
              if (!sample || sample.duration <= 0)
                throw new Error(
                  'Video has an ambiguous frame duration. Use MP4 with explicit durations or CFR WebM.',
                );
              checkVideoSize(sample.displayWidth, sample.displayHeight);
            } finally {
              sample?.close();
            }
          }
        }
        if (!isVideo && audio) {
          sampleRate = await audio.getSampleRate();
          channels = await audio.getNumberOfChannels();
          if (channels > 2)
            throw new MediaImportFailure(
              'audio',
              `Audio has ${channels} channels; only mono/stereo is qualified. Downmix locally.`,
              !!video,
            );
          if (![44100, 48000].includes(sampleRate))
            throw new MediaImportFailure(
              'audio',
              `Audio is ${sampleRate} Hz; preview supports qualified 44.1/48 kHz audio. Resample locally before import.`,
              !!video,
            );
          const audioCodec = (await audio.getCodec()) ?? '';
          if (!['opus', 'pcm-s16', 'aac', 'mp3'].includes(audioCodec))
            throw new MediaImportFailure(
              'audio',
              `Unsupported audio codec ${codec}. Use AAC, MP3, Opus or signed 16-bit PCM WAV.`,
              !!video,
            );
          if (!(await audio.canDecode()))
            throw new MediaImportFailure(
              'audio',
              `This browser cannot decode ${codec} audio. Convert locally to PCM WAV or use another qualified browser.`,
              !!video,
            );
          let sample;
          try {
            sample = await new AudioSampleSink(audio).getSample(await audio.getFirstTimestamp());
            if (!sample) throw new Error('Audio decoder returned no samples.');
          } catch (error) {
            throw new MediaImportFailure(
              'audio',
              `Audio ${codec} failed to decode: ${error instanceof Error ? error.message : String(error)}`,
              !!video,
            );
          } finally {
            sample?.close();
          }
        }
        streams.push({
          id: `${id}-${isVideo ? 'video' : 'audio'}`,
          kind: isVideo ? 'video' : 'audio',
          codec,
          start,
          duration,
          width,
          height,
          sampleRate,
          channels,
          rotation,
          pixelAspect: ONE,
          color: 'sdr',
          timing: 'presentation',
          sourceFps: null,
        });
      }
    const hash = await hashMedia(file, options.progress);
    return {
      id,
      name: file.name.slice(0, 1024) || 'Media',
      kind: video ? 'video' : 'audio',
      byteLength: file.size,
      hash,
      streams,
      width: streams.find((s) => s.kind === 'video')?.width ?? 0,
      height: streams.find((s) => s.kind === 'video')?.height ?? 0,
    };
  } catch (error) {
    if (error instanceof MediaImportFailure) throw error;
    if (error instanceof Error && error.name === 'UnsupportedInputFormatError')
      throw new MediaImportFailure(
        'container',
        'Unsupported or unrecognizable container. Choose MP4, WebM, MP3 or WAV; check that the file is complete.',
      );
    throw new MediaImportFailure(
      'corrupt',
      `Media inspection failed: ${error instanceof Error ? error.message : String(error)} Check the original file or convert it locally.`,
    );
  } finally {
    input.dispose();
  }
}
