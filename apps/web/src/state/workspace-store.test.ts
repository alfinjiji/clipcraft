import { describe, it, expect } from 'vitest';
import { createWorkspaceStore } from './workspace-store';
describe('workspace state boundaries', () => {
  it('starts with an actual empty session and a single authoritative empty document and no simulated transport', () => {
    const s = createWorkspaceStore().getState();
    expect(s.project.name).toBe('Untitled project');
    expect(s.selectedTimelineItem).toBeNull();
    expect(s.playbackUi).toEqual({ status: 'paused', playheadFrame: 0, message: null });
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
  it('persists output shape while keeping view size and selection isolated between sessions', () => {
    const a = createWorkspaceStore();
    const b = createWorkspaceStore();
    a.getState().setPreviewRatio('9:16');
    a.getState().setPreviewScale('50');
    a.getState().selectTimelineItem('test-selection-id');
    expect(a.getState().settings).toEqual({ previewScale: '50' });
    expect(b.getState().selectedTimelineItem).toBeNull();
    expect(b.getState().project.sequences[0]!.width).toBe(1920);
    expect(a.getState().project.sequences[0]!.width).toBe(1080);
    expect(a.getState().project.sequences[0]!.height).toBe(1920);
    const revision = a.getState().project.revision;
    a.getState().setPlayhead(10);
    a.getState().updatePlayback({ status: 'playing', playheadFrame: 0, message: null });
    expect(a.getState().project.revision).toBe(revision);
  });
});
