import type { CSSProperties } from 'react';
import { Toolbar } from './features/workspace/Toolbar';
import { ToolNavigation } from './features/workspace/ToolNavigation';
import { MediaPanel } from './features/media/MediaPanel';
import { PreviewPanel } from './features/preview/PreviewPanel';
import { PropertiesPanel } from './features/properties/PropertiesPanel';
import { TimelinePanel } from './features/timeline/TimelinePanel';
import { ResizeHandle } from './components/ResizeHandle';
import { Icon } from './components/Icon';
import { useWorkspace } from './state/workspace-context';
export function App() {
  const layout = useWorkspace((s) => s.layout);
  const error = useWorkspace((s) => s.error);
  const clearError = useWorkspace((s) => s.clearError);
  const reset = useWorkspace((s) => s.resetLayout);
  const style = {
    '--media-width': `${layout.mediaWidth}px`,
    '--properties-width': layout.propertiesOpen ? `${layout.propertiesWidth}px` : '0px',
    '--timeline-height': `${layout.timelineHeight}px`,
  } as CSSProperties;
  return (
    <div className={`app-shell ${layout.propertiesOpen ? '' : 'properties-closed'}`} style={style}>
      <a className="skip-link" href="#workspace">
        Skip to editor workspace
      </a>
      <Toolbar />
      {error && (
        <div className="error-banner" role="alert">
          {error}
          <button onClick={clearError} aria-label="Dismiss error">
            ×
          </button>
        </div>
      )}
      <main id="workspace" className="workspace" tabIndex={-1}>
        <ToolNavigation />
        <MediaPanel />
        <ResizeHandle panel="mediaWidth" label="Resize media panel" />
        <PreviewPanel />
        {layout.propertiesOpen && (
          <ResizeHandle panel="propertiesWidth" label="Resize properties panel" />
        )}
        <PropertiesPanel />
        <ResizeHandle panel="timelineHeight" label="Resize timeline" />
        <TimelinePanel />
      </main>
      <footer className="workspace-footer">
        <span>
          <span className="small-dot" />
          Local workspace <span className="footer-divider">/</span>
          <span>Local snapshots · back up your originals</span>
        </span>
        <button type="button" onClick={reset}>
          <Icon name="reset" size={12} />
          Reset layout
        </button>
      </footer>
    </div>
  );
}
