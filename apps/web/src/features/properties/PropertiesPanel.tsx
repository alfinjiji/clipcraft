import { VisualEffectsProperties } from './VisualEffectsProperties';
import { TransitionProperties } from './TransitionProperties';
import { selectedClipId } from '../../state/workspace-store';
import { TextProperties } from './TextProperties';
import { sequenceOf, isMediaClip } from '@clipcraft/project-schema';
import { useWorkspaceDocument } from '../../state/workspace-context';
export function PropertiesPanel() {
  const state = useWorkspaceDocument();
  const seq = sequenceOf(state.project);
  const edge =
    state.timelineSelection?.kind === 'transition'
      ? seq.transitions.find((t) => t.id === state.timelineSelection!.id)
      : undefined;
  const c = seq.clips.find((c) => c.id === selectedClipId(state));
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
      {edge ? (
        <TransitionProperties edge={edge} />
      ) : c ? (
        <div className="clip-properties" key={c.id}>
          <h3>
            {c.kind === 'text'
              ? 'Title'
              : c.kind === 'caption'
                ? 'Caption'
                : state.project.assets.find((a) => a.id === c.assetId)?.name}
          </h3>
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
          {isMediaClip(c) ? (
            <p>
              {c.durationFrames} frames · source [{c.sourceIn.num}/{c.sourceIn.den},{' '}
              {c.sourceOut.num}/{c.sourceOut.den}) s
            </p>
          ) : (
            <p>
              {c.durationFrames} frames · static {c.kind}
            </p>
          )}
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
          {(c.kind === 'text' || c.kind === 'caption') && <TextProperties clip={c} />}
          {c.kind !== 'audio' && <VisualEffectsProperties clip={c} />}
          {c.kind !== 'audio' && (
            <fieldset disabled={seq.tracks.find((t) => t.id === c.trackId)?.locked}>
              <legend>Composition</legend>
              {(['x', 'y', 'scaleX', 'scaleY', 'rotation', 'opacity'] as const).map((property) => (
                <label key={property}>
                  {
                    {
                      x: 'Position X',
                      y: 'Position Y',
                      scaleX: 'Scale X',
                      scaleY: 'Scale Y',
                      rotation: 'Rotation (radians)',
                      opacity: 'Opacity',
                    }[property]
                  }
                  <input
                    type="number"
                    aria-label={
                      {
                        x: 'Position X',
                        y: 'Position Y',
                        scaleX: 'Scale X',
                        scaleY: 'Scale Y',
                        rotation: 'Rotation (radians)',
                        opacity: 'Opacity',
                      }[property]
                    }
                    step={property === 'x' || property === 'y' ? 1 : 0.1}
                    defaultValue={c.transform[property]}
                    key={`${property}-${c.transform[property]}`}
                    onBlur={(e) => {
                      if (Number(e.target.value) !== c.transform[property])
                        state.execute({
                          type: 'setTransform',
                          clipId: c.id,
                          transform: { ...c.transform, [property]: Number(e.target.value) },
                        });
                    }}
                  />
                </label>
              ))}
              <label>
                Fit
                <select
                  aria-label="Clip fit"
                  value={c.transform.fit}
                  onChange={(e) =>
                    state.execute({
                      type: 'setTransform',
                      clipId: c.id,
                      transform: { ...c.transform, fit: e.target.value as 'contain' | 'cover' },
                    })
                  }
                >
                  <option value="contain">Contain</option>
                  <option value="cover">Cover</option>
                </select>
              </label>
              {(['left', 'right', 'top', 'bottom'] as const).map((side) => (
                <label key={side}>
                  Crop {side}
                  <input
                    type="number"
                    aria-label={`Crop ${side}`}
                    min="0"
                    max="0.99"
                    step="0.05"
                    defaultValue={c.transform.crop[side]}
                    key={`${side}-${c.transform.crop[side]}`}
                    onBlur={(e) => {
                      if (Number(e.target.value) !== c.transform.crop[side])
                        state.execute({
                          type: 'setTransform',
                          clipId: c.id,
                          transform: {
                            ...c.transform,
                            crop: { ...c.transform.crop, [side]: Number(e.target.value) },
                          },
                        });
                    }}
                  />
                </label>
              ))}
            </fieldset>
          )}
          {c.kind === 'audio' && (
            <fieldset disabled={seq.tracks.find((t) => t.id === c.trackId)?.locked}>
              <legend>Audio mix</legend>
              {(['gainDb', 'fadeInFrames', 'fadeOutFrames'] as const).map((property) => (
                <label key={property}>
                  {
                    {
                      gainDb: 'Volume (dB)',
                      fadeInFrames: 'Fade in (frames)',
                      fadeOutFrames: 'Fade out (frames)',
                    }[property]
                  }
                  <input
                    type="number"
                    aria-label={
                      {
                        gainDb: 'Volume (dB)',
                        fadeInFrames: 'Fade in (frames)',
                        fadeOutFrames: 'Fade out (frames)',
                      }[property]
                    }
                    step={property === 'gainDb' ? 1 : 1}
                    defaultValue={c.audio[property]}
                    key={`${property}-${c.audio[property]}`}
                    onBlur={(e) => {
                      if (Number(e.target.value) !== c.audio[property])
                        state.execute({
                          type: 'setAudio',
                          clipId: c.id,
                          audio: { ...c.audio, [property]: Number(e.target.value) },
                        });
                    }}
                  />
                </label>
              ))}
              <label>
                <input
                  type="checkbox"
                  aria-label="Mute clip"
                  checked={!c.enabled}
                  onChange={(e) =>
                    state.execute({
                      type: 'setAudioEnabled',
                      clipId: c.id,
                      enabled: !e.target.checked,
                    })
                  }
                />
                Mute this clip
              </label>
              <p>
                Mono duplicates to stereo. Tracks sum, then clip at ±1. Linked video never plays its
                audio twice.
              </p>
            </fieldset>
          )}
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
