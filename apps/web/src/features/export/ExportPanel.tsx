import { useEffect, useMemo, useRef, useState } from 'react';
import { sequenceOf } from '@clipcraft/project-schema';
import type { Project } from '@clipcraft/project-schema';
import { planExport } from '@clipcraft/rendering';
import type { ExportProgress } from '@clipcraft/rendering';
import type { ExportProfile } from '@clipcraft/media-engine';
import { ExportJob } from '../../services/export-job';
import type { CompletedExport } from '../../services/export-job';

export function ExportPanel({ project, close }: { project: Project; close: () => void }) {
  const [snapshot] = useState(() => structuredClone(project));
  const [job] = useState(() => new ExportJob());
  const dialog = useRef<HTMLDialogElement>(null),
    generation = useRef({ token: 0, alive: true, url: '' });
  const [profiles, setProfiles] = useState<
    { profile: ExportProfile; available: boolean; reason: string }[]
  >([]);
  const [selected, setSelected] = useState(0),
    [checking, setChecking] = useState(true);
  const [state, setState] = useState<
    'ready' | 'working' | 'cancelling' | 'cancelled' | 'complete' | 'error'
  >('ready');
  const [error, setError] = useState(''),
    [progress, setProgress] = useState<ExportProgress | null>(null);
  const [completed, setCompleted] = useState<CompletedExport | null>(null),
    [url, setUrl] = useState('');
  useEffect(() => {
    dialog.current?.showModal();
    let active = true;
    const lifecycle = generation.current;
    lifecycle.alive = true;
    async function check() {
      if (!navigator.storage?.getDirectory || !navigator.locks)
        throw new Error(
          'Export needs OPFS storage and Web Locks. Use a supported desktop browser on localhost or HTTPS.',
        );
      await job.recover();
      const seq = sequenceOf(snapshot),
        ratio = seq.width / seq.height;
      if (![16 / 9, 9 / 16, 1].includes(ratio))
        throw new Error('Export supports landscape, portrait, and square project shapes.');
      const results = [];
      for (const size of [720, 1080])
        for (const format of ['webm-vp9', 'webm-vp8', 'mp4'] as const) {
          if (!active) return;
          const profile: ExportProfile = {
            format,
            width: ratio < 1 ? size : size * ratio,
            height: ratio > 1 ? size : size / ratio,
            fps: 30,
            bitrate: size === 720 ? 5000000 : 8000000,
          };
          const plan = planExport(snapshot, profile),
            result = await job.probe(profile, plan.withAudio);
          results.push({ profile, available: result.available, reason: result.reason });
        }
      if (active) {
        setProfiles(results);
        setSelected(
          Math.max(
            0,
            results.findIndex((r) => r.available),
          ),
        );
        setChecking(false);
      }
    }
    void check().catch((e) => {
      if (active) {
        setError(String(e instanceof Error ? e.message : e));
        setChecking(false);
        setState('error');
      }
    });
    return () => {
      active = false;
      lifecycle.alive = false;
      lifecycle.token++;
      if (lifecycle.url) URL.revokeObjectURL(lifecycle.url);
      void job.release().catch(() => {});
    };
  }, [job, snapshot]);
  const chosen = profiles[selected];
  const estimate = useMemo(
    () => (chosen ? planExport(snapshot, chosen.profile) : null),
    [snapshot, chosen],
  );
  async function start() {
    if (!chosen?.available) return;
    const token = ++generation.current.token;
    if (generation.current.url) URL.revokeObjectURL(generation.current.url);
    generation.current.url = '';
    setUrl('');
    setCompleted(null);
    setError('');
    setProgress(null);
    setState('working');
    try {
      const result = await job.start(snapshot, chosen.profile, (p) => {
        if (generation.current.alive && token === generation.current.token) setProgress(p);
      });
      if (generation.current.alive && token === generation.current.token) {
        generation.current.url = URL.createObjectURL(result.file);
        setUrl(generation.current.url);
        setCompleted(result);
        setState('complete');
      }
    } catch (e) {
      if (generation.current.alive && token === generation.current.token) {
        setError(e instanceof Error ? e.message : String(e));
        setState('error');
      }
    }
  }
  async function cancel() {
    ++generation.current.token;
    setState('cancelling');
    setCompleted(null);
    try {
      await job.release();
      setState('cancelled');
    } catch (e) {
      setError(`Temporary output cleanup failed: ${String(e)}. Reopen Export to recover.`);
      setState('error');
    }
  }
  const working = state === 'working' || state === 'cancelling';
  useEffect(() => {
    if (!working) return;
    const warn = (event: BeforeUnloadEvent) => {
      event.preventDefault();
      event.returnValue = '';
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [working]);
  return (
    <dialog
      ref={dialog}
      className="export-dialog"
      aria-labelledby="export-title"
      onCancel={(event) => {
        event.preventDefault();
        if (!working) close();
      }}
    >
      <h2 id="export-title">Export video</h2>
      <p>
        Export this snapshot of revision {snapshot.revision}. Original media and saved edits stay
        intact.
      </p>
      {checking ? (
        <p role="status">Checking real encoder and decoder configurations…</p>
      ) : (
        <>
          <label>
            Export configuration
            <select
              aria-label="Export configuration"
              value={selected}
              disabled={working}
              onChange={(e) => setSelected(Number(e.target.value))}
            >
              {profiles.map(({ profile, available }, index) =>
                available ? (
                  <option key={index} value={index} disabled={!available}>
                    {profile.format === 'mp4'
                      ? 'MP4 · H.264'
                      : profile.format === 'webm-vp8'
                        ? 'WebM · VP8/Opus'
                        : 'WebM · VP9/Opus'}{' '}
                    · {profile.width} × {profile.height} · 30 FPS
                  </option>
                ) : null,
              )}
            </select>
          </label>
          {estimate && chosen && (
            <p>
              {(estimate.frames / 30).toFixed(3)} s output · target{' '}
              {chosen.profile.bitrate / 1000000} Mb/s video
              {estimate.withAudio ? ' + 128 kb/s stereo 48 kHz audio' : ' · video only'} · estimated{' '}
              {(
                ((estimate.frames / 30) *
                  (chosen.profile.bitrate + (estimate.withAudio ? 128000 : 0))) /
                8 /
                1024 /
                1024
              ).toFixed(1)}{' '}
              MiB at the target bitrate. Actual size varies.
            </p>
          )}
          {profiles
            .filter((p) => !p.available)
            .map(({ profile, reason }) => (
              <p key={`${profile.format}-${profile.width}`}>
                {profile.format} {profile.width} × {profile.height}: {reason}
              </p>
            ))}
          <p>
            Local streaming export, up to ten minutes / 500 clips / 1 GiB output. Duration rounds up
            to a complete 30 FPS frame; the final audio remainder is silence. Long-project
            performance remains unqualified.
          </p>
          <p role="status" aria-label="Export status">
            {state === 'working' ? (progress?.stage ?? 'validating') : state}
          </p>
          {progress && (
            <>
              <progress
                aria-label="Export progress"
                max={progress.totalFrames + progress.totalAudioSamples / 1600 + 1}
                value={
                  state === 'complete'
                    ? progress.totalFrames + progress.totalAudioSamples / 1600 + 1
                    : progress.frames + progress.audioSamples / 1600
                }
              />
              <p>
                {progress.frames} / {progress.totalFrames} frames rendered ·{' '}
                {progress.encodedFrames} encoded · {progress.audioSamples} /{' '}
                {progress.totalAudioSamples} audio samples ·{' '}
                {(progress.bytes / 1024 / 1024).toFixed(2)} MiB written ·{' '}
                {(progress.elapsedMs / 1000).toFixed(1)} s
              </p>
            </>
          )}
          {error && <p role="alert">{error}</p>}
          {completed && url && (
            <>
              <p>
                Finalized and decoded successfully: {completed.validation.frames} frames,{' '}
                {completed.validation.duration.toFixed(3)} s.
              </p>
              <a className="export-download" href={url} download={completed.file.name}>
                Download video
              </a>
              <video controls src={url} aria-label="Exported video" />
            </>
          )}
          <div className="export-actions">
            <button disabled={working || !chosen?.available} onClick={() => void start()}>
              Start export
            </button>
            {working && (
              <button disabled={state === 'cancelling'} onClick={() => void cancel()}>
                Cancel export
              </button>
            )}
          </div>
        </>
      )}
      {checking && error && <p role="alert">{error}</p>}
      <button disabled={working} onClick={close}>
        Close export
      </button>
    </dialog>
  );
}
