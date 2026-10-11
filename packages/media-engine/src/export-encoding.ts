import {
  Output,
  StreamTarget,
  BufferTarget,
  Mp4OutputFormat,
  WebMOutputFormat,
  VideoSampleSource,
  AudioSampleSource,
  VideoSample,
  AudioSample,
  canEncodeVideo,
  canEncodeAudio,
  Input,
  MP4,
  WEBM,
  VideoSampleSink,
  AudioSampleSink,
  EncodedPacketSink,
} from 'mediabunny';
import type { StreamTargetChunk, Target } from 'mediabunny';
import { boundedSource } from './import-policy';

export interface ExportProfile {
  format: 'mp4' | 'webm-vp8' | 'webm-vp9';
  width: number;
  height: number;
  fps: 30;
  bitrate: number;
}
export function checkExportProfile(profile: ExportProfile): void {
  if (
    !['mp4', 'webm-vp8', 'webm-vp9'].includes(profile?.format) ||
    profile.fps !== 30 ||
    ![
      [1280, 720],
      [720, 1280],
      [720, 720],
      [1920, 1080],
      [1080, 1920],
      [1080, 1080],
    ].some(([w, h]) => w === profile.width && h === profile.height) ||
    profile.bitrate !== (Math.min(profile.width, profile.height) === 720 ? 5000000 : 8000000)
  )
    throw new Error(
      'Unsupported export configuration. Choose a qualified 720p/1080p 30 FPS profile.',
    );
}
export function encodingOutput(profile: ExportProfile, withAudio: boolean, target: Target) {
  checkExportProfile(profile);
  const output = new Output({
    target,
    format:
      profile.format === 'mp4' ? new Mp4OutputFormat({ fastStart: false }) : new WebMOutputFormat(),
  });
  let encodedFrames = 0,
    submittedFrames = 0,
    peakPendingVideoFrames = 0;
  const video = new VideoSampleSource({
    codec: profile.format === 'mp4' ? 'avc' : profile.format === 'webm-vp8' ? 'vp8' : 'vp9',
    bitrate: profile.bitrate,
    latencyMode: 'quality',
    onEncodedPacket: () => {
      encodedFrames++;
    },
  });
  const audio = withAudio
    ? new AudioSampleSource({ codec: profile.format === 'mp4' ? 'aac' : 'opus', bitrate: 128000 })
    : null;
  output.addVideoTrack(video, { frameRate: 30 });
  if (audio) output.addAudioTrack(audio);
  return {
    output,
    encodedFrames: () => encodedFrames,
    diagnostics: () => ({ encodedFrames, submittedFrames, peakPendingVideoFrames }),
    async video(canvas: OffscreenCanvas, frame: number) {
      submittedFrames++;
      peakPendingVideoFrames = Math.max(peakPendingVideoFrames, submittedFrames - encodedFrames);
      const sample = new VideoSample(canvas, { timestamp: frame / 30, duration: 1 / 30 });
      try {
        await video.add(sample, { keyFrame: frame % 60 === 0 });
      } finally {
        sample.close();
      }
    },
    async audio(left: Float32Array, right: Float32Array, startSample: number) {
      if (!audio) throw new Error('No audio encoder for this job.');
      const planes = new Float32Array(left.length * 2);
      planes.set(left);
      planes.set(right, left.length);
      const sample = new AudioSample({
        data: planes,
        format: 'f32-planar',
        numberOfChannels: 2,
        sampleRate: 48000,
        timestamp: startSample / 48000,
      });
      try {
        await audio.add(sample);
      } finally {
        sample.close();
      }
    },
    async finalize() {
      video.close();
      audio?.close();
      await output.finalize();
    },
  };
}
export async function validateExport(
  file: Blob,
  profile: ExportProfile,
  frames: number,
  withAudio: boolean,
  current: () => boolean = () => true,
) {
  const input = new Input({
    source: boundedSource(file),
    formats: profile.format === 'mp4' ? [MP4] : [WEBM],
  });
  try {
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    if (
      !video ||
      Boolean(audio) !== withAudio ||
      (await video.getDisplayWidth()) !== profile.width ||
      (await video.getDisplayHeight()) !== profile.height ||
      (await video.getCodec()) !==
        (profile.format === 'mp4' ? 'avc' : profile.format === 'webm-vp8' ? 'vp8' : 'vp9')
    )
      throw new Error('Final output tracks do not match the requested configuration.');
    let count = 0;
    const identities = new Set<number>();
    for await (const packet of new EncodedPacketSink(video).packets(undefined, undefined, {
      metadataOnly: true,
    })) {
      if (!current()) throw new Error('Export validation cancelled.');
      const identity = Math.round(packet.timestamp * 30);
      if (
        identity < 0 ||
        identity >= frames ||
        identities.has(identity) ||
        Math.abs(packet.timestamp - identity / 30) > 0.0011
      )
        throw new Error('Invalid output frame timestamps.');
      identities.add(identity);
      count++;
    }
    const duration = await video.computeDuration();
    if (count !== frames || Math.abs(duration - frames / 30) > 0.0011)
      throw new Error('Invalid output frame count or duration.');
    for (const time of [0, (frames - 1) / 30]) {
      const sample = await new VideoSampleSink(video).getSample(time);
      if (!sample) throw new Error('Final output video cannot be decoded.');
      sample.close();
    }
    let audioDuration = 0;
    if (audio) {
      if (
        (await audio.getCodec()) !== (profile.format === 'mp4' ? 'aac' : 'opus') ||
        (await audio.getSampleRate()) !== 48000 ||
        (await audio.getNumberOfChannels()) !== 2
      )
        throw new Error('Invalid output audio configuration.');
      audioDuration = await audio.computeDuration();
      if (Math.abs(audioDuration - duration) > 1 / 30)
        throw new Error('Output audio duration differs by more than one frame.');
      for (const time of [0, Math.max(0, duration - 0.03)]) {
        const sample = await new AudioSampleSink(audio).getSample(time);
        if (!sample) throw new Error('Final output audio cannot be decoded.');
        sample.close();
      }
    }
    return { frames: count, duration, audioDuration, bytes: file.size };
  } finally {
    input.dispose();
  }
}
export async function probeExport(
  profile: ExportProfile,
  withAudio: boolean,
): Promise<{ available: boolean; reason: string }> {
  checkExportProfile(profile);
  if (profile.format === 'webm-vp8')
    return {
      available: false,
      reason: 'VP8 color fidelity has not passed qualification. Choose VP9.',
    };
  const codec = profile.format === 'mp4' ? 'avc' : 'vp9';
  if (
    !(await canEncodeVideo(codec, {
      width: profile.width,
      height: profile.height,
      frameRate: 30,
      bitrate: profile.bitrate,
      latencyMode: 'quality',
    }))
  )
    return { available: false, reason: 'Video encoding is unavailable for this configuration.' };
  if (
    withAudio &&
    !(await canEncodeAudio(profile.format === 'mp4' ? 'aac' : 'opus', {
      sampleRate: 48000,
      numberOfChannels: 2,
      bitrate: 128000,
    }))
  )
    return {
      available: false,
      reason:
        profile.format === 'mp4'
          ? 'AAC encoding is unavailable. Choose WebM to preserve project audio.'
          : 'Opus audio encoding is unavailable.',
    };
  const target = new BufferTarget(),
    encoder = encodingOutput(profile, withAudio, target);
  try {
    await encoder.output.start();
    const canvas = new OffscreenCanvas(profile.width, profile.height),
      context = canvas.getContext('2d')!;
    context.fillStyle = '#3366cc';
    context.fillRect(0, 0, canvas.width, canvas.height);
    for (let frame = 0; frame < 3; frame++) await encoder.video(canvas, frame);
    if (withAudio) await encoder.audio(new Float32Array(4800), new Float32Array(4800), 0);
    await encoder.finalize();
    if (!target.buffer || target.buffer.byteLength > 4 * 1024 * 1024)
      throw new Error('Configuration probe exceeds its output budget.');
    await validateExport(new Blob([target.buffer]), profile, 3, withAudio);
    return { available: true, reason: '' };
  } catch (error) {
    await encoder.output.cancel();
    return {
      available: false,
      reason: error instanceof Error ? error.message : 'Encoding/decoding qualification failed.',
    };
  }
}
export const exportDirectory = () =>
  navigator.storage
    .getDirectory()
    .then((root) => root.getDirectoryHandle('clipcraft-exports-v1', { create: true }));
