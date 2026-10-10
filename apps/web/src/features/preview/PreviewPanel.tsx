import { foundationTransport } from '@clipcraft/rendering';
import { Icon } from '../../components/Icon';
import { UnavailableButton } from '../../components/UnavailableButton';
import { useWorkspace } from '../../state/workspace-context';
import { sequenceOf, extent } from '@clipcraft/project-schema';
import type { AspectRatio } from '@clipcraft/project-schema';
import type { WorkspaceState } from '../../state/workspace-store';
export function PreviewPanel() {
  const state = useWorkspace((s) => s);
  const settings = useWorkspace((s) => s.settings);
  const setRatio = useWorkspace((s) => s.setPreviewRatio);
  const setScale = useWorkspace((s) => s.setPreviewScale);
  const reason = foundationTransport.playback.available ? '' : foundationTransport.playback.reason;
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
            value={settings.previewRatio}
            onChange={(e) => setRatio(e.target.value as AspectRatio)}
            title="Changes the empty preview shape only; output settings are not implemented."
          >
            <option>16:9</option>
            <option>9:16</option>
            <option>1:1</option>
          </select>
          <span className="preview-only">Preview only</span>
        </div>
      </div>
      <div className="preview-stage">
        <div
          className={`preview-frame ratio-${settings.previewRatio.replace(':', '-')} scale-${settings.previewScale}`}
          data-testid="preview-frame"
        >
          <canvas
            width={settings.previewRatio === '9:16' ? 360 : 640}
            height={settings.previewRatio === '16:9' ? 360 : 640}
            aria-label="Empty video preview canvas"
            role="img"
          />
          <div className="preview-message">
            <Icon name="film" size={32} />
            <h3>
              A blank canvas.
              <br />
              <span>A story waiting.</span>
            </h3>
            <p>
              Preview will appear here when
              <br />
              preview is implemented in M3.
            </p>
          </div>
        </div>
      </div>
      <div className="preview-transport">
        <span className="timecode" aria-label="Current time and duration">
          Frame {state.playbackUi.playheadFrame} <span>/ {extent(sequenceOf(state.project))}</span>
        </span>
        <div className="play-controls">
          <button
            aria-label="Go to start"
            onClick={() => state.setPlayhead(0)}
            className="icon-button"
          >
            <Icon name="skip" size={16} />
          </button>
          <UnavailableButton label="Play" reason={reason} className="play-button">
            <Icon name="play" size={18} />
          </UnavailableButton>
        </div>
        <label className="sr-only" htmlFor="preview-size">
          Preview size
        </label>
        <select
          id="preview-size"
          value={settings.previewScale}
          onChange={(e) => setScale(e.target.value as WorkspaceState['settings']['previewScale'])}
        >
          <option value="fit">Fit</option>
          <option value="50">50%</option>
          <option value="75">75%</option>
          <option value="100">100%</option>
        </select>
      </div>
    </section>
  );
}
