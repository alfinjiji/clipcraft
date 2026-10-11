import { MediaDecoder, inspectMedia } from '@clipcraft/media-engine';
import type { PreviewMedia } from '@clipcraft/media-engine';
import { createProject, sequenceOf, makeClip, floorFrames } from '@clipcraft/project-schema';
import { audioChunk } from '@clipcraft/rendering';
import { Input, BlobSource, MP4, WEBM, WAVE, MP3, AudioSampleSink } from 'mediabunny';
/** Container, codec and actual native decode evidence, independent of import policy. */
async function diagnoseImport(file: File) {
  const input = new Input({ source: new BlobSource(file), formats: [MP4, WEBM, WAVE, MP3] });
  let inspection: unknown;
  try {
    inspection = await inspectMedia(file, 'diagnosis');
  } catch (error) {
    inspection = { error: String(error) };
  }
  try {
    const video = await input.getPrimaryVideoTrack(),
      audio = await input.getPrimaryAudioTrack();
    let audioDecode: unknown = null;
    if (audio) {
      try {
        const sample = await new AudioSampleSink(audio).getSample(await audio.getFirstTimestamp());
        try {
          audioDecode = { samples: sample?.numberOfFrames, timestamp: sample?.timestamp };
        } finally {
          sample?.close();
        }
      } catch (error) {
        audioDecode = { error: String(error) };
      }
    }
    return {
      bytes: file.size,
      inspection,
      video: video
        ? {
            codec: await video.getCodecParameterString(),
            width: await video.getDisplayWidth(),
            height: await video.getDisplayHeight(),
            duration: await video.computeDuration(),
            canDecode: await video.canDecode(),
            colorSpace: (await video.getDecoderConfig())?.colorSpace,
          }
        : null,
      audio: audio
        ? {
            codec: await audio.getCodecParameterString(),
            rate: await audio.getSampleRate(),
            channels: await audio.getNumberOfChannels(),
            duration: await audio.computeDuration(),
            canDecode: await audio.canDecode(),
            actualDecode: audioDecode,
          }
        : null,
    };
  } catch (error) {
    return { bytes: file.size, inspection, containerError: String(error) };
  } finally {
    input.dispose();
  }
}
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
    let linkedOnsetOffsetMs: number | null = null;
    const video = asset.streams.find((s) => s.kind === 'video');
    if (video) {
      const visual = makeClip(
        'visual',
        asset,
        video,
        'visual-track',
        0,
        floorFrames(video.duration, seq.fps),
        seq.fps,
      );
      const linked = makeClip(
        clip.id,
        asset,
        stream,
        clip.trackId,
        0,
        visual.durationFrames,
        seq.fps,
      );
      linked.sourceIn = visual.sourceIn;
      linked.sourceOut = visual.sourceOut;
      seq.clips = [linked];
      const chunk = await audioChunk(p, 36000, 24000, media, () => true);
      const first = chunk.left.findIndex((value) => Math.abs(value) > 0.01);
      if (first < 0) throw new Error('Linked fixture tone was not decoded.');
      linkedOnsetOffsetMs = (36000 + first - 48000) / 48;
      seq.clips = [clip];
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
      linkedOnsetOffsetMs,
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
    const video = asset.streams.find((s) => s.kind === 'video'),
      audio = asset.streams.find((s) => s.kind === 'audio');
    const { rational, add } = await import('@clipcraft/project-schema');
    for (let i = 0; i < 12; i++) {
      if (video) {
        const image = await decoder.video(asset, video, file, add(video.start, rational(i % 3)));
        image.bitmap.close();
      }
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
/** Owned moving markers independently verify every frame while exercising decoder reuse. */
async function verifyForwardVideo(bytes: number[], name: string) {
  const file = new File([new Uint8Array(bytes)], name);
  const asset = await inspectMedia(file, 'forward-fixture');
  const video = asset.streams.find((s) => s.kind === 'video')!;
  const { rational, add } = await import('@clipcraft/project-schema');
  const NativeVideo = globalThis.VideoDecoder;
  let videoOpened = 0,
    videoClosed = 0;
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
  const decoder = new MediaDecoder();
  const canvas = new OffscreenCanvas(320, 180),
    context = canvas.getContext('2d')!;
  const frames: { frame: number; field: number[]; marker: number[] }[] = [];
  const read = async (frame: number, active = decoder, target = frames) => {
    const image = await active.video(asset, video, file, add(video.start, rational(frame, 30)));
    try {
      context.drawImage(image.bitmap, 0, 0);
      target.push({
        frame,
        field: Array.from(context.getImageData(20, 20, 1, 1).data),
        marker: Array.from(context.getImageData(6 + (frame % 12) * 10, 168, 1, 1).data),
      });
    } finally {
      image.bitmap.close();
    }
  };
  try {
    for (let frame = 0; frame < 90; frame++) await read(frame);
    const forwardNativeStarts = videoOpened,
      forwardStats = { ...decoder.stats };
    // Backwards and distant requests must still return exact source identities.
    for (const frame of [0, 45, 1, 89]) await read(frame);
    decoder.dispose();
    // Interleave two different positions in the same source, as overlapping clips can do.
    const twin = new MediaDecoder();
    const twinFrames: typeof frames = [];
    let twinStarts: number;
    const beforeTwin = videoOpened;
    try {
      for (let frame = 0; frame < 30; frame++) {
        for (const position of [frame, frame + 60]) {
          await read(position, twin, twinFrames);
        }
      }
      twinStarts = videoOpened - beforeTwin;
    } finally {
      twin.dispose();
    }
    // A >500-ms forward skip within one GOP must not restart its keyframe prefix.
    const jump = new MediaDecoder();
    const jumpFrames: typeof frames = [];
    const beforeJump = videoOpened;
    let withinGopStarts: number, nearerKeyStarts: number;
    try {
      for (const frame of [0, 20]) await read(frame, jump, jumpFrames);
      withinGopStarts = videoOpened - beforeJump;
      await read(60, jump, jumpFrames);
      nearerKeyStarts = videoOpened - beforeJump;
    } finally {
      jump.dispose();
    }
    const cleanupStart = performance.now();
    while (videoOpened !== videoClosed && performance.now() - cleanupStart < 2000)
      await new Promise((resolve) => setTimeout(resolve, 10));
    return {
      frames,
      twinFrames,
      jumpFrames,
      withinGopStarts,
      nearerKeyStarts,
      forwardNativeStarts,
      forwardStats,
      twinStarts,
      videoOpened,
      videoClosed,
      stats: { ...decoder.stats },
    };
  } finally {
    decoder.dispose();
    globalThis.VideoDecoder = NativeVideo;
  }
}
declare global {
  interface Window {
    clipcraftMediaLab: {
      verifyPcm: typeof verifyPcm;
      verifyResources: typeof verifyResources;
      verifyImportBudget: typeof verifyImportBudget;
      diagnoseImport: typeof diagnoseImport;
      verifyForwardVideo: typeof verifyForwardVideo;
    };
  }
}
window.clipcraftMediaLab = {
  verifyPcm,
  verifyResources,
  verifyImportBudget,
  diagnoseImport,
  verifyForwardVideo,
};
