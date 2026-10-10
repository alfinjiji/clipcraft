import { sequenceOf } from '@clipcraft/project-schema';
import { useWorkspace } from '../../state/workspace-context';
export function PropertiesPanel() {
  const state = useWorkspace((s) => s);
  const seq = sequenceOf(state.project);
  const c = seq.clips.find((c) => c.id === state.selectedTimelineItem);
  return (
    <aside
      id="properties-panel"
      className="properties-panel"
      aria-label="Properties"
      hidden={!state.layout.propertiesOpen}
    >
      <div className="panel-heading">
        <h2>Properties</h2>
      </div>
      {c ? (
        <div className="clip-properties" key={c.id}>
          <h3>{state.project.assets.find((a) => a.id === c.assetId)?.name}</h3>
          <p>
            {c.kind} · {c.linkGroupId ? 'Linked A/V' : 'Unlinked'}
          </p>
          <label>
            Start frame
            <input
              type="number"
              aria-label="Clip start frame"
              min="0"
              defaultValue={c.startFrame}
              key={`start-${c.startFrame}`}
              onBlur={(e) => {
                if (Number(e.target.value) !== c.startFrame)
                  state.execute({
                    type: 'move',
                    clipId: c.id,
                    startFrame: Number(e.target.value),
                    trackId: c.trackId,
                  });
              }}
            />
          </label>
          <label>
            End frame
            <input
              type="number"
              aria-label="Clip end frame"
              defaultValue={c.startFrame + c.durationFrames}
              key={`end-${c.durationFrames}`}
              onBlur={(e) => {
                if (Number(e.target.value) !== c.startFrame + c.durationFrames)
                  state.execute({ type: 'trimEnd', clipId: c.id, frame: Number(e.target.value) });
              }}
            />
          </label>
          <label>
            Trim start to frame
            <input
              type="number"
              aria-label="Trim start to frame"
              defaultValue={c.startFrame}
              key={`trim-${c.startFrame}`}
              onBlur={(e) => {
                if (Number(e.target.value) !== c.startFrame)
                  state.execute({ type: 'trimStart', clipId: c.id, frame: Number(e.target.value) });
              }}
            />
          </label>
          <label>
            Track
            <select
              aria-label="Clip track"
              value={c.trackId}
              onChange={(e) =>
                state.execute({
                  type: 'move',
                  clipId: c.id,
                  startFrame: c.startFrame,
                  trackId: e.target.value,
                })
              }
            >
              {seq.tracks
                .filter((t) => (t.kind === 'audio') === (c.kind === 'audio'))
                .map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.name}
                  </option>
                ))}
            </select>
          </label>
          <p>
            {c.durationFrames} frames · source [{c.sourceIn.num}/{c.sourceIn.den}, {c.sourceOut.num}
            /{c.sourceOut.den}) s
          </p>
          <label>
            <input
              type="checkbox"
              checked={c.enabled}
              onChange={(e) =>
                state.execute({ type: 'setEnabled', clipId: c.id, enabled: e.target.checked })
              }
            />
            Enabled
          </label>
          {c.linkGroupId && (
            <button onClick={() => state.execute({ type: 'unlink', clipId: c.id })}>
              Unlink A/V
            </button>
          )}
          <p>
            Transforms/audio processing are stored as validated defaults; editing these arrives in
            M3.
          </p>
        </div>
      ) : (
        <div className="properties-empty">
          <h3>Nothing selected</h3>
          <p>Select a timeline clip to edit exact frame boundaries.</p>
        </div>
      )}
    </aside>
  );
}
