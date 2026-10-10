import { useRef } from 'react';
import { Icon } from '../../components/Icon';
import { useWorkspace, useWorkspaceDocument } from '../../state/workspace-context';
const content = {
  Media: {
    title: 'Make room for your ideas',
    description: 'Your videos and images will live here. Media import is not available yet.',
    icon: 'media',
  },
  Audio: {
    title: 'Set the tone',
    description: 'Audio import, music tracks, and waveforms are not available yet.',
    icon: 'audio',
  },
  Text: {
    title: 'Words that make it yours',
    description: 'Titles and text styling are not available yet.',
    icon: 'text',
  },
  Captions: {
    title: 'Every word, on screen',
    description: 'Caption creation and speech recognition are not available yet.',
    icon: 'captions',
  },
  Transitions: {
    title: 'Connect your moments',
    description: 'Transitions between clips are not available yet.',
    icon: 'transitions',
  },
  Effects: {
    title: 'A little more expression',
    description: 'Video effects are not available yet.',
    icon: 'effects',
  },
  Filters: {
    title: 'Find your look',
    description: 'Filters and color adjustments are not available yet.',
    icon: 'filters',
  },
} as const;
export function MediaPanel() {
  const tool = useWorkspace((s) => s.selectedTool);
  const item = content[tool];
  const state = useWorkspaceDocument();
  const input = useRef<HTMLInputElement>(null);
  const assets = state.project.assets.filter(
    (a) => tool !== 'Audio' || a.streams.some((s) => s.kind === 'audio'),
  );
  return (
    <section
      id="tool-panel"
      className="media-panel"
      role="tabpanel"
      aria-labelledby={`tool-${tool}`}
      tabIndex={0}
    >
      <div className="panel-heading">
        <h2>{tool}</h2>
        <span className="subtle-label">Library</span>
      </div>
      {tool === 'Media' && (
        <div className="library-toolbar">
          <span className="library-active">
            Project media <span>{state.project.assets.length}</span>
          </span>
        </div>
      )}
      {tool === 'Media' || tool === 'Audio' ? (
        <div className="asset-library">
          <input
            ref={input}
            className="sr-only"
            type="file"
            aria-label="Choose media file"
            accept=".mp4,.webm,.wav,.mp3"
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = '';
              if (f) void state.importMedia(f);
            }}
          />
          <button
            className="import-button"
            disabled={!state.ready || state.importing}
            onClick={() => input.current?.click()}
          >
            Import media
          </button>
          {state.importing && <button onClick={state.cancelImport}>Cancel import</button>}
          <p>
            VP8/WebM, H.264/MP4, Opus or PCM WAV. ≤10 MiB, ≤1080p, ≤10 minutes. Two video layers /
            four audio sources; export is not implemented.
          </p>
          {assets.length === 0 && <p>No imported media. Choose your own file to begin.</p>}
          {assets.map((a) => (
            <article className="asset-card" key={a.id}>
              <strong>{a.name}</strong>
              <span>{a.streams.map((s) => s.kind + ' / ' + s.codec).join(' · ')}</span>
              {state.missingAssets.includes(a.id) ? (
                <>
                  <span role="status">Missing media · edits preserved</span>
                  <label>
                    Relink original
                    <input
                      type="file"
                      aria-label={`Relink ${a.name}`}
                      disabled={state.importing}
                      onChange={(e) => {
                        const f = e.target.files?.[0];
                        e.target.value = '';
                        if (f) void state.importMedia(f, a.id);
                      }}
                    />
                  </label>
                </>
              ) : null}
              <button onClick={() => state.addAssetClip(a.id)}>Add {a.name} at playhead</button>
            </article>
          ))}
        </div>
      ) : (
        <div className="library-empty">
          <div className="empty-library-icon">
            <Icon name={item.icon} size={28} />
          </div>
          <h3>{item.title}</h3>
          <p>{item.description}</p>
        </div>
      )}
      <div className="library-note">
        <span className="small-dot" />
        Your files stay on your device.
      </div>
    </section>
  );
}
