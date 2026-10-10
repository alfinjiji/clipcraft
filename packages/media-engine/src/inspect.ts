import {
  Input,
  BlobSource,
  MP4,
  WEBM,
  WAVE,
  VideoSampleSink,
  AudioSampleSink,
  EncodedPacketSink,
} from 'mediabunny';
import { decimalTime, sub, compare, ZERO, ONE } from '@clipcraft/project-schema';
import type { Asset, Stream } from '@clipcraft/project-schema';
export async function inspectMedia(file: File, id: string): Promise<Asset> {
  if (!file.size || file.size > 10 * 1024 * 1024)
    throw new Error('Imports are limited to nonempty video/audio files ≤10 MiB.');
  const input = new Input({ source: new BlobSource(file), formats: [MP4, WEBM, WAVE] });
  try {
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    if (!video && !audio) throw new Error('No supported video/audio stream.');
    const streams: Stream[] = [];
    const firsts = await Promise.all([video?.getFirstTimestamp(), audio?.getFirstTimestamp()]);
    const origin = Math.min(0, ...firsts.filter((v): v is number => v !== undefined));
    for (const track of [video, audio])
      if (track) {
        const isVideo = track === video;
        const start = decimalTime((await track.getFirstTimestamp()) - origin);
        const end = decimalTime((await track.computeDuration()) - origin);
        const duration = sub(end, start);
        if (compare(duration, ZERO) <= 0) throw new Error('No positive stream duration.');
        if (Number(end.num) / Number(end.den) > 600)
          throw new Error('Media is limited to 1080p and 10 minutes.');
        const codec = await track.getCodecParameterString();
        if (!codec) throw new Error('Unknown codec.');
        let width = 0,
          height = 0,
          rotation = 0,
          sampleRate = 0,
          channels = 0;
        if (isVideo && video) {
          width = await video.getDisplayWidth();
          height = await video.getDisplayHeight();
          // Reject container dimensions before allocating a native decoder/sample.
          if (width > 1920 || height > 1080)
            throw new Error('Media is limited to 1080p and 10 minutes.');
          rotation = await video.getRotation();
          const config = await video.getDecoderConfig();
          const color = config?.colorSpace;
          if (
            (color?.primaries && !['bt709', 'smpte170m'].includes(color.primaries)) ||
            (color?.transfer && !['bt709', 'smpte170m', 'iec61966-2-1'].includes(color.transfer)) ||
            (color?.matrix && !['bt709', 'smpte170m', 'rgb'].includes(color.matrix))
          )
            throw new Error('HDR/wide-gamut input is outside this release.');
          if (!['vp8', 'avc'].includes((await video.getCodec()) ?? ''))
            throw new Error('Preview supports qualified VP8/WebM or H.264/MP4 video only.');
          if (!(await video.canDecode()))
            throw new Error('This browser cannot decode the selected video.');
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
            } finally {
              sample?.close();
            }
          }
        }
        if (!isVideo && audio) {
          sampleRate = await audio.getSampleRate();
          channels = await audio.getNumberOfChannels();
          if (channels > 2) throw new Error('Only mono/stereo audio is supported.');
          if (![44100, 48000].includes(sampleRate))
            throw new Error(
              'Preview supports qualified 44.1/48 kHz audio. Resample locally before import.',
            );
          const audioCodec = (await audio.getCodec()) ?? '';
          if (audioCodec !== 'opus' && audioCodec !== 'pcm-s16')
            throw new Error(
              'Preview supports Opus or signed 16-bit PCM WAV audio. AAC/MP3 are unqualified; convert locally to a supported format.',
            );
          if (!(await audio.canDecode()))
            throw new Error('This browser cannot decode the selected audio.');
          const sample = await new AudioSampleSink(audio).getSample(
            await audio.getFirstTimestamp(),
          );
          try {
            if (!sample) throw new Error('Audio decoder returned no samples.');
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
    // Bounded ≤10 MiB read in the import worker, never a large-file path.
    const hash = Array.from(
      new Uint8Array(await crypto.subtle.digest('SHA-256', await file.arrayBuffer())),
      (b) => b.toString(16).padStart(2, '0'),
    ).join('');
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
  } finally {
    input.dispose();
  }
}
