import type { KeyboardEvent, PointerEvent } from 'react';
import { useWorkspace } from '../state/workspace-context';
type Panel = 'mediaWidth' | 'propertiesWidth' | 'timelineHeight';
const limits = {
  mediaWidth: [210, 380],
  propertiesWidth: [220, 380],
  timelineHeight: [190, 400],
} as const;
export function ResizeHandle({ panel, label }: { panel: Panel; label: string }) {
  const value = useWorkspace((s) => s.layout[panel]);
  const setSize = useWorkspace((s) => s.setPanelSize);
  const horizontal = panel === 'timelineHeight';
  const [min, max] = limits[panel];
  function keyDown(event: KeyboardEvent<HTMLDivElement>) {
    const steps: Record<string, number> = {
      ArrowLeft: -10,
      ArrowRight: 10,
      ArrowUp: 10,
      ArrowDown: -10,
    };
    if (event.key === 'Home' || event.key === 'End') {
      event.preventDefault();
      setSize(panel, event.key === 'Home' ? min : max);
    } else if (steps[event.key] !== undefined) {
      event.preventDefault();
      setSize(panel, value + (steps[event.key] ?? 0));
    }
  }
  function start(event: PointerEvent<HTMLDivElement>) {
    const target = event.currentTarget;
    const initial = horizontal ? event.clientY : event.clientX;
    const initialValue = value;
    target.setPointerCapture(event.pointerId);
    function move(e: globalThis.PointerEvent) {
      const delta = (horizontal ? e.clientY : e.clientX) - initial;
      setSize(panel, initialValue + delta * (panel === 'mediaWidth' ? 1 : -1));
    }
    function finish() {
      target.removeEventListener('pointermove', move);
      target.removeEventListener('pointerup', finish);
      target.removeEventListener('pointercancel', finish);
      target.removeEventListener('lostpointercapture', finish);
    }
    target.addEventListener('pointermove', move);
    target.addEventListener('pointerup', finish, { once: true });
    target.addEventListener('pointercancel', finish, { once: true });
    target.addEventListener('lostpointercapture', finish, { once: true });
  }
  return (
    <div
      className={`resize-handle ${horizontal ? 'horizontal' : 'vertical'} resize-${panel}`}
      role="separator"
      tabIndex={0}
      aria-label={label}
      aria-orientation={horizontal ? 'horizontal' : 'vertical'}
      aria-valuemin={min}
      aria-valuemax={max}
      aria-valuenow={value}
      onKeyDown={keyDown}
      onPointerDown={start}
    />
  );
}
