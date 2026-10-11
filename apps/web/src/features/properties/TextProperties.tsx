import { BUNDLED_FONTS } from '@clipcraft/project-schema';
import type { TextClip, CaptionClip, TextStyle, FontId } from '@clipcraft/project-schema';
import { useWorkspaceDocument } from '../../state/workspace-context';
export function TextProperties({ clip }: { clip: TextClip | CaptionClip }) {
  const state = useWorkspaceDocument(),
    seq = state.project.sequences[0]!,
    style =
      clip.kind === 'text'
        ? clip.style
        : seq.captionStyles.find((s) => s.id === clip.captionGroupId)!.style;
  const update = (next: TextStyle) =>
    state.execute(
      clip.kind === 'text'
        ? { type: 'setText', clipId: clip.id, text: clip.text, style: next }
        : { type: 'captionStyle', style: { id: clip.captionGroupId, style: next } },
    );
  return (
    <fieldset disabled={seq.tracks.find((t) => t.id === clip.trackId)?.locked}>
      <legend>{clip.kind === 'text' ? 'Title' : 'Caption'} content and style</legend>
      <label>
        Text
        <textarea
          aria-label="Clip text"
          defaultValue={clip.text}
          key={clip.text}
          maxLength={4000}
          onBlur={(e) => {
            if (e.target.value !== clip.text)
              state.execute({ type: 'setText', clipId: clip.id, text: e.target.value });
          }}
        />
      </label>
      <label>
        Font
        <select
          aria-label="Text font"
          value={style.fontId}
          onChange={(e) => {
            const fontId = e.target.value as FontId;
            update({ ...style, fontId, fontHash: BUNDLED_FONTS[fontId] });
          }}
        >
          <option value="noto-sans-regular">Noto Sans Regular</option>
          <option value="noto-sans-bold">Noto Sans Bold</option>
        </select>
      </label>
      {(['fontSize', 'boxWidth', 'boxHeight', 'outlineWidth'] as const).map((property) => (
        <label key={property}>
          {
            {
              fontSize: 'Font size',
              boxWidth: 'Text box width',
              boxHeight: 'Text box height',
              outlineWidth: 'Text outline width',
            }[property]
          }
          <input
            type="number"
            aria-label={
              {
                fontSize: 'Font size',
                boxWidth: 'Text box width',
                boxHeight: 'Text box height',
                outlineWidth: 'Text outline width',
              }[property]
            }
            defaultValue={style[property]}
            key={`${property}-${style[property]}`}
            onBlur={(e) => {
              if (Number(e.target.value) !== style[property])
                update({ ...style, [property]: Number(e.target.value) });
            }}
          />
        </label>
      ))}
      <label>
        Alignment
        <select
          aria-label="Text alignment"
          value={style.align}
          onChange={(e) => update({ ...style, align: e.target.value as TextStyle['align'] })}
        >
          <option value="left">Left</option>
          <option value="center">Center</option>
          <option value="right">Right</option>
        </select>
      </label>
      {(['fill', 'outlineColor'] as const).map((property) => (
        <label key={property}>
          {property === 'fill' ? 'Text color' : 'Outline color'}
          <input
            type="color"
            aria-label={property === 'fill' ? 'Text color' : 'Outline color'}
            value={style[property]}
            onChange={(e) => update({ ...style, [property]: e.target.value })}
          />
        </label>
      ))}
      <label>
        <input
          type="checkbox"
          aria-label="Text background enabled"
          checked={style.background !== null}
          onChange={(e) => update({ ...style, background: e.target.checked ? '#000000' : null })}
        />
        Text background
      </label>
      {style.background !== null && (
        <label>
          Background color
          <input
            type="color"
            aria-label="Text background color"
            value={style.background}
            onChange={(e) => update({ ...style, background: e.target.value })}
          />
        </label>
      )}
      {clip.kind === 'caption' && (
        <p>
          This style applies to every cue in this caption group. Timing is edited above; hiding its
          track hides burn-in.
        </p>
      )}
      <p>
        Local bundled fonts · Latin/Latin-1 and common punctuation. Unsupported characters block
        rendering with an explanation.
      </p>
    </fieldset>
  );
}
