import { useRef } from 'react';
import { tools } from '../../state/workspace-store';
import { useWorkspace } from '../../state/workspace-context';
import { Icon } from '../../components/Icon';
import type { IconName } from '../../components/Icon';
import { useNarrowLayout } from '../../components/useNarrowLayout';
const icons: IconName[] = [
  'media',
  'audio',
  'text',
  'captions',
  'transitions',
  'effects',
  'filters',
];
export function ToolNavigation() {
  const narrow = useNarrowLayout();
  const selected = useWorkspace((s) => s.selectedTool);
  const select = useWorkspace((s) => s.selectTool);
  const refs = useRef<(HTMLButtonElement | null)[]>([]);
  return (
    <nav className="tool-rail" aria-label="Editor tools">
      <div
        role="tablist"
        aria-label="Tool library"
        aria-orientation={narrow ? 'horizontal' : 'vertical'}
      >
        {tools.map((tool, index) => (
          <button
            key={tool}
            ref={(el) => {
              refs.current[index] = el;
            }}
            type="button"
            role="tab"
            id={`tool-${tool}`}
            aria-controls="tool-panel"
            aria-selected={selected === tool}
            tabIndex={selected === tool ? 0 : -1}
            className={`tool-tab ${selected === tool ? 'selected' : ''}`}
            onClick={() => select(tool)}
            onKeyDown={(e) => {
              let next: number;
              if (e.key === 'ArrowDown' || e.key === 'ArrowRight')
                next = (index + 1) % tools.length;
              else if (e.key === 'ArrowUp' || e.key === 'ArrowLeft')
                next = (index + tools.length - 1) % tools.length;
              else if (e.key === 'Home') next = 0;
              else if (e.key === 'End') next = tools.length - 1;
              else return;
              e.preventDefault();
              const nextTool = tools[next];
              if (nextTool) {
                select(nextTool);
                refs.current[next]?.focus();
              }
            }}
          >
            <Icon name={icons[index] ?? 'media'} size={21} />
            <span>{tool}</span>
          </button>
        ))}
      </div>
      <span className="rail-bottom" title="Local workspace">
        CC
      </span>
    </nav>
  );
}
