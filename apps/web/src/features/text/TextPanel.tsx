import { useRef, useState } from 'react';
import { useWorkspaceDocument } from '../../state/workspace-context';
export function TextPanel({ captions }: { captions: boolean }) {
  const state = useWorkspaceDocument(),
    [text, setText] = useState(''),
    input = useRef<HTMLInputElement>(null);
  const cues = state.project.sequences[0]!.clips.filter((c) => c.kind === 'caption');
  return (
    <div className="asset-library text-tool">
      <label>
        {captions ? 'New caption' : 'New title'}
        <textarea
          aria-label={captions ? 'New caption text' : 'New title text'}
          value={text}
          maxLength={4000}
          onChange={(e) => setText(e.target.value)}
        />
      </label>
      <button
        disabled={!state.ready || !text.trim()}
        onClick={() => state.addText(captions ? 'caption' : 'text', text)}
      >
        {captions ? 'Add caption at playhead' : 'Add title at playhead'}
      </button>
      <p>
        Starts at the playhead for three seconds. Select its timeline clip to edit text, timing,
        placement and style.
      </p>
      {captions && (
        <>
          <input
            className="sr-only"
            ref={input}
            type="file"
            accept=".srt,.vtt"
            aria-label="Choose caption file"
            onChange={(e) => {
              const file = e.target.files?.[0];
              e.target.value = '';
              if (file) void state.prepareCaptionImport(file);
            }}
          />
          <button disabled={!state.ready || state.importing} onClick={() => input.current?.click()}>
            Import SRT / WebVTT
          </button>
          {state.captionImport && (
            <div role="dialog" aria-label="Confirm caption import">
              <p>
                {state.captionImport.name}: {state.captionImport.cues.length} cues,{' '}
                {state.captionImport.quantized} rounded to frames.
              </p>
              <p>
                Starts round down; ends round up. Import creates a separate track. Overlaps and rich
                markup are rejected.
              </p>
              <button disabled={!state.ready} onClick={state.commitCaptionImport}>
                Confirm caption import
              </button>
              <button onClick={state.cancelCaptionImport}>Cancel caption import</button>
            </div>
          )}
          <button
            disabled={!cues.length || !state.ready}
            onClick={() => state.downloadCaptions('srt')}
          >
            Download SRT
          </button>
          <button
            disabled={!cues.length || !state.ready}
            onClick={() => state.downloadCaptions('vtt')}
          >
            Download WebVTT
          </button>
          <p>
            Visible enabled captions burn into the video. Sidecars include visible enabled cues,
            round timestamps to milliseconds and report overlaps. Speech recognition is planned for
            M9.
          </p>
        </>
      )}
      <p>
        Plain text only. Noto Sans regular/bold is bundled locally; complex scripts and emoji remain
        unqualified.
      </p>
    </div>
  );
}
