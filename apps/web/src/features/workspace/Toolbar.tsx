import { useState } from 'react';
import { extent, sequenceOf } from '@clipcraft/project-schema';
import { ExportPanel } from '../export/ExportPanel';
import { Icon } from '../../components/Icon';
import { useWorkspace, useWorkspaceDocument } from '../../state/workspace-context';
export function Toolbar() {
  const project = useWorkspace((s) => s.project);
  const rename = useWorkspace((s) => s.renameProject);
  const toggleProperties = useWorkspace((s) => s.toggleProperties);
  const propertiesOpen = useWorkspace((s) => s.layout.propertiesOpen);
  const [exportOpen, setExportOpen] = useState(false);
  const [draft, setDraft] = useState<string | null>(null);
  const state = useWorkspaceDocument();
  const [openId, setOpenId] = useState('');
  function commit() {
    rename(draft ?? project.name);
    setDraft(null);
  }
  return (
    <header className="toolbar">
      <a className="brand" href="#workspace" aria-label="ClipCraft workspace">
        <span className="brand-mark" aria-hidden="true">
          <svg viewBox="0 0 28 28" fill="none">
            <path d="M7 5h14l-4 6H7zM7 13h10l4 6H7z" fill="currentColor" />
            <path d="M7 21h14" stroke="currentColor" strokeWidth="2" />
          </svg>
        </span>
        <span>
          ClipCraft<span className="brand-dot">.</span>
        </span>
      </a>
      <span className="toolbar-divider" />
      <div className="project-name">
        <label className="sr-only" htmlFor="project-name">
          Project name
        </label>
        <input
          id="project-name"
          disabled={!state.ready}
          value={draft ?? project.name}
          maxLength={120}
          onChange={(e) => setDraft(e.target.value)}
          onFocus={() => setDraft(project.name)}
          onBlur={commit}
          onKeyDown={(e) => {
            if (e.key === 'Enter') e.currentTarget.blur();
            if (e.key === 'Escape') {
              e.preventDefault();
              setDraft(project.name);
            }
          }}
        />
        <span className="name-edit-hint">Rename</span>
      </div>
      <span
        className="save-status"
        role="status"
        aria-label="Save status"
        title="Browser storage can be cleared. Download a manifest and back up original media."
      >
        <span className="status-dot" />
        {state.saveStatus === 'saved'
          ? 'Saved locally'
          : state.saveStatus === 'saving'
            ? 'Saving…'
            : state.saveStatus === 'error'
              ? 'Save failed'
              : 'Not saved'}
      </span>
      <div className="toolbar-actions">
        <button
          aria-label="Undo"
          className="icon-button"
          disabled={!state.canUndo}
          onClick={state.undo}
        >
          <Icon name="undo" />
        </button>
        <button
          aria-label="Redo"
          className="icon-button"
          disabled={!state.canRedo}
          onClick={state.redo}
        >
          <Icon name="redo" />
        </button>
        <details className="project-menu">
          <summary>Projects</summary>
          <div>
            <button
              disabled={!state.ready || state.importing}
              onClick={() => void state.newProject()}
            >
              New project
            </button>
            <button onClick={() => void state.save()}>Save project</button>
            <label>
              Stored project
              <select
                aria-label="Stored project"
                value={openId}
                onChange={(e) => setOpenId(e.target.value)}
              >
                <option value="">Choose project</option>
                {state.projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </label>
            <button
              disabled={!openId || state.importing}
              onClick={() => void state.openProject(openId)}
            >
              Open project
            </button>
            <button
              disabled={!openId || state.importing}
              onClick={() => void state.openProject(openId, true)}
            >
              Recover prior snapshot
            </button>
            <button onClick={state.downloadManifest}>Download manifest</button>
            {state.saveStatus === 'error' && (
              <button
                onClick={() => {
                  if (
                    window.confirm(
                      'Discard unsaved changes and reopen the stored project? Download a manifest first to retain your edits.',
                    )
                  )
                    void state.reopenStored();
                }}
              >
                Discard unsaved and reopen
              </button>
            )}
            <label>
              Restore manifest
              <input
                aria-label="Restore manifest"
                type="file"
                accept=".json"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  e.target.value = '';
                  if (f) {
                    if (f.size > 10 * 1024 * 1024) {
                      state.reportError('Manifest exceeds the 10 MiB import limit.');
                      return;
                    }
                    void f
                      .text()
                      .then(state.restoreManifest)
                      .catch((error) => state.reportError(String(error)));
                  }
                }}
              />
            </label>
            <p>
              Manifests exclude media. Keep original files and backups; browser storage can be
              cleared.
            </p>
          </div>
        </details>
        <span className="toolbar-divider" />
        <button
          className="icon-button inspector-toggle"
          type="button"
          aria-label="Toggle properties panel"
          aria-expanded={propertiesOpen}
          aria-controls="properties-panel"
          onClick={toggleProperties}
        >
          <Icon name="panel" />
        </button>
        <button
          aria-label="Export video"
          className="export-button"
          disabled={!state.ready || extent(sequenceOf(project)) === 0}
          aria-describedby={extent(sequenceOf(project)) === 0 ? 'export-empty-reason' : undefined}
          onClick={() => setExportOpen(true)}
        >
          Export <Icon name="chevron" size={15} />
        </button>
        {extent(sequenceOf(project)) === 0 && (
          <span className="sr-only" id="export-empty-reason">
            Add media to the timeline before exporting.
          </span>
        )}
        {exportOpen && <ExportPanel project={project} close={() => setExportOpen(false)} />}
      </div>
    </header>
  );
}
