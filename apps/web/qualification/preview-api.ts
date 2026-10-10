import { MediaDecoder, inspectMedia } from '@clipcraft/media-engine';
import type { PreviewMedia } from '@clipcraft/media-engine';
import { createProject, sequenceOf, makeClip, floorFrames } from '@clipcraft/project-schema';
import { audioChunk } from '@clipcraft/rendering';
/** Real-media integration oracle, available only on the isolated qualification page. */
async function verifyPcm(bytes: number[], name: string) {
  const decoder = new MediaDecoder(),
    file = new File([new Uint8Array(bytes)], name);
  const asset = await inspectMedia(file, 'qualification-asset');
  const stream = asset.streams.find((s) => s.kind === 'audio');
  if (!stream) throw new Error('Fixture has no audio.');
  const media: PreviewMedia = {
    video: (a, s, t) => decoder.video(a, s, file, t),
    audio: (a, s, start, end) => decoder.audio(a, s, file, start, end),
    reset: () => decoder.dispose(),
    dispose: () => decoder.dispose(),
    diagnostics: () => ({ workers: 0, pending: 0, generation: 0, decoder: decoder.stats }),
  };
  const p = createProject('lab', 'sequence', '2026-10-10T00:00:00.000Z');
  p.assets = [asset];
  const seq = sequenceOf(p);
  const clip = makeClip(
    'audio',
    asset,
    stream,
    'track',
    0,
    floorFrames(stream.duration, seq.fps),
    seq.fps,
  );
  seq.tracks = [
    {
      id: 'track',
      name: 'Audio',
      kind: 'audio',
      visible: true,
      muted: false,
      locked: false,
      clipIds: [clip.id],
    },
  ];
  seq.trackOrder = ['track'];
  seq.clips = [clip];
  try {
    const left = new Float32Array(144000),
      right = new Float32Array(144000);
    for (let start = 0; start < 144000; start += 24000) {
      const chunk = await audioChunk(p, start, 24000, media, () => true);
      left.set(chunk.left, start);
      right.set(chunk.right, start);
    }
    let peak = 0,
      firstToneSample = -1,
      stereoDifference = 0;
    for (let i = 0; i < left.length; i++) {
      peak = Math.max(peak, Math.abs(left[i]!));
      if (firstToneSample < 0 && Math.abs(left[i]!) > 0.01) firstToneSample = i;
      stereoDifference = Math.max(stereoDifference, Math.abs(left[i]! - right[i]!));
    }
    let chunkParityError = 0;
    for (let start = 36000; start < 84000; start += 12000) {
      const chunk = await audioChunk(p, start, 12000, media, () => true);
      for (let i = 0; i < chunk.left.length; i++)
        chunkParityError = Math.max(chunkParityError, Math.abs(chunk.left[i]! - left[start + i]!));
    }
    clip.audio.gainDb = -6;
    const quiet = await audioChunk(p, 60000, 24000, media, () => true);
    let gainError = 0;
    for (let i = 0; i < quiet.left.length; i++)
      gainError = Math.max(
        gainError,
        Math.abs(quiet.left[i]! - left[60000 + i]! * 10 ** (-6 / 20)),
      );
    seq.tracks[0]!.muted = true;
    const muted = await audioChunk(p, 60000, 100, media, () => true);
    seq.tracks[0]!.muted = false;
    clip.audio.gainDb = 12;
    seq.tracks.push({ ...seq.tracks[0]!, id: 'second', clipIds: ['second'] });
    seq.trackOrder.push('second');
    seq.clips.push({ ...clip, id: 'second', trackId: 'second' });
    const mixed = await audioChunk(p, 60000, 24000, media, () => true);
    const offline = new OfflineAudioContext(2, left.length, 48000),
      buffer = offline.createBuffer(2, left.length, 48000);
    buffer.copyToChannel(left, 0);
    buffer.copyToChannel(right, 1);
    const source = offline.createBufferSource();
    source.buffer = buffer;
    source.connect(offline.destination);
    source.start(0);
    const rendered = await offline.startRendering();
    source.disconnect();
    let webAudioError = 0;
    for (let i = 0; i < left.length; i++)
      webAudioError = Math.max(webAudioError, Math.abs(rendered.getChannelData(0)[i]! - left[i]!));
    decoder.dispose();
    return {
      codec: stream.codec,
      channels: stream.channels,
      sampleRate: stream.sampleRate,
      outputRate: 48000,
      firstToneSample,
      onsetOffsetMs: (firstToneSample - 48000) / 48,
      peak,
      stereoDifference,
      chunkParityError,
      gainError,
      mutedPeak: Math.max(...muted.left.map(Math.abs)),
      clippedSamples: mixed.clippedSamples,
      mixedPeak: Math.max(...mixed.left.map(Math.abs)),
      webAudioError,
      stats: { ...decoder.stats },
    };
  } finally {
    decoder.dispose();
  }
}
async function verifyResources(bytes: number[], name: string) {
  const NativeVideo = globalThis.VideoDecoder,
    NativeAudio = globalThis.AudioDecoder;
  let videoOpened = 0,
    videoClosed = 0,
    audioOpened = 0,
    audioClosed = 0;
  globalThis.VideoDecoder = class extends NativeVideo {
    constructor(init: VideoDecoderInit) {
      super(init);
      videoOpened++;
    }
    close() {
      if (this.state !== 'closed') videoClosed++;
      super.close();
    }
  };
  globalThis.AudioDecoder = class extends NativeAudio {
    constructor(init: AudioDecoderInit) {
      super(init);
      audioOpened++;
    }
    close() {
      if (this.state !== 'closed') audioClosed++;
      super.close();
    }
  };
  const file = new File([new Uint8Array(bytes)], name),
    decoder = new MediaDecoder();
  try {
    const asset = await inspectMedia(file, 'resource-fixture');
    const video = asset.streams.find((s) => s.kind === 'video')!,
      audio = asset.streams.find((s) => s.kind === 'audio');
    const { rational } = await import('@clipcraft/project-schema');
    for (let i = 0; i < 12; i++) {
      const image = await decoder.video(asset, video, file, rational(i % 3));
      image.bitmap.close();
      if (audio) await decoder.audio(asset, audio, file, rational(1), rational(3, 2));
    }
    decoder.dispose();
    const cleanupStart = performance.now();
    while (
      (videoOpened !== videoClosed || audioOpened !== audioClosed) &&
      performance.now() - cleanupStart < 2000
    )
      await new Promise((resolve) => setTimeout(resolve, 10));
    return {
      videoOpened,
      videoClosed,
      audioOpened,
      audioClosed,
      cleanupMs: performance.now() - cleanupStart,
      stats: { ...decoder.stats },
    };
  } finally {
    decoder.dispose();
    globalThis.VideoDecoder = NativeVideo;
    globalThis.AudioDecoder = NativeAudio;
  }
}
/** Deliberately malformed container metadata must reject before native allocation. */
async function verifyImportBudget(bytes: number[]) {
  const NativeVideo = globalThis.VideoDecoder;
  let decodersOpened = 0;
  globalThis.VideoDecoder = class extends NativeVideo {
    constructor(init: VideoDecoderInit) {
      super(init);
      decodersOpened++;
    }
  };
  try {
    await inspectMedia(new File([new Uint8Array(bytes)], 'oversized-metadata.webm'), 'budget');
    throw new Error('Oversized container metadata was accepted.');
  } catch (e) {
    return { error: e instanceof Error ? e.message : String(e), decodersOpened };
  } finally {
    globalThis.VideoDecoder = NativeVideo;
  }
}
declare global {
  interface Window {
    clipcraftMediaLab: {
      verifyPcm: typeof verifyPcm;
      verifyResources: typeof verifyResources;
      verifyImportBudget: typeof verifyImportBudget;
    };
  }
}
window.clipcraftMediaLab = { verifyPcm, verifyResources, verifyImportBudget };
