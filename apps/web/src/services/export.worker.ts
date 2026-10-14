import { bundledFontUrls } from './font-assets';
import type { FontSetPort } from '@clipcraft/media-engine';
import {
  LocalRepository,
  MediaDecoder,
  encodingOutput,
  exportTarget,
  probeExport,
  validateExport,
  removeExport,
  validExportId,
} from '@clipcraft/media-engine';
import type { ExportProfile, PreviewMedia } from '@clipcraft/media-engine';
import {
  planExport,
  renderExport,
  StaticVisuals,
  projectNeedsPixelRenderer,
} from '@clipcraft/rendering';
import type { ExportProgress } from '@clipcraft/rendering';
import { sequenceOf } from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';

export type ExportRequest = { version: 1; id: string } & (
  | { kind: 'cancel' }
  | { kind: 'ping'; nonce: number }
  | ({ profile: ExportProfile } & (
      { kind: 'probe'; withAudio: boolean } | { kind: 'export'; project: Project }
    ))
);
export type ExportReply = { version: 1; id: string } & (
  | { kind: 'probe'; available: boolean; reason: string }
  | { kind: 'progress'; progress: ExportProgress }
  | {
      kind: 'complete';
      file: File;
      result: Awaited<ReturnType<typeof renderExport>>;
      validation: Awaited<ReturnType<typeof validateExport>>;
      decoder: MediaDecoder['stats'];
      encoding: { encodedFrames: number; submittedFrames: number; peakPendingVideoFrames: number };
      outputIo: { bytes: number; peakWriteBytes: number };
    }
  | { kind: 'error'; message: string }
  | { kind: 'pong'; nonce: number }
);
const scope = self as unknown as {
  onmessage: ((event: MessageEvent<ExportRequest>) => void) | null;
  postMessage(reply: ExportReply): void;
};
let busy = false,
  cancelled = false,
  activeId = '';
