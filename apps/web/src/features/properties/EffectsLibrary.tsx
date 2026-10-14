import { sequenceOf } from '@clipcraft/project-schema';
import { useWorkspaceDocument } from '../../state/workspace-context';
import { selectedClipId } from '../../state/workspace-store';
export function EffectsLibrary({ tool }: { tool: 'Effects' | 'Filters' | 'Transitions' }) {
  const state = useWorkspaceDocument(),
    s = sequenceOf(state.project),
    clip = s.clips.find((c) => c.id === selectedClipId(state)),
    usable = clip && clip.kind !== 'audio',
    locked = clip ? s.tracks.find((t) => t.id === clip.trackId)!.locked : false,
    next = clip
      ? s.clips.find(
          (c) =>
            c.trackId === clip.trackId &&
            c.startFrame === clip.startFrame + clip.durationFrames &&
            c.kind !== 'audio',
        )
      : undefined;
  return (
    <div className="effects-library">
      <h3>
        {tool === 'Transitions'
          ? 'Connect your clips'
          : tool === 'Filters'
            ? 'Find your look'
            : 'Shape the image'}
      </h3>
      <p>
        {usable
          ? 'Applies to the selected visual clip.'
          : 'Select a video, image, title or caption on the timeline.'}
      </p>
      <fieldset disabled={!usable || locked}>
        <legend>{tool}</legend>
        {tool === 'Filters' ? (
          (['warm', 'cool', 'mono', 'vivid'] as const).map((preset) => (
            <button
              key={preset}
              onClick={() => {
                if (clip)
                  state.execute({
                    type: 'setVisualEffect',
                    clipId: clip.id,
                    slot: 'preset',
                    effect: { version: 1, enabled: true, preset, intensity: 100 },
                  });
              }}
            >
              Apply {preset} preset
            </button>
          ))
        ) : tool === 'Effects' ? (
          <>
            {(['brightness', 'contrast', 'saturation', 'blur'] as const).map((slot) => (
              <button
                key={slot}
                onClick={() => {
                  if (clip)
                    state.execute({
                      type: 'setVisualEffect',
                      clipId: clip.id,
                      slot,
                      effect: {
                        version: 1,
                        enabled: true,
                        amount: slot === 'saturation' ? 120 : slot === 'blur' ? 4 : 10,
                      },
                    });
                }}
              >
                Add {slot}
              </button>
            ))}
            {(['fadeIn', 'fadeOut'] as const).map((slot) => (
              <button
                key={slot}
                onClick={() => {
                  if (clip)
                    state.execute({
                      type: 'setClipFade',
                      clipId: clip.id,
                      slot,
                      durationFrames: Math.min(15, clip.durationFrames),
                    });
                }}
              >
                Add {slot === 'fadeIn' ? 'clip fade-in' : 'clip fade-out'}
              </button>
            ))}
          </>
        ) : (
          (['crossfade', 'dissolve', 'fade-to-black'] as const).map((kind) => (
            <button
              key={kind}
              disabled={!next}
              onClick={() => {
                if (clip && next) {
                  const id =
                    s.transitions.find((e) => e.fromClipId === clip.id && e.toClipId === next.id)
                      ?.id ?? crypto.randomUUID();
                  if (
                    state.execute({
                      type: 'setTransition',
                      transition: {
                        id,
                        version: 1,
                        enabled: true,
                        trackId: clip.trackId,
                        fromClipId: clip.id,
                        toClipId: next.id,
                        kind,
                        durationFrames: Math.min(
                          15,
                          Math.floor((2 * Number(s.fps.num)) / Number(s.fps.den)),
                          clip.durationFrames * 2,
                          next.durationFrames * 2,
                        ),
                      },
                    })
                  )
                    state.selectTransition(id);
                }
              }}
            >
              Add {kind === 'dissolve' ? 'smooth dissolve' : kind}
            </button>
          ))
        )}
        <button
          onClick={() => {
            if (!state.layout.propertiesOpen) state.toggleProperties();
          }}
        >
          Edit in Properties
        </button>
      </fieldset>
      <p>
        {tool === 'Transitions'
          ? 'Adjacent clips on the same track. Crossfade/dissolve require real video handles; audio stays unchanged.'
          : 'Adjust intensity, enable/disable and reset in Properties. Undo/redo and local save preserve your edits.'}
      </p>
    </div>
  );
}
