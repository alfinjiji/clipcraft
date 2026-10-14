import { useContext, useEffect, useRef, useState } from 'react';
import type { CSSProperties } from 'react';
import { PlaybackController, timecode, projectNeedsPixelRenderer } from '@clipcraft/rendering';
import { Icon } from '../../components/Icon';
import { useWorkspace, WorkspaceContext } from '../../state/workspace-context';
import { sequenceOf, extent } from '@clipcraft/project-schema';
import type { AspectRatio } from '@clipcraft/project-schema';
import type { EffectsPreviewQuality } from '@clipcraft/media-engine';
import type { WorkspaceState } from '../../state/workspace-store';
import { WorkerPreviewMedia } from '../../services/preview-media';

export function PreviewPanel() {
  const state = useWorkspace((s) => s),
    store = useContext(WorkspaceContext)!;
  const canvas = useRef<HTMLCanvasElement>(null),
    controller = useRef<PlaybackController | null>(null);
  const media = useRef<WorkerPreviewMedia | null>(null);
  const [effectsQuality, setEffectsQuality] = useState<EffectsPreviewQuality>('auto');
  const [capability] = useState(() =>
    typeof Worker === 'undefined' ||
    typeof AudioContext === 'undefined' ||
    typeof OffscreenCanvas === 'undefined' ||
    typeof VideoDecoder === 'undefined' ||
    !window.isSecureContext
      ? 'Preview requires a secure desktop browser with WebCodecs, worker Canvas 2D and Web Audio.'
      : null,
  );
  const [metrics, setMetrics] = useState('');
  const decodedMetrics = metrics
    ? (JSON.parse(metrics) as ReturnType<PlaybackController['diagnostics']>)
    : null;
  const seq = sequenceOf(state.project),
    end = extent(seq);
  const ratio: AspectRatio | 'custom' =
    seq.width === seq.height
      ? '1:1'
      : Math.abs(seq.width / seq.height - 16 / 9) < 0.001
        ? '16:9'
        : Math.abs(seq.width / seq.height - 9 / 16) < 0.001
          ? '9:16'
          : 'custom';
  useEffect(() => {
    if (!canvas.current) return;
    if (capability) return;
    const source = new WorkerPreviewMedia();
    media.current = source;
    const transport = new PlaybackController(
      store.getState().project,
      source,
      canvas.current,
      (playbackUi) => {
        store.getState().updatePlayback(playbackUi);
      },
      setMetrics,
    );
    controller.current = transport;
    void transport.seek(store.getState().playbackUi.playheadFrame);
    const unsubscribe = store.subscribe((next, previous) => {
      if (!next.ready && previous.ready) transport.pause('Project loading.');
      if (
        next.project !== previous.project ||
        next.effectPreviewProject !== previous.effectPreviewProject
      )
        transport.setProject(
          next.effectPreviewProject ?? next.project,
          next.playbackUi.playheadFrame,
        );
      else if (
        next.seekSerial !== previous.seekSerial ||
        next.missingAssets !== previous.missingAssets
      )
        void transport.seek(next.playbackUi.playheadFrame);
    });
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return;
      const width = Math.max(
        1,
        Math.min(960, Math.round(entry.contentRect.width * Math.min(window.devicePixelRatio, 2))),
      );
      const height = Math.max(
        1,
        Math.min(
          960,
          Math.round((width * entry.contentRect.height) / Math.max(1, entry.contentRect.width)),
        ),
      );
      transport.resize(width, height);
    });
    observer.observe(canvas.current);
    return () => {
      unsubscribe();
      observer.disconnect();
      transport.dispose();
      controller.current = null;
      media.current = null;
    };
  }, [store, capability]);
  const disabled = !end || !state.ready || !!capability;
  return (
    <section className="preview-panel" aria-label="Video preview">
      <div className="panel-heading">
        <h2>Player</h2>
        <div className="preview-options">
          <label className="sr-only" htmlFor="preview-ratio">
            Preview aspect ratio
          </label>
          <select
            id="preview-ratio"
            value={ratio}
            onChange={(e) => state.setPreviewRatio(e.target.value as AspectRatio)}
            disabled={!state.ready}
            title="Changes the project output aspect ratio; undoable and saved."
          >
            <option>16:9</option>
            <option>9:16</option>
            <option>1:1</option>
            {ratio === 'custom' && <option value="custom">Custom</option>}
          </select>
          <span className="preview-only">Project output</span>
        </div>
      </div>
      <div className="preview-stage">
        {state.effectPreviewProject && (
          <output aria-label="Temporary effect preview">
            Editing preview · release or confirm to save; Escape cancels.
          </output>
        )}
        <div
          className={`preview-frame ratio-${ratio.replace(':', '-')} scale-${state.settings.previewScale}`}
          style={{ '--frame-ratio': seq.width / seq.height } as CSSProperties}
          data-testid="preview-frame"
        >
          <canvas
            ref={canvas}
            width={640}
            height={360}
            aria-label="Timeline video preview canvas"
            role="img"
          />
          {!end && (
            <div className="preview-message">
              <Icon name="film" size={32} />
              <h3>
                A blank canvas.
                <br />
                <span>A story waiting.</span>
              </h3>
              <p>Import video or audio, then add it to the timeline.</p>
            </div>
          )}
          {state.playbackUi.status === 'loading' && end > 0 && (
            <span className="preview-loading">Decoding…</span>
          )}
        </div>
      </div>
      <div
        className="preview-status"
        role={state.playbackUi.status === 'error' ? 'alert' : 'status'}
        aria-label="Playback status"
      >
        {capability ??
          state.playbackUi.message ??
          (end ? state.playbackUi.status : 'Empty timeline')}
      </div>
      <div className="effects-preview-options">
        <label>
          Effects preview
          <select
            aria-label="Effects preview quality"
            value={effectsQuality}
            disabled={disabled}
            onChange={(event) => {
              const quality = event.target.value as EffectsPreviewQuality;
              controller.current?.pause();
              setEffectsQuality(quality);
              media.current?.setEffectsQuality(quality);
              void controller.current?.seek(store.getState().playbackUi.playheadFrame);
            }}
          >
            <option value="auto">Auto</option>
            <option value="quality">Quality · 540 short edge</option>
            <option value="performance">Performance · 240 short edge</option>
            {effectsQuality === 'full' && <option value="full">Full-quality still</option>}
          </select>
        </label>
        <button
          disabled={
            disabled || seq.width * seq.height > 2073600 || Math.max(seq.width, seq.height) > 1920
          }
          onClick={() => {
            controller.current?.pause();
            setEffectsQuality('full');
            media.current?.setEffectsQuality('full');
            void controller.current?.seek(store.getState().playbackUi.playheadFrame);
          }}
        >
          Inspect full quality
        </button>
        <output aria-label="Effects preview detail">
          {decodedMetrics?.media.effects?.measuring
            ? 'Measuring preview capacity…'
            : effectsQuality === 'full'
              ? `Full-quality still · ${seq.width} × ${seq.height}`
              : projectNeedsPixelRenderer(state.effectPreviewProject ?? state.project) &&
                  decodedMetrics?.media.effects?.grid
                ? `${decodedMetrics.media.effects.grid.width} × ${decodedMetrics.media.effects.grid.height} · approximate${decodedMetrics.media.effects.sourceLimited ? ' · source detail capped' : ''}; export uses originals.`
                : 'Editor preview; export uses originals.'}
        </output>
      </div>
      {decodedMetrics && decodedMetrics.lastClippedSamples > 0 && (
        <span className="audio-clipping" role="status" aria-label="Audio clipping">
          Audio peaks clipped in the last chunk. Lower volume.
        </span>
      )}
      <div className="preview-transport">
        <span className="timecode" aria-label="Current time and duration">
          {timecode(state.playbackUi.playheadFrame, seq.fps)}{' '}
          <span>/ {timecode(end, seq.fps)}</span>
          <small>
            Frame {state.playbackUi.playheadFrame} / {end}
          </small>
        </span>
        <div className="play-controls">
          <button
            aria-label="Stop"
            disabled={!end}
            onClick={() => controller.current?.stop()}
            className="icon-button"
          >
            ■
          </button>
          <button
            aria-label="Previous frame"
            disabled={disabled}
            onClick={() => controller.current?.step(-1)}
            className="icon-button"
          >
            ‹
          </button>
          <button
            aria-label={
              state.playbackUi.status === 'playing' ||
              (state.playbackUi.status === 'loading' && end)
                ? 'Pause'
                : 'Play'
            }
            disabled={disabled}
            onClick={() => {
              if (state.playbackUi.status === 'playing' || state.playbackUi.status === 'loading')
                controller.current?.pause();
              else {
                if (effectsQuality === 'full') {
                  setEffectsQuality('auto');
                  media.current?.setEffectsQuality('auto');
                }
                void controller.current?.play();
              }
            }}
            className="play-button"
            title={
              capability ??
              (!end ? 'Add media to the timeline to play.' : 'Play or pause actual timeline media')
            }
          >
            {state.playbackUi.status === 'playing' ||
            (state.playbackUi.status === 'loading' && end) ? (
              'Ⅱ'
            ) : (
              <Icon name="play" size={18} />
            )}
          </button>
          <button
            aria-label="Next frame"
            disabled={disabled}
            onClick={() => controller.current?.step(1)}
            className="icon-button"
          >
            ›
          </button>
        </div>
        <label className="sr-only" htmlFor="preview-size">
          Preview size
        </label>
        <select
          id="preview-size"
          value={state.settings.previewScale}
          onChange={(e) =>
            state.setPreviewScale(e.target.value as WorkspaceState['settings']['previewScale'])
          }
        >
          <option value="fit">Fit</option>
          <option value="50">50%</option>
          <option value="75">75%</option>
          <option value="100">100%</option>
        </select>
      </div>
      <details className="preview-diagnostics">
        <summary>Preview diagnostics</summary>
        <pre data-testid="preview-diagnostics">{metrics}</pre>
        <p>
          Source decode and scheduling measurements; display/speaker latency is not calibrated.
          Preview is capped at 960 pixels per axis.
        </p>
      </details>
    </section>
  );
}
