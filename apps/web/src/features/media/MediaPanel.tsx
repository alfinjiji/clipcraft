import { foundationAssets } from '@clipcraft/media-engine';
import { Icon } from '../../components/Icon';
import { UnavailableButton } from '../../components/UnavailableButton';
import { useWorkspace } from '../../state/workspace-context';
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
            Project media <span>0</span>
          </span>
        </div>
      )}
      <div className="library-empty">
        <div className="empty-library-icon">
          <Icon name={item.icon} size={28} />
        </div>
        <h3>{item.title}</h3>
        <p>{item.description}</p>
        {tool === 'Media' && (
          <UnavailableButton
            label="Import media"
            reason={foundationAssets.importAvailability.reason}
            className="import-button"
          >
            <Icon name="plus" size={16} />
            Import media
          </UnavailableButton>
        )}
      </div>
      <div className="library-note">
        <span className="small-dot" />
        Your files stay on your device.
      </div>
    </section>
  );
}
