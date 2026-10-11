import { useId } from 'react';
import type { ReactNode } from 'react';
export function UnavailableButton({
  children,
  label,
  reason,
  className = '',
}: {
  children: ReactNode;
  label: string;
  reason: string;
  className?: string;
}) {
  const id = useId();
  return (
    <span className="unavailable-control" title={reason}>
      <button type="button" disabled aria-label={label} aria-describedby={id} className={className}>
        {children}
      </button>
      <span id={id} className="sr-only">
        {reason}
      </span>
      <span className="control-tooltip" aria-hidden="true">
        {reason}
      </span>
    </span>
  );
}
