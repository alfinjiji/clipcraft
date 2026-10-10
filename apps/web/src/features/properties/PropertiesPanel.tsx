import { Icon } from '../../components/Icon';
import { useWorkspace } from '../../state/workspace-context';
export function PropertiesPanel() {
  const open = useWorkspace((s) => s.layout.propertiesOpen);
  const selected = useWorkspace((s) => s.selectedTimelineItem);
  return (
    <aside
      id="properties-panel"
      className="properties-panel"
      aria-label="Properties"
      hidden={!open}
    >
      <div className="panel-heading">
        <h2>Properties</h2>
        <Icon name="sliders" size={16} />
      </div>
      <div className="properties-empty">
        <Icon name="sliders" size={29} />
        <h3>{selected ? 'Item unavailable' : 'Nothing selected'}</h3>
        <p>
          {selected
            ? 'This foundation cannot resolve timeline items yet.'
            : 'Clip settings will appear here once timeline editing is available.'}
        </p>
      </div>
      <div className="properties-footnote">
        <span className="subtle-label">YOUR WORKSPACE</span>
        <p>Built for your next edit.</p>
      </div>
    </aside>
  );
}
