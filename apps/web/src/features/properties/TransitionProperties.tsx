import { sequenceOf, transitionWindow, transitionActive } from '@clipcraft/project-schema';
import type { Transition, TransitionKind } from '@clipcraft/project-schema';
import { useWorkspaceDocument } from '../../state/workspace-context';
export function TransitionProperties({ edge }: { edge: Transition }) {
  const state = useWorkspaceDocument(),
    s = sequenceOf(state.project),
    w = transitionWindow(s, edge),
    locked = s.tracks.find((t) => t.id === edge.trackId)!.locked;
  return (
    <fieldset disabled={locked} className="transition-properties">
      <legend>Transition</legend>
      <p>
        {w.a.kind} → {w.b.kind} · cut frame {w.cut} · window [{w.start}, {w.end})
      </p>
      <p role="status">
        {transitionActive(s, edge)
          ? 'Active'
          : !edge.enabled
            ? 'Disabled'
            : !s.tracks.find((t) => t.id === edge.trackId)!.visible
              ? 'Inactive: track hidden'
              : 'Inactive: endpoint disabled'}
      </p>
      <label>
        Kind
        <select
          aria-label="Transition kind"
          value={edge.kind}
          onChange={(event) =>
            state.execute({
              type: 'setTransition',
              transition: { ...edge, kind: event.target.value as TransitionKind },
            })
          }
        >
          <option value="crossfade">Crossfade</option>
          <option value="dissolve">Dissolve (smooth)</option>
          <option value="fade-to-black">Fade-to-black</option>
        </select>
      </label>
      <label>
        Duration (frames)
        <input
          type="number"
          aria-label="Transition duration"
          min={2}
          max={Math.floor((2 * Number(s.fps.num)) / Number(s.fps.den))}
          defaultValue={edge.durationFrames}
          key={edge.durationFrames}
          onBlur={(event) => {
            const durationFrames = Number(event.target.value);
            if (durationFrames !== edge.durationFrames)
              state.execute({ type: 'setTransition', transition: { ...edge, durationFrames } });
          }}
        />
      </label>
      <label>
        <input
          type="checkbox"
          aria-label="Enable transition"
          checked={edge.enabled}
          onChange={(event) =>
            state.execute({
              type: 'toggleTransition',
              transitionId: edge.id,
              enabled: event.target.checked,
            })
          }
        />
        Enabled
      </label>
      <button onClick={() => state.execute({ type: 'removeTransition', transitionId: edge.id })}>
        Remove transition
      </button>
      <p>
        Linear crossfade; smooth dissolve eases opacity. Fade-to-black reaches opaque black at the
        cut. Audio is unchanged.
      </p>
    </fieldset>
  );
}
