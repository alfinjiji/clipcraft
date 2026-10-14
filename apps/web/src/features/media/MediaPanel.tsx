import { TextPanel } from '../text/TextPanel';
import { EffectsLibrary } from '../properties/EffectsLibrary';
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
            disabled={!state.ready || state.importing || !!state.importChoice}
            accept=".mp4,.webm,.wav,.mp3,.png,.jpg,.jpeg"
            onChange={(e) => {
              const f = e.target.files?.[0];
              e.target.value = '';
              if (f) void state.importMedia(f);
            }}
          />
          <button
            className="import-button"
            disabled={!state.ready || state.importing || !!state.importChoice}
            onClick={() => input.current?.click()}
          >
            Import media
          </button>
          {state.importing && (
            <>
              <p role="status" aria-label="Import progress">
                {state.importProgress?.stage}:{' '}
                {Math.floor(
                  ((state.importProgress?.completedBytes ?? 0) /
                    Math.max(1, state.importProgress?.totalBytes ?? 1)) *
                    100,
                )}
                % · {state.importProgress?.completedBytes ?? 0} /{' '}
                {state.importProgress?.totalBytes ?? 0} bytes
              </p>
              <button
                disabled={state.importProgress?.stage === 'committing'}
                onClick={state.cancelImport}
              >
                Cancel import
              </button>
            </>
          )}
          {state.importChoice && (
            <div role="alert" aria-label="Unsupported audio">
              <p>
                {state.importChoice.name}: {state.importChoice.reason}
              </p>
              <p>
                Import video only? Audio will be excluded from this asset. The original file bytes
                remain intact.
              </p>
              <button onClick={() => void state.importVideoOnly()}>Import video only</button>
              <button onClick={state.cancelImport}>Cancel video-only import</button>
            </div>
          )}
          <p>
            VP8/WebM, H.264/AAC MP4, MP3, Opus or PCM WAV. Up to 2 GiB with OPFS, 4K pixels, 24-hour
            project time. Actual codec checks apply. Preview is reduced to 960 pixels per axis. Two
            video layers / four audio sources plus four static overlays. PNG/JPEG up to 32 MiB, 8192
            pixels per axis and 16 megapixels. Export profiles are probed in Export.
          </p>
          {assets.length === 0 && <p>No imported media. Choose your own file to begin.</p>}
          {assets.map((a) => (
            <article className="asset-card" key={a.id}>
              <strong>{a.name}</strong>
              <span>
                {a.kind === 'image'
                  ? `Image · ${a.width} × ${a.height}`
                  : a.streams.map((s) => s.kind + ' / ' + s.codec).join(' · ')}
              </span>
              {state.missingAssets.includes(a.id) ? (
                <>
                  <span role="status">Missing media · edits preserved</span>
                  <label>
                    Relink original
                    <input
                      type="file"
                      aria-label={`Relink ${a.name}`}
                      disabled={!state.ready || state.importing || !!state.importChoice}
                      onChange={(e) => {
                        const f = e.target.files?.[0];
                        e.target.value = '';
                        if (f) void state.importMedia(f, a.id);
                      }}
                    />
                  </label>
                </>
              ) : null}
              <button disabled={!state.ready} onClick={() => state.addAssetClip(a.id)}>
                Add {a.name} at playhead
              </button>
            </article>
          ))}
        </div>
      ) : tool === 'Text' || tool === 'Captions' ? (
        <TextPanel key={tool} captions={tool === 'Captions'} />
      ) : tool === 'Effects' || tool === 'Filters' || tool === 'Transitions' ? (
        <EffectsLibrary tool={tool} />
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
