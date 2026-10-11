import {
  Output,
  BufferTarget,
  Mp4OutputFormat,
  WebMOutputFormat,
  VideoSampleSource,
  AudioSampleSource,
  VideoSample,
  AudioSample,
  canEncodeVideo,
  canEncodeAudio,
} from 'mediabunny';

self.onmessage = async () => {
  const results = [];
  const audio = {
    aac: await canEncodeAudio('aac', { sampleRate: 48000, numberOfChannels: 2, bitrate: 128000 }),
    opus: await canEncodeAudio('opus', { sampleRate: 48000, numberOfChannels: 2, bitrate: 128000 }),
  };
  for (const resolution of [720, 1080])
    for (const shape of ['landscape', 'portrait', 'square']) {
      const width = shape === 'portrait' || shape === 'square' ? resolution : (resolution * 16) / 9;
      const height =
        shape === 'landscape' || shape === 'square' ? resolution : (resolution * 16) / 9;
      for (const codec of ['avc', 'vp8', 'vp9'] as const) {
        const bitrate = resolution === 720 ? 5_000_000 : 8_000_000;
        const audioCodec = codec === 'avc' ? 'aac' : 'opus';
        const supported = await canEncodeVideo(codec, {
          width,
          height,
          frameRate: 30,
          bitrate,
          latencyMode: 'quality',
        });
        const result = {
          resolution,
          shape,
          width,
          height,
          codec,
          audioCodec,
          bitrate,
          videoSupported: supported,
          audioSupported: audio[audioCodec],
          outputs: [] as { audio: boolean; bytes: ArrayBuffer }[],
          error: '',
        };
        if (supported)
          for (const withAudio of audio[audioCodec] ? [false, true] : [false]) {
            const target = new BufferTarget();
            const output = new Output({
              target,
              format:
                codec === 'avc'
                  ? new Mp4OutputFormat({ fastStart: false })
                  : new WebMOutputFormat(),
            });
            const video = new VideoSampleSource({ codec, bitrate, latencyMode: 'quality' });
            const sound = withAudio
              ? new AudioSampleSource({ codec: audioCodec, bitrate: 128000 })
              : null;
            output.addVideoTrack(video, { frameRate: 30 });
            if (sound) output.addAudioTrack(sound);
            try {
              await output.start();
              const canvas = new OffscreenCanvas(width, height),
                context = canvas.getContext('2d')!;
              for (let frame = 0; frame < 30; frame++) {
                context.fillStyle = frame < 15 ? '#ff0000' : '#0000ff';
                context.fillRect(0, 0, width, height);
                const sample = new VideoSample(canvas, { timestamp: frame / 30, duration: 1 / 30 });
                try {
                  await video.add(sample, { keyFrame: frame === 0 });
                } finally {
                  sample.close();
                }
                if (sound && frame % 15 === 0) {
                  const pcm = new Float32Array(24000 * 2);
                  for (let i = 0; i < 24000; i++)
                    pcm[i] = pcm[24000 + i] =
                      0.2 * Math.sin((2 * Math.PI * 440 * (frame * 1600 + i)) / 48000);
                  const sample = new AudioSample({
                    data: pcm,
                    format: 'f32-planar',
                    numberOfChannels: 2,
                    sampleRate: 48000,
                    timestamp: frame / 30,
                  });
                  try {
                    await sound.add(sample);
                  } finally {
                    sample.close();
                  }
                }
              }
              video.close();
              sound?.close();
              await output.finalize();
              if (!target.buffer) throw new Error('No finalized output');
              result.outputs.push({ audio: withAudio, bytes: target.buffer });
            } catch (error) {
              result.error = String(error);
              await output.cancel();
            }
          }
        results.push(result);
      }
    }
  (self as unknown as { postMessage(data: unknown, transfer: Transferable[]): void }).postMessage(
    { audio, results },
    results.flatMap((r) => r.outputs.map((o) => o.bytes)),
  );
};
