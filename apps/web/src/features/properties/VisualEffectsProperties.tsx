import { useState, useRef, useEffect } from 'react';
import { EFFECT_LIMITS, sequenceOf } from '@clipcraft/project-schema';
import type { Clip, EffectSlot, TransitionKind } from '@clipcraft/project-schema';
import { useWorkspaceDocument } from '../../state/workspace-context';
function ValueControl({
  label,
  value,
  min,
  max,
  commit,
  preview,
}: {
  label: string;
  value: number;
  min: number;
  max: number;
  commit: (n: number) => void;
  preview: (n: number | null) => void;
}) {
  const [draft, setDraft] = useState(value);
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null),
    latest = useRef(value);
  useEffect(
    () => () => {
      if (timer.current) clearTimeout(timer.current);
    },
    [],
  );
  const clear = () => {
    if (timer.current) clearTimeout(timer.current);
    timer.current = null;
    preview(null);
  };
  const change = (n: number) => {
    setDraft(n);
    latest.current = n;
    if (!timer.current)
      timer.current = setTimeout(() => {
        timer.current = null;
        preview(latest.current);
      }, 100);
  };
  const cancel = () => {
    clear();
    setDraft(value);
  };
  const apply = () => {
    clear();
    if (draft !== value) commit(draft);
  };
  return (
    <label className="effect-value">
      {label}
      <output>{draft}</output>
      <input
        aria-label={label}
        type="range"
        min={min}
        max={max}
        step={1}
        value={draft}
        onPointerDown={(e) => e.currentTarget.setPointerCapture(e.pointerId)}
        onChange={(e) => change(Number(e.target.value))}
        onPointerUp={apply}
        onPointerCancel={cancel}
        onKeyUp={(e) => {
          if (e.key === 'Escape') cancel();
          else apply();
        }}
        onBlur={apply}
      />
      <input
        aria-label={`${label} value`}
        type="number"
        min={min}
        max={max}
        value={draft}
        onChange={(e) => change(Number(e.target.value))}
        onBlur={apply}
        onKeyDown={(e) => {
          if (e.key === 'Enter') apply();
          if (e.key === 'Escape') cancel();
        }}
      />
    </label>
  );
}
export function VisualEffectsProperties({ clip }: { clip: Clip }) {
  const state = useWorkspaceDocument(),
    s = sequenceOf(state.project),
    e = clip.visualEffects;
  const [newKind, setNewKind] = useState<TransitionKind>('crossfade'),
    [duration, setDuration] = useState(15);
  const [fadeDraft, setFadeDraft] = useState({
    fadeIn: Math.min(15, clip.durationFrames),
    fadeOut: Math.min(15, clip.durationFrames),
  });
  if (!e || clip.kind === 'audio') return null;
  const locked = s.tracks.find((t) => t.id === clip.trackId)!.locked;
  const next = s.clips.find(
    (c) =>
      c.trackId === clip.trackId &&
      c.startFrame === clip.startFrame + clip.durationFrames &&
      c.kind !== 'audio',
  );
  const toggle = (slot: EffectSlot, enabled: boolean) =>
    state.execute({ type: 'toggleVisualEffect', clipId: clip.id, slot, enabled });
  return (
    <>
      <fieldset disabled={locked} className="visual-effects-properties">
        <legend>Visual effects</legend>
        <p>Edits keep your originals. Preview detail does not change export quality.</p>
        {(['brightness', 'contrast', 'saturation', 'blur'] as const).map((slot) => {
          const [min, max, identity] = EFFECT_LIMITS[slot],
            value = e[slot]?.amount ?? identity,
            label = {
              brightness: 'Brightness',
              contrast: 'Contrast',
              saturation: 'Saturation',
              blur: 'Blur',
            }[slot];
          return (
            <div className="effect-property" key={slot}>
              <ValueControl
                key={`${slot}:${value}:${e[slot]?.enabled}`}
                label={label}
                min={min}
                max={max}
                value={value}
                preview={(amount) =>
                  state.previewVisualEffect(
                    amount === null
                      ? null
                      : {
                          type: 'setVisualEffect',
                          clipId: clip.id,
                          slot,
                          effect: { version: 1, enabled: true, amount },
                        },
                  )
                }
                commit={(amount) =>
                  state.execute({
                    type: 'setVisualEffect',
                    clipId: clip.id,
                    slot,
                    effect: { version: 1, enabled: true, amount },
                  })
                }
              />
              <label>
                <input
                  type="checkbox"
                  aria-label={`Enable ${label}`}
                  checked={e[slot]?.enabled ?? false}
                  disabled={!e[slot]}
                  onChange={(event) => toggle(slot, event.target.checked)}
                />
                Enabled
              </label>
              <button
                disabled={!e[slot]}
                onClick={() => state.execute({ type: 'resetVisualEffects', clipId: clip.id, slot })}
              >
                Reset {label}
              </button>
            </div>
          );
        })}
        <label>
          Color preset
          <select
            aria-label="Color preset"
            value={e.preset?.preset ?? ''}
            onChange={(event) => {
              const preset = event.target.value;
              if (preset === '')
                state.execute({ type: 'resetVisualEffects', clipId: clip.id, slot: 'preset' });
              else if (
                preset === 'warm' ||
                preset === 'cool' ||
                preset === 'mono' ||
                preset === 'vivid'
              )
                state.execute({
                  type: 'setVisualEffect',
                  clipId: clip.id,
                  slot: 'preset',
                  effect: {
                    version: 1,
                    enabled: true,
                    preset,
                    intensity: e.preset?.intensity ?? 100,
                  },
                });
            }}
          >
            <option value="">Original color</option>
            <option value="warm">Warm</option>
            <option value="cool">Cool</option>
            <option value="mono">Mono</option>
            <option value="vivid">Vivid</option>
          </select>
        </label>
        {e.preset && (
          <>
            <ValueControl
              key={`preset:${e.preset.intensity}`}
              label="Preset intensity"
              value={e.preset.intensity}
              min={0}
              max={100}
              preview={(intensity) =>
                state.previewVisualEffect(
                  intensity === null
                    ? null
                    : {
                        type: 'setVisualEffect',
                        clipId: clip.id,
                        slot: 'preset',
                        effect: { ...e.preset!, intensity },
                      },
                )
              }
              commit={(intensity) =>
                state.execute({
                  type: 'setVisualEffect',
                  clipId: clip.id,
                  slot: 'preset',
                  effect: { ...e.preset!, intensity },
                })
              }
            />
            <label>
              <input
                type="checkbox"
                aria-label="Enable preset"
                checked={e.preset.enabled}
                onChange={(event) => toggle('preset', event.target.checked)}
              />
              Enable preset
            </label>
            <button
              onClick={() =>
                state.execute({ type: 'resetVisualEffects', clipId: clip.id, slot: 'preset' })
              }
            >
              Reset preset
            </button>
          </>
        )}
        {(['fadeIn', 'fadeOut'] as const).map((slot) => {
          const fade = e[slot],
            label = slot === 'fadeIn' ? 'Clip fade-in' : 'Clip fade-out';
          return (
            <div className="effect-property" key={slot}>
              <label>
                {label} duration (frames)
                <input
                  type="number"
                  aria-label={`${label} duration`}
                  min={1}
                  max={clip.durationFrames}
                  defaultValue={fade?.durationFrames ?? fadeDraft[slot]}
                  key={`${slot}:${fade?.durationFrames}`}
                  onChange={(event) =>
                    setFadeDraft((previous) => ({
                      ...previous,
                      [slot]: Number(event.target.value),
                    }))
                  }
                  onBlur={(event) => {
                    const durationFrames = Number(event.target.value);
                    if (fade && durationFrames !== fade.durationFrames)
                      state.execute({ type: 'setClipFade', clipId: clip.id, slot, durationFrames });
                  }}
                />
              </label>
              {!fade ? (
                <button
                  onClick={() =>
                    state.execute({
                      type: 'setClipFade',
                      clipId: clip.id,
                      slot,
                      durationFrames: fadeDraft[slot],
                    })
                  }
                >
                  Add {label}
                </button>
              ) : (
                <>
                  <label>
                    <input
                      type="checkbox"
                      aria-label={`Enable ${label}`}
                      checked={fade.enabled}
                      onChange={(event) => toggle(slot, event.target.checked)}
                    />
                    Enabled
                  </label>
                  <small>
                    Ramp [{fade.startFrame}, {fade.startFrame + fade.durationFrames}) in clip frames
                  </small>
                  {fade.durationFrames > clip.durationFrames && (
                    <small>
                      Reanchoring uses {clip.durationFrames} frames to fit this clip; the retained
                      ramp stays unchanged until you apply it.
                    </small>
                  )}
                  <button
                    onClick={() =>
                      state.execute({
                        type: 'setClipFade',
                        clipId: clip.id,
                        slot,
                        durationFrames: Math.min(fade.durationFrames, clip.durationFrames),
                      })
                    }
                  >
                    Reanchor {label}
                  </button>
                  <button
                    onClick={() =>
                      state.execute({ type: 'resetVisualEffects', clipId: clip.id, slot })
                    }
                  >
                    Remove {label}
                  </button>
                </>
              )}
            </div>
          );
        })}
        <button onClick={() => state.execute({ type: 'resetVisualEffects', clipId: clip.id })}>
          Reset visual effects to original
        </button>
      </fieldset>
      <fieldset disabled={locked} className="transition-properties">
        <legend>Add transition after clip</legend>
        <p>
          {next
            ? 'Uses this existing cut. Video crossfades need real source handles; no clips move.'
            : 'Place another visual clip immediately after this clip on the same track.'}
        </p>
        <label>
          Transition
          <select
            aria-label="New transition kind"
            value={newKind}
            onChange={(event) => setNewKind(event.target.value as TransitionKind)}
          >
            <option value="crossfade">Crossfade</option>
            <option value="dissolve">Dissolve (smooth)</option>
            <option value="fade-to-black">Fade-to-black</option>
          </select>
        </label>
        <label>
          Duration (frames)
          <input
            aria-label="New transition duration"
            type="number"
            min={2}
            max={Math.floor((2 * Number(s.fps.num)) / Number(s.fps.den))}
            value={duration}
            onChange={(event) => setDuration(Number(event.target.value))}
          />
        </label>
        <button
          disabled={!next}
          onClick={() => {
            if (next) {
              const id = crypto.randomUUID();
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
                    kind: newKind,
                    durationFrames: duration,
                  },
                })
              )
                state.selectTransition(id);
            }
          }}
        >
          Add transition
        </button>
      </fieldset>
    </>
  );
}
