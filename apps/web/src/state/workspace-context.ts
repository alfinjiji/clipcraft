import { createContext, useContext } from 'react';
import { useStore } from 'zustand';
import type { WorkspaceState, WorkspaceStore } from './workspace-store';
export const WorkspaceContext = createContext<WorkspaceStore | null>(null);
export function useWorkspace<T>(selector: (state: WorkspaceState) => T): T {
  const store = useContext(WorkspaceContext);
  if (!store) throw new Error('WorkspaceProvider is required.');
  return useStore(store, selector);
}