scope.onmessage = async ({ data }) => {
  if (
    data?.version === 1 &&
    data.kind === 'ping' &&
    data.id === activeId &&
    Number.isSafeInteger(data.nonce) &&
    data.nonce >= 0
  ) {
    scope.postMessage({ version: 1, id: data.id, kind: 'pong', nonce: data.nonce });
    return;
  }
  if (data?.version === 1 && data.kind === 'cancel' && data.id === activeId) {
    cancelled = true;
    return;
  }
  if (
    busy ||
    data?.version !== 1 ||
    !validExportId(data.id) ||
    !['probe', 'export'].includes(data.kind)
  )
    return;
  if (data.kind === 'cancel' || data.kind === 'ping') return;
  busy = true;
  cancelled = false;
  activeId = data.id;
  const send = (reply: ExportReply) => scope.postMessage(reply),
    base = { version: 1 as const, id: data.id };
  const decoder = new MediaDecoder('original', 960, 32 * 1024 ** 2),
    repository = new LocalRepository();
  let staticVisuals: StaticVisuals | null = null;
  let destination: Awaited<ReturnType<typeof exportTarget>> | null = null;
  let encoder: ReturnType<typeof encodingOutput> | null = null;
  try {
    if (data.kind === 'probe') {
      send({ ...base, kind: 'probe', ...(await probeExport(data.profile, data.withAudio)) });
      return;
    }
    const plan = planExport(data.project, data.profile),
      started = performance.now();
    const seq = sequenceOf(plan.project);
    staticVisuals = new StaticVisuals(
      bundledFontUrls,
      (self as unknown as { fonts: FontSetPort }).fonts,
      (a) => repository.resolveAsset(a),
      projectNeedsPixelRenderer(plan.project)
        ? Math.max(seq.width, seq.height)
        : Math.max(data.profile.width, data.profile.height),
      true,
    );
    let bytes = 0,
      frames = 0,
      audioSamples = 0,
      stage: ExportProgress['stage'] = 'validating',
      last = 0;
    const publish = (force = false) => {
      if (!force && performance.now() - last < 100) return;
      last = performance.now();
      send({
        ...base,
        kind: 'progress',
        progress: {
          stage,
          frames,
          encodedFrames: encoder?.encodedFrames() ?? 0,
          totalFrames: plan.frames,
          audioSamples,
          totalAudioSamples: plan.withAudio ? plan.audioSamples : 0,
          bytes,
          elapsedMs: performance.now() - started,
        },
      });
    };
    publish(true);
    const blobs = new Map<string, Blob>();
    for (const asset of plan.assets) {
      if (cancelled) throw new Error('Export cancelled.');
      const blob = await repository.resolveAsset(asset);
      if (!blob) throw new Error(`Missing media: ${asset.name}. Relink before exporting.`);
      blobs.set(asset.id, blob);
    }
    await staticVisuals!.prepare(plan.project);
    const quota = await navigator.storage.estimate(),
      reserve =
        Math.ceil((((plan.frames / 30) * (data.profile.bitrate + 128000)) / 8) * 2) +
        64 * 1024 * 1024;
    if (typeof quota.quota === 'number' && quota.quota - (quota.usage ?? 0) < reserve)
      throw new Error('Not enough local storage for this export. Free space and retry.');
    const capability = await probeExport(data.profile, plan.withAudio);
    if (!capability.available) throw new Error(capability.reason);
    if (cancelled) throw new Error('Export cancelled.');
    destination = await exportTarget(data.id, (count) => {
      bytes = count;
      publish();
    });
    encoder = encodingOutput(data.profile, plan.withAudio, destination.target);
    await encoder.output.start();
    const media: PreviewMedia = {
      staticVisual: (p, id) => staticVisuals!.visual(p, id),
      prepareStatic: (p) => staticVisuals!.prepare(p),
      video: (a, s, t) => decoder.video(a, s, blobs.get(a.id)!, t),
      audio: (a, s, start, end) => decoder.audio(a, s, blobs.get(a.id)!, start, end),
      reset: () => decoder.dispose(),
      dispose: () => decoder.dispose(),
      diagnostics: () => ({ workers: 1, pending: 0, generation: 0, decoder: decoder.stats }),
    };
    stage = 'rendering';
    publish(true);
    const offline = {
      video: encoder.video,
      audio: encoder.audio,
      async finalize() {
        stage = 'finalizing';
        publish(true);
        await encoder!.finalize();
      },
    };
    const result = await renderExport(
      plan.project,
      data.profile,
      media,
      offline,
      () => !cancelled,
      (f, s) => {
        frames = f;
        audioSamples = s;
        publish();
      },
    );
    stage = 'checking';
    publish(true);
    const file = await destination.file(),
      validation = await validateExport(
        file,
        data.profile,
        plan.frames,
        plan.withAudio,
        () => !cancelled,
      );
    if (encoder.encodedFrames() !== plan.frames)
      throw new Error('Encoder did not produce every requested frame.');
    if (cancelled) throw new Error('Export cancelled.');
    decoder.dispose();
    stage = 'complete';
    bytes = file.size;
    publish(true);
    send({
      ...base,
      kind: 'complete',
      file: new File([file], `clipcraft-export.${data.profile.format === 'mp4' ? 'mp4' : 'webm'}`, {
        type: data.profile.format === 'mp4' ? 'video/mp4' : 'video/webm',
      }),
      result,
      validation,
      decoder: { ...decoder.stats },
      encoding: encoder.diagnostics(),
      outputIo: destination.diagnostics(),
    });
  } catch (error) {
    try {
      await encoder?.output.cancel();
      await destination?.abort();
      if (data.kind === 'export') await removeExport(data.id);
    } catch {
      send({
        ...base,
        kind: 'error',
        message:
          'Export failed and temporary storage cleanup needs retry. Reopen Export to recover it.',
      });
      return;
    }
    send({
      ...base,
      kind: 'error',
      message: error instanceof Error ? error.message : 'Export failed.',
    });
  } finally {
    staticVisuals?.dispose();
    decoder.dispose();
    repository.close();
    busy = false;
  }
};
