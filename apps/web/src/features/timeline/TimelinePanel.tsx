import { Icon } from '../../components/Icon';
import { useWorkspace } from '../../state/workspace-context';
export function TimelinePanel() {
  const zoom = useWorkspace((s) => s.timelineZoom);
  const setZoom = useWorkspace((s) => s.setTimelineZoom);
  return (
    <section className="timeline-panel" aria-label="Timeline">
      <div className="timeline-toolbar">
        <div className="timeline-title">
          <Icon name="film" size={16} />
          <h2>Timeline</h2>
          <span className="subtle-label">Empty</span>
        </div>
        <div className="zoom-controls">
          <button
            className="icon-button"
            type="button"
            aria-label="Zoom out timeline"
            disabled={zoom === 50}
            onClick={() => setZoom(zoom - 10)}
          >
            <Icon name="minus" size={14} />
          </button>
          <label className="sr-only" htmlFor="timeline-zoom">
            Timeline zoom
          </label>
          <input
            id="timeline-zoom"
            type="range"
            min="50"
            max="200"
            step="10"
            value={zoom}
            onChange={(e) => setZoom(Number(e.target.value))}
          />
          <button
            className="icon-button"
            type="button"
            aria-label="Zoom in timeline"
            disabled={zoom === 200}
            onClick={() => setZoom(zoom + 10)}
          >
            <Icon name="plus" size={14} />
          </button>
          <output htmlFor="timeline-zoom">{zoom}%</output>
        </div>
      </div>
      <div className="timeline-scroll">
        <div
          className="timeline-content"
          data-testid="timeline-guide"
          style={{ width: `${zoom}%` }}
        >
          <div className="ruler-row">
            <span className="ruler-label">HH:MM:SS</span>
            <div className="ruler" aria-label="Timeline ruler layout guide">
              {[0, 5, 10, 15, 20, 25, 30].map((seconds) => (
                <span key={seconds}>00:00:{String(seconds).padStart(2, '0')}</span>
              ))}
            </div>
          </div>
          <div className="track-guide" aria-label="Video track placeholder">
            <div className="track-header">
              <Icon name="film" size={17} />
              <span>
                Video<span className="track-kind">Track guide</span>
              </span>
            </div>
            <div className="track-lane">
              <span className="lane-guide" />
            </div>
          </div>
          <div className="track-guide audio-guide" aria-label="Audio track placeholder">
            <div className="track-header">
              <Icon name="audio" size={17} />
              <span>
                Audio<span className="track-kind">Track guide</span>
              </span>
            </div>
            <div className="track-lane">
              <span className="lane-guide" />
            </div>
          </div>
          <div className="origin-playhead" aria-label="Playhead at frame zero">
            <span />
          </div>
        </div>
      </div>
      <p className="timeline-empty-note">
        Track guides only. No clips or tracks have been created.
      </p>
    </section>
  );
}
