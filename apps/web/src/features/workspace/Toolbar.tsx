import { useState } from 'react';
import { createFoundationCommands } from '@clipcraft/editor-core';
import { foundationSaveState } from '@clipcraft/media-engine';
import { foundationTransport } from '@clipcraft/rendering';
import { Icon } from '../../components/Icon';
import { UnavailableButton } from '../../components/UnavailableButton';
import { useWorkspace } from '../../state/workspace-context';
export function Toolbar() {
  const project = useWorkspace((s) => s.activeProject);
  const rename = useWorkspace((s) => s.renameProject);
  const toggleProperties = useWorkspace((s) => s.toggleProperties);
  const propertiesOpen = useWorkspace((s) => s.layout.propertiesOpen);
  const [draft, setDraft] = useState<string | null>(null);
  const commands = createFoundationCommands(project);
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
        title={foundationSaveState.explanation}
      >
        <span className="status-dot" />
        Not saved<span className="save-detail"> · session only</span>
      </span>
      <div className="toolbar-actions">
        <UnavailableButton
          label="Undo"
          reason={commands.undo.available ? '' : commands.undo.reason}
          className="icon-button"
        >
          <Icon name="undo" />
        </UnavailableButton>
        <UnavailableButton
          label="Redo"
          reason={commands.redo.available ? '' : commands.redo.reason}
          className="icon-button"
        >
          <Icon name="redo" />
        </UnavailableButton>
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
        <UnavailableButton
          label="Export video"
          reason={foundationTransport.export.available ? '' : foundationTransport.export.reason}
          className="export-button"
        >
          Export
          <Icon name="chevron" size={15} />
        </UnavailableButton>
      </div>
    </header>
  );
}
