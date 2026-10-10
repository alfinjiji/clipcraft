import {
  BufferTarget,
  Output,
  VideoSample,
  VideoSampleSource,
  WebMOutputFormat,
  Mp4OutputFormat,
  canEncodeVideo,
} from 'mediabunny';

/** A bounded test generator, not the editor's export pipeline. */
export async function generateFixture(codec: 'vp8' | 'avc' = 'vp8'): Promise<Blob> {
  if (!(await canEncodeVideo(codec, { width: 160, height: 90, frameRate: 10, bitrate: 200_000 })))
    throw new Error(`Fixture encoder unavailable: ${codec}.`);
  const target = new BufferTarget();
  const output = new Output({
    target,
    format: codec === 'vp8' ? new WebMOutputFormat() : new Mp4OutputFormat(),
  });
  const source = new VideoSampleSource({ codec, bitrate: 200_000 });
  output.addVideoTrack(source, { frameRate: 10 });
  try {
    await output.start();
    const canvas = new OffscreenCanvas(160, 90);
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new Error('No 2D fixture canvas.');
    for (let i = 0; i < 10; i++) {
      ctx.fillStyle = '#3366cc';
      ctx.fillRect(0, 0, 160, 90);
      ctx.fillStyle = '#d5ee86';
      ctx.fillRect(8 + i * 12, 70, 8, 8);
      const sample = new VideoSample(canvas, { timestamp: i / 10, duration: 0.1 });
      try {
        await source.add(sample, { keyFrame: i === 0 });
      } finally {
        sample.close();
      }
    }
    source.close();
    await output.finalize();
    if (!target.buffer) throw new Error('Fixture output was not finalized.');
    return new Blob([target.buffer], { type: codec === 'vp8' ? 'video/webm' : 'video/mp4' });
  } catch (error) {
    await output.cancel();
    throw error;
  }
}
