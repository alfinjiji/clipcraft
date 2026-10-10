import {
  Input,
  BlobSource,
  MP4,
  WEBM,
  WAVE,
  VideoSampleSink,
  AudioSampleSink,
  Output,
  BufferTarget,
  VideoSampleSource,
  AudioSampleSource,
  VideoSample,
  AudioSample,
  WebMOutputFormat,
  Mp4OutputFormat,
  canEncodeAudio,
} from 'mediabunny';

/** Original deterministic lab media. This module is never imported by the editor. */
export async function previewFixture(
  codec: 'vp8' | 'avc',
  audio: boolean,
  vfr: boolean,
): Promise<Blob> {
  const target = new BufferTarget();
  const output = new Output({
    target,
    format: codec === 'vp8' ? new WebMOutputFormat() : new Mp4OutputFormat(),
  });
  const video = new VideoSampleSource({ codec, bitrate: 400_000 });
  const sound = audio ? new AudioSampleSource({ codec: 'opus', bitrate: 96_000 }) : null;
  const fps = codec === 'vp8' ? 24 : 30;
  output.addVideoTrack(video, vfr ? {} : { frameRate: fps });
  if (sound) output.addAudioTrack(sound);
  try {
    await output.start();
    const canvas = new OffscreenCanvas(vfr ? 160 : 320, vfr ? 90 : 180);
    const context = canvas.getContext('2d')!;
    const times = vfr
      ? [0, 0.04, 0.16, 0.24, 0.44, 0.5, 0.75, 1, 1.2, 1.6, 2, 2.1, 2.8, 3]
      : Array.from({ length: fps * 3 + 1 }, (_, i) => i / fps);
    for (let i = 0; i < times.length - 1; i++) {
      const t = times[i]!;
      context.fillStyle = ['#ee2222', '#22dd22', '#2222ee'][Math.floor(t)]!;
      context.fillRect(0, 0, canvas.width, canvas.height);
      context.fillStyle = '#ffffff';
      context.fillRect(4 + (i % 12) * 10, canvas.height - 14, 6, 6);
      const frame = new VideoSample(canvas, { timestamp: t, duration: times[i + 1]! - t });
      try {
        await video.add(frame, { keyFrame: i === 0 || t === 1 || t === 2 });
      } finally {
        frame.close();
      }
    }
    if (sound)
      for (let chunk = 0; chunk < 30; chunk++) {
        const pcm = new Float32Array(4800 * 2);
        for (let i = 0; i < 4800; i++)
          for (let channel = 0; channel < 2; channel++) {
            const k = chunk * 4800 + i;
            // Tone onset at exactly one second aligns with the red-to-green cut.
            pcm[channel * 4800 + i] =
              k >= 48000 ? 0.2 * Math.sin((k * 2 * Math.PI * (channel ? 660 : 440)) / 48000) : 0;
          }
        const sample = new AudioSample({
          data: pcm,
          format: 'f32-planar',
          numberOfChannels: 2,
          sampleRate: 48000,
          timestamp: chunk / 10,
        });
        try {
          await sound.add(sample);
        } finally {
          sample.close();
        }
      }
    video.close();
    sound?.close();
    await output.finalize();
    if (!target.buffer) throw new Error('Fixture finalization failed.');
    return new Blob([target.buffer], { type: codec === 'vp8' ? 'video/webm' : 'video/mp4' });
  } catch (e) {
    await output.cancel();
    throw e;
  }
}

export function waveFixture(channels: 1 | 2, rate: number): Blob {
  const frames = rate * 3;
  const bytes = new ArrayBuffer(44 + frames * channels * 2);
  const view = new DataView(bytes);
  const tag = (offset: number, value: string) => {
    for (let i = 0; i < value.length; i++) view.setUint8(offset + i, value.charCodeAt(i));
  };
  tag(0, 'RIFF');
  view.setUint32(4, bytes.byteLength - 8, true);
  tag(8, 'WAVE');
  tag(12, 'fmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, channels, true);
  view.setUint32(24, rate, true);
  view.setUint32(28, rate * channels * 2, true);
  view.setUint16(32, channels * 2, true);
  view.setUint16(34, 16, true);
  tag(36, 'data');
  view.setUint32(40, frames * channels * 2, true);
  for (let k = 0; k < frames; k++)
    for (let c = 0; c < channels; c++)
      view.setInt16(
        44 + (k * channels + c) * 2,
        k >= rate ? Math.round(6553 * Math.sin((k * 2 * Math.PI * (c ? 660 : 440)) / rate)) : 0,
        true,
      );
  return new Blob([bytes], { type: 'audio/wav' });
}

export async function qualify(blob: Blob) {
  const input = new Input({ source: new BlobSource(blob), formats: [MP4, WEBM, WAVE] });
  let closedVideo = 0,
    closedAudio = 0;
  try {
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    const frames = [];
    if (video) {
      const sink = new VideoSampleSink(video);
      for (const time of [0, 0.05, 0.18, 0.9, 1, 1.5, 2, 2.95, 0.16]) {
        const frame = await sink.getSample(time);
        if (!frame) throw new Error('Missing decoded frame.');
        try {
          const canvas = new OffscreenCanvas(160, 90);
          const ctx = canvas.getContext('2d')!;
          frame.draw(ctx, 0, 0, 160, 90);
          frames.push({
            requested: time,
            pts: frame.timestamp,
            duration: frame.duration,
            pixel: Array.from(ctx.getImageData(80, 40, 1, 1).data),
          });
        } finally {
          frame.close();
          closedVideo++;
        }
      }
    }
    const pcm = [];
    if (audio) {
      const sink = new AudioSampleSink(audio);
      for (const time of [0.5, 1.1, 2.5, 0]) {
        const sample = await sink.getSample(time);
        if (!sample) throw new Error('Missing decoded audio.');
        try {
          const plane = new Float32Array(sample.numberOfFrames);
          sample.copyTo(plane, { planeIndex: 0, format: 'f32-planar' });
          pcm.push({
            requested: time,
            pts: sample.timestamp,
            duration: sample.duration,
            channels: sample.numberOfChannels,
            sampleRate: sample.sampleRate,
            peak: Math.max(...plane.map(Math.abs)),
          });
        } finally {
          sample.close();
          closedAudio++;
        }
      }
    }
    return {
      video: video
        ? {
            codec: await video.getCodecParameterString(),
            supported: await video.canDecode(),
            first: await video.getFirstTimestamp(),
            end: await video.computeDuration(),
            width: await video.getDisplayWidth(),
            height: await video.getDisplayHeight(),
          }
        : null,
      audio: audio
        ? {
            codec: await audio.getCodecParameterString(),
            supported: await audio.canDecode(),
            first: await audio.getFirstTimestamp(),
            end: await audio.computeDuration(),
          }
        : null,
      frames,
      pcm,
      closedVideo,
      closedAudio,
      inputDisposed: true,
      aacEncoder: await canEncodeAudio('aac', {
        sampleRate: 48000,
        numberOfChannels: 2,
        bitrate: 96000,
      }),
    };
  } finally {
    input.dispose();
  }
}
