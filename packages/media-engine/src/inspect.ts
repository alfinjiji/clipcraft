import { Input, BlobSource, MP4, WEBM, WAVE, MP3 } from 'mediabunny';
import { decimalTime, sub, compare, ZERO, ONE, add } from '@clipcraft/project-schema';
import type { Asset, Stream } from '@clipcraft/project-schema';
export async function inspectMedia(file: File, id: string): Promise<Asset> {
  if (!file.size || file.size > 10 * 1024 * 1024)
    throw new Error('M2 imports are limited to nonempty video/audio files ≤10 MiB.');
  const input = new Input({ source: new BlobSource(file), formats: [MP4, WEBM, WAVE, MP3] });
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
          rotation = await video.getRotation();
          const config = await video.getDecoderConfig();
          const color = config?.colorSpace;
          if (color?.primaries && !['bt709', 'smpte170m'].includes(color.primaries))
            throw new Error('HDR/wide-gamut input is outside this release.');
        }
        if (!isVideo && audio) {
          sampleRate = await audio.getSampleRate();
          channels = await audio.getNumberOfChannels();
          if (channels > 2) throw new Error('Only mono/stereo audio is supported.');
        }
        if (
          width > 1920 ||
          height > 1080 ||
          Number(add(start, duration).num) / Number(add(start, duration).den) > 600
        )
          throw new Error('M2 media is limited to 1080p and 10 minutes.');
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
