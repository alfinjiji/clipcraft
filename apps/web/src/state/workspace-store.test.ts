import { describe, it, expect } from 'vitest';
import { createWorkspaceStore } from './workspace-store';
describe('workspace state boundaries', () => {
  it('starts with an actual empty session and a single authoritative empty document and no simulated transport', () => {
    const s = createWorkspaceStore().getState();
    expect(s.project.name).toBe('Untitled project');
    expect(s.selectedTimelineItem).toBeNull();
    expect(s.playbackUi).toEqual({ status: 'unavailable', playheadFrame: 0 });
    expect(s).not.toHaveProperty('clips');
    expect(s).not.toHaveProperty('tracks');
  });
  it('renames and normalizes identity without changing transient selection or playback', () => {
    const store = createWorkspaceStore();
    store.getState().selectTool('Text');
    store.getState().renameProject('  Summer film  ');
    expect(store.getState().project.name).toBe('Summer film');
    expect(store.getState().selectedTool).toBe('Text');
    store.getState().renameProject('   ');
    expect(store.getState().project.name).toBe('Untitled project');
  });
  it('bounds layout and zoom, handles invalid values, and restores defaults', () => {
    const store = createWorkspaceStore();
    const s = store.getState();
    s.setPanelSize('mediaWidth', 10000);
    expect(store.getState().layout.mediaWidth).toBe(380);
    s.setPanelSize('timelineHeight', -1);
    expect(store.getState().layout.timelineHeight).toBe(190);
    s.setTimelineZoom(Number.NaN);
    expect(store.getState().timelineZoom).toBe(50);
    s.toggleProperties();
    expect(store.getState().layout.propertiesOpen).toBe(false);
    s.resetLayout();
    expect(store.getState().layout.propertiesOpen).toBe(true);
    expect(store.getState().timelineZoom).toBe(100);
  });
  it('keeps preview settings and selection transient and isolated between sessions', () => {
    const a = createWorkspaceStore();
    const b = createWorkspaceStore();
    a.getState().setPreviewRatio('9:16');
    a.getState().setPreviewScale('50');
    a.getState().selectTimelineItem('test-selection-id');
    expect(a.getState().settings).toEqual({ previewRatio: '9:16', previewScale: '50' });
    expect(b.getState().selectedTimelineItem).toBeNull();
    expect(b.getState().settings.previewRatio).toBe('16:9');
  });
});