export const validExportId = (id: string) =>
  /^[a-f0-9]{8}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{4}-[a-f0-9]{12}$/.test(id);
export async function removeExport(id: string) {
  if (!validExportId(id)) throw new Error('Invalid export ID.');
  try {
    await (await exportDirectory()).removeEntry(id);
  } catch (error) {
    if (!(error instanceof DOMException && error.name === 'NotFoundError')) throw error;
  }
}
export async function recoverExportStages() {
  if (!navigator.storage?.getDirectory || !navigator.locks) return;
  const directory = await exportDirectory();
  for await (const name of (
    directory as FileSystemDirectoryHandle & { keys(): AsyncIterable<string> }
  ).keys()) {
    if (validExportId(name))
      await navigator.locks.request(
        `clipcraft-export:${name}`,
        { ifAvailable: true },
        async (lock) => {
          if (lock) await removeExport(name);
        },
      );
  }
}
export async function exportTarget(id: string, progress: (bytes: number) => void) {
  if (!validExportId(id)) throw new Error('Invalid export ID.');
  const handle = await (await exportDirectory()).getFileHandle(id, { create: true });
  const writable = await handle.createWritable();
  let bytes = 0,
    closed = false,
    peakWriteBytes = 0;
  const target = new StreamTarget(
    new WritableStream<StreamTargetChunk>({
      async write(chunk) {
        if (chunk.position < 0 || chunk.position + chunk.data.byteLength > 1024 ** 3)
          throw new Error('Export exceeds the 1 GiB output budget.');
        peakWriteBytes = Math.max(peakWriteBytes, chunk.data.byteLength);
        await writable.write({ type: 'write', position: chunk.position, data: chunk.data });
        bytes = Math.max(bytes, chunk.position + chunk.data.byteLength);
        progress(bytes);
      },
      async close() {
        await writable.close();
        closed = true;
      },
      async abort() {
        if (!closed) {
          await writable.abort();
          closed = true;
        }
      },
    }),
    { chunked: true, chunkSize: 1024 * 1024 },
  );
  return {
    target,
    file: () => handle.getFile(),
    diagnostics: () => ({ bytes, peakWriteBytes }),
    async abort() {
      if (!closed) {
        await writable.abort();
        closed = true;
      }
    },
  };
}
