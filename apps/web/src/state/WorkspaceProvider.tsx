import { useState, useEffect } from 'react';
import type { ReactNode } from 'react';
import { createWorkspaceStore } from './workspace-store';
import { WorkspaceContext } from './workspace-context';
export function WorkspaceProvider({ children }: { children: ReactNode }) {
  const [store] = useState(createWorkspaceStore);
  useEffect(() => {
    void store.getState().initialize();
  }, [store]);
  useEffect(() => {
    const warn = (e: BeforeUnloadEvent) => {
      const s = store.getState();
      if (s.importing || (s.project.revision > 0 && s.saveStatus !== 'saved')) {
        e.preventDefault();
        e.returnValue = '';
      }
    };
    window.addEventListener('beforeunload', warn);
    return () => window.removeEventListener('beforeunload', warn);
  }, [store]);
  return <WorkspaceContext.Provider value={store}>{children}</WorkspaceContext.Provider>;
}
