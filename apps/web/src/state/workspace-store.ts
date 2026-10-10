import { createStore } from 'zustand/vanilla';
import { normalizeProjectName } from '@clipcraft/project-schema';
import type { AspectRatio, ClipId, ProjectReference } from '@clipcraft/project-schema';

export const tools = [
  'Media',
  'Audio',
  'Text',
  'Captions',
  'Transitions',
  'Effects',
  'Filters',
] as const;
export type Tool = (typeof tools)[number];
export interface WorkspaceState {
  settings: {
    readonly previewRatio: AspectRatio;
    readonly previewScale: 'fit' | '50' | '75' | '100';
  };
  layout: {
    readonly mediaWidth: number;
    readonly propertiesWidth: number;
    readonly timelineHeight: number;
    readonly propertiesOpen: boolean;
  };
  activeProject: ProjectReference;
  selectedTool: Tool;
  selectedTimelineItem: ClipId | null;
  playbackUi: { readonly status: 'unavailable'; readonly playheadFrame: 0 };
  timelineZoom: number;
  renameProject: (name: string) => void;
  selectTool: (tool: Tool) => void;
  selectTimelineItem: (id: ClipId | null) => void;
  setPreviewRatio: (ratio: AspectRatio) => void;
  setPreviewScale: (scale: WorkspaceState['settings']['previewScale']) => void;
  setPanelSize: (panel: 'mediaWidth' | 'propertiesWidth' | 'timelineHeight', value: number) => void;
  toggleProperties: () => void;
  setTimelineZoom: (value: number) => void;
  resetLayout: () => void;
}
const initialLayout = {
  mediaWidth: 258,
  propertiesWidth: 254,
  timelineHeight: 242,
  propertiesOpen: true,
};
const bounds = {
  mediaWidth: [210, 380],
  propertiesWidth: [220, 380],
  timelineHeight: [190, 400],
} as const;
function clamp(value: number, min: number, max: number): number {
  return Number.isFinite(value) ? Math.round(Math.min(max, Math.max(min, value))) : min;
}

export function createWorkspaceStore() {
  return createStore<WorkspaceState>()((set) => ({
    settings: { previewRatio: '16:9', previewScale: 'fit' },
    layout: { ...initialLayout },
    activeProject: { id: 'local-session', name: 'Untitled project' },
    selectedTool: 'Media',
    selectedTimelineItem: null,
    playbackUi: { status: 'unavailable', playheadFrame: 0 },
    timelineZoom: 100,
    renameProject: (name) =>
      set((state) => ({
        activeProject: { ...state.activeProject, name: normalizeProjectName(name) },
      })),
    selectTool: (selectedTool) => set({ selectedTool }),
    selectTimelineItem: (selectedTimelineItem) => set({ selectedTimelineItem }),
    setPreviewRatio: (previewRatio) =>
      set((state) => ({ settings: { ...state.settings, previewRatio } })),
    setPreviewScale: (previewScale) =>
      set((state) => ({ settings: { ...state.settings, previewScale } })),
    setPanelSize: (panel, value) =>
      set((state) => ({
        layout: { ...state.layout, [panel]: clamp(value, bounds[panel][0], bounds[panel][1]) },
      })),
    toggleProperties: () =>
      set((state) => ({
        layout: { ...state.layout, propertiesOpen: !state.layout.propertiesOpen },
      })),
    setTimelineZoom: (value) => set({ timelineZoom: clamp(value, 50, 200) }),
    resetLayout: () => set({ layout: { ...initialLayout }, timelineZoom: 100 }),
  }));
}
export type WorkspaceStore = ReturnType<typeof createWorkspaceStore>;
