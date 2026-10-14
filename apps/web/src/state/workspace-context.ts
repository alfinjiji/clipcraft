import { createContext, useContext } from 'react';
import { useStore } from 'zustand';
import { useShallow } from 'zustand/react/shallow';
import type { WorkspaceState, WorkspaceStore } from './workspace-store';
export const WorkspaceContext = createContext<WorkspaceStore | null>(null);
export function useWorkspace<T>(selector: (state: WorkspaceState) => T): T {
  const store = useContext(WorkspaceContext);
  if (!store) throw new Error('WorkspaceProvider is required.');
  return useStore(store, selector);
}
/** Document panels do not subscribe to the high-frequency transport cursor. */
export function useWorkspaceDocument() {
  return useWorkspace(
    useShallow((state) => {
      const { playbackUi, effectPreviewProject, ...documentState } = state;
      void playbackUi;
      void effectPreviewProject;
      return documentState;
    }),
  );
}
