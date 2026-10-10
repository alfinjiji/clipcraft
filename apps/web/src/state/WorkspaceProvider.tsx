import { useState } from 'react';
import type { ReactNode } from 'react';
import { createWorkspaceStore } from './workspace-store';
import { WorkspaceContext } from './workspace-context';
export function WorkspaceProvider({ children }: { children: ReactNode }) {
  const [store] = useState(createWorkspaceStore);
  return <WorkspaceContext.Provider value={store}>{children}</WorkspaceContext.Provider>;
}
