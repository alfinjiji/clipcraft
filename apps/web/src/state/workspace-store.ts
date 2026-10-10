import { createStore } from 'zustand/vanilla';
import {
  createProject,
  sequenceOf,
  makeClip,
  floorFrames,
  validateProject,
  parseProject,
  serializeProject,
} from '@clipcraft/project-schema';
import { EditorSession, linkedClips, seekFrame } from '@clipcraft/editor-core';
import type { Command } from '@clipcraft/editor-core';
import {
  LocalRepository,
  Autosaver,
  sameAssetMetadata,
  checkFileSize,
  MediaImportFailure,
} from '@clipcraft/media-engine';
import type { ProjectSummary, ImportProgress } from '@clipcraft/media-engine';
import type { Project, Track } from '@clipcraft/project-schema';
import { readMedia, verifyMediaHash } from '../services/import-media';
import type { AspectRatio, ClipId } from '@clipcraft/project-schema';
import type { PlaybackState } from '@clipcraft/rendering';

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
    readonly previewScale: 'fit' | '50' | '75' | '100';
  };
  layout: {
    readonly mediaWidth: number;
    readonly propertiesWidth: number;
    readonly timelineHeight: number;
    readonly propertiesOpen: boolean;
  };
  project: Project;
  canUndo: boolean;
  canRedo: boolean;
  ready: boolean;
  saveStatus: 'unsaved' | 'saving' | 'saved' | 'error';
  savedRevision: number | null;
  error: string | null;
  projects: ProjectSummary[];
  missingAssets: string[];
  importing: boolean;
  importProgress: ImportProgress | null;
  importChoice: { name: string; reason: string } | null;
  importVideoOnly: () => Promise<void>;
  initialize: () => Promise<void>;
  execute: (command: Command | Command[]) => boolean;
  undo: () => void;
  redo: () => void;
  addTrack: (kind: Track['kind']) => void;
  addAssetClip: (assetId: string) => void;
  splitSelected: () => void;
  duplicateSelected: () => void;
  deleteSelected: () => void;
  setPlayhead: (frame: number) => void;
  save: () => Promise<void>;
  newProject: () => Promise<void>;
  openProject: (id: string, recover?: boolean) => Promise<void>;
  restoreManifest: (text: string) => Promise<void>;
  reopenStored: () => Promise<void>;
  downloadManifest: () => void;
  importMedia: (file: File, relinkId?: string, videoOnly?: boolean) => Promise<void>;
  cancelImport: () => void;
  clearError: () => void;
  reportError: (message: string) => void;
  selectedTool: Tool;
  selectedTimelineItem: ClipId | null;
  playbackUi: PlaybackState;
  seekSerial: number;
  updatePlayback: (state: PlaybackState) => void;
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

export function createWorkspaceStore(repository = new LocalRepository()) {
  const fresh = () =>
    createProject(crypto.randomUUID(), crypto.randomUUID(), new Date().toISOString());
  let session = new EditorSession(fresh()),
    saver: Autosaver | null = null,
    initializing: Promise<void> | null = null,
    importJob: AbortController | null = null;
  let pendingVideoOnly: File | null = null;
  const date = () => new Date().toISOString();
  const uid = () => crypto.randomUUID();
  const store = createStore<WorkspaceState>()((set, get) => {
    const remember = (id: string) => {
      try {
        sessionStorage.setItem('clipcraft-active-project', id);
      } catch {
        /* session preference is optional, durable project storage remains authoritative */
      }
    };
    const refresh = () => {
      void repository
        .list()
        .then((projects) => set({ projects }))
        .catch(() => {});
    };
    const startSaver = (expected: number | null) => {
      saver?.discard();
      saver = new Autosaver(
        repository,
        expected,
        (revision) => {
          remember(session.project.id);
          set({
            savedRevision: revision,
            saveStatus: get().project.revision === revision ? 'saved' : 'unsaved',
          });
          refresh();
        },
        (error) =>
          set({
            saveStatus: 'error',
            error: error instanceof Error ? error.message : String(error),
          }),
        500,
        () => set({ saveStatus: 'saving' }),
      );
    };
    const publish = () => {
      const p = session.project;
      const s = sequenceOf(p);
      const failed = get().saveStatus === 'error';
      set({
        project: p,
        canUndo: session.canUndo,
        canRedo: session.canRedo,
        selectedTimelineItem: s.clips.some((c) => c.id === get().selectedTimelineItem)
          ? get().selectedTimelineItem
          : null,
        playbackUi: {
          status: 'paused',
          message: null,
          playheadFrame: seekFrame(s, get().playbackUi.playheadFrame),
        },
        saveStatus: failed ? 'error' : 'unsaved',
        error: failed ? get().error : null,
      });
      if (!saver) startSaver(null);
      saver!.queue(p);
    };
    const execute = (command: Command | Command[]) => {
      if (!get().ready) {
        set({ error: 'Wait for project storage to finish loading.' });
        return false;
      }
      const r = session.execute(command, date());
      if (!r.ok) {
        set({ error: r.error });
        return false;
      }
      if (r.project !== get().project) publish();
      return true;
    };
    const beforeSwitch = async () => {
      if (get().importing)
        throw new Error('Finish or cancel media import before switching projects.');
      await saver?.flush();
      if (get().saveStatus === 'error')
        throw new Error(
          'Save failed. Download your manifest and resolve the storage error before switching.',
        );
    };
    const accept = async (p: Project, expected: number | null, dirty: boolean) => {
      const validated = validateProject(p);
      const missingAssets = await repository.missing(validated);
      pendingVideoOnly = null;
      session = new EditorSession(validated);
      remember(validated.id);
      startSaver(expected);
      set({
        project: session.project,
        canUndo: false,
        canRedo: false,
        selectedTimelineItem: null,
        importChoice: null,
        playbackUi: { status: 'paused', playheadFrame: 0, message: null },
        savedRevision: expected,
        saveStatus: dirty ? 'unsaved' : 'saved',
        error: null,
        missingAssets,
      });
      if (dirty) saver!.queue(p);
    };
    const guarded = async (action: () => Promise<void>) => {
      try {
        await action();
      } catch (error) {
        set({ error: error instanceof Error ? error.message : String(error) });
      }
    };
    const switchProject = (action: () => Promise<void>) =>
      guarded(async () => {
        if (!get().ready) throw new Error('Project loading is already in progress.');
        set({ ready: false });
        try {
          await action();
        } finally {
          set({ ready: true });
        }
      });
    return {
      settings: { previewScale: 'fit' },
      layout: { ...initialLayout },
      project: session.project,
      canUndo: false,
      canRedo: false,
      ready: true,
      saveStatus: 'unsaved',
      savedRevision: null,
      error: null,
      projects: [],
      missingAssets: [],
      importing: false,
      importProgress: null,
      importChoice: null,
      clearError: () => set({ error: null }),
      reportError: (message) => set({ error: message }),
      initialize: () => {
        if (!initializing) {
          set({ ready: false });
          initializing = guarded(async () => {
            await repository.recoverImports();
            const projects = await repository.list();
            set({ projects });
            let remembered: string | null = null;
            try {
              remembered = sessionStorage.getItem('clipcraft-active-project');
            } catch {
              /* optional */
            }
            const selected = projects.find((p) => p.id === remembered) ?? projects[0];
            if (selected) {
              const loaded = await repository.load(selected.id);
              await accept(loaded.project, loaded.storedRevision, false);
            }
          }).finally(() => set({ ready: true }));
        }
        return initializing;
      },
      execute,
      undo: () => {
        if (!get().ready) return;
        const r = session.undo(date());
        if (r.ok) publish();
        else set({ error: r.error });
      },
      redo: () => {
        if (!get().ready) return;
        const r = session.redo(date());
        if (r.ok) publish();
        else set({ error: r.error });
      },
      addTrack: (kind) => {
        const s = sequenceOf(session.project);
        execute({
          type: 'addTrack',
          track: {
            id: uid(),
            name: `${kind === 'visual' ? 'Video' : 'Audio'} ${s.tracks.filter((t) => t.kind === kind).length + 1}`,
            kind,
            visible: true,
            muted: false,
            locked: false,
            clipIds: [],
          },
        });
      },
      addAssetClip: (assetId) => {
        try {
          const s = sequenceOf(session.project);
          const asset = session.project.assets.find((a) => a.id === assetId);
          if (!asset) throw new Error('Asset missing.');
          const video = asset.streams.find((st) => st.kind === 'video'),
            audio = asset.streams.find((st) => st.kind === 'audio');
          const primary = video ?? audio;
          if (!primary) throw new Error('Image placement is deferred.');
          const duration = floorFrames(primary.duration, s.fps);
          if (duration < 1) throw new Error('Media is shorter than one timeline frame.');
          const commands: Command[] = [],
            clips = [];
          const group = video && audio ? uid() : null;
          for (const stream of [video, audio])
            if (stream) {
              const kind = stream.kind === 'video' ? 'visual' : 'audio';
              let track = s.tracks.find(
                (t) =>
                  t.kind === kind &&
                  !t.locked &&
                  !t.clipIds.some((id) => {
                    const c = s.clips.find((c) => c.id === id)!;
                    return (
                      c.startFrame < get().playbackUi.playheadFrame + duration &&
                      c.startFrame + c.durationFrames > get().playbackUi.playheadFrame
                    );
                  }),
              );
              if (!track) {
                track = {
                  id: uid(),
                  name: `${kind === 'visual' ? 'Video' : 'Audio'} ${s.tracks.filter((t) => t.kind === kind).length + 1}`,
                  kind,
                  visible: true,
                  muted: false,
                  locked: false,
                  clipIds: [],
                };
                commands.push({ type: 'addTrack', track });
              }
              const c = makeClip(
                uid(),
                asset,
                stream,
                track.id,
                get().playbackUi.playheadFrame,
                duration,
                s.fps,
              );
              if (video && audio) {
                c.sourceIn = video.start;
                c.sourceOut = makeClip(
                  c.id,
                  asset,
                  video,
                  track.id,
                  c.startFrame,
                  duration,
                  s.fps,
                ).sourceOut;
                c.linkGroupId = group;
              }
              clips.push(c);
            }
          commands.push({ type: 'insert', clips });
          if (execute(commands)) set({ selectedTimelineItem: clips[0]!.id });
        } catch (error) {
          set({ error: String(error) });
        }
      },
      splitSelected: () => {
        const id = get().selectedTimelineItem;
        if (id) {
          const cs = linkedClips(sequenceOf(session.project), id);
          execute({
            type: 'split',
            clipId: id,
            frame: get().playbackUi.playheadFrame,
            newIds: cs.map(uid),
            groupIds: [uid(), uid()],
          });
        }
      },
      duplicateSelected: () => {
        const id = get().selectedTimelineItem;
        if (id) {
          const cs = linkedClips(sequenceOf(session.project), id);
          const newIds = cs.map(uid);
          if (
            execute({
              type: 'duplicate',
              clipId: id,
              startFrame: cs[0]!.startFrame + cs[0]!.durationFrames,
              newIds,
              groupId: cs.length === 2 ? uid() : null,
            })
          )
            set({ selectedTimelineItem: newIds[0]! });
        }
      },
      deleteSelected: () => {
        const id = get().selectedTimelineItem;
        if (id) execute({ type: 'delete', clipId: id });
      },
      setPlayhead: (frame) =>
        set({
          seekSerial: get().seekSerial + 1,
          playbackUi: {
            status: 'paused',
            message: null,
            playheadFrame: seekFrame(sequenceOf(session.project), frame),
          },
        }),
      save: () =>
        guarded(async () => {
          if (!saver) startSaver(null);
          if (get().savedRevision === session.project.revision) return;
          set({ saveStatus: 'saving' });
          saver!.queue(session.project);
          await saver!.flush();
        }),
      newProject: () =>
        switchProject(async () => {
          await beforeSwitch();
          await accept(fresh(), null, true);
          await get().save();
          refresh();
        }),
      openProject: (id, recover = false) =>
        switchProject(async () => {
          await beforeSwitch();
          const loaded = await repository.load(id, recover);
          await accept(loaded.project, loaded.storedRevision, loaded.recovered);
          if (loaded.warning) set({ error: loaded.warning });
        }),
      reopenStored: () =>
        switchProject(async () => {
          if (get().importing) throw new Error('Cancel import first.');
          const loaded = await repository.load(session.project.id);
          await accept(loaded.project, loaded.storedRevision, false);
        }),
      restoreManifest: (text) =>
        switchProject(async () => {
          const p = parseProject(text);
          await beforeSwitch();
          await accept(
            { ...p, id: uid(), revision: 0, createdAt: date(), updatedAt: date() },
            null,
            true,
          );
          await get().save();
          refresh();
        }),
      downloadManifest: () => {
        const url = URL.createObjectURL(
          new Blob([serializeProject(session.project)], { type: 'application/json' }),
        );
        const a = document.createElement('a');
        a.href = url;
        a.download = 'project.clipcraft.json';
        a.click();
        setTimeout(() => URL.revokeObjectURL(url), 1000);
      },
      cancelImport: () => {
        if (get().importProgress?.stage === 'committing') return;
        importJob?.abort();
        pendingVideoOnly = null;
        set({ importChoice: null });
      },
      importVideoOnly: async () => {
        const file = pendingVideoOnly;
        if (!file) return;
        pendingVideoOnly = null;
        set({ importChoice: null });
        await get().importMedia(file, undefined, true);
      },
      importMedia: (file, relinkId, videoOnly = false) =>
        guarded(async () => {
          if (!get().ready) throw new Error('Wait for project loading.');
          checkFileSize(file.size);
          if (importJob) throw new Error('Another import is active.');
          pendingVideoOnly = null;
          importJob = new AbortController();
          const signal = importJob.signal;
          const progress = (importProgress: ImportProgress) => set({ importProgress });
          set({
            importing: true,
            error: null,
            importChoice: null,
            importProgress: { stage: 'inspecting', completedBytes: 0, totalBytes: file.size },
          });
          try {
            const original = relinkId
              ? session.project.assets.find((a) => a.id === relinkId)
              : undefined;
            const asset = await readMedia(
              file,
              relinkId ?? uid(),
              signal,
              progress,
              videoOnly ||
                (!!original &&
                  original.kind === 'video' &&
                  !original.streams.some((s) => s.kind === 'audio')),
            );
            validateProject({
              ...session.project,
              assets: relinkId ? session.project.assets : [...session.project.assets, asset],
            });
            const verifyHash = (blob: Blob) => verifyMediaHash(blob, signal, progress);
            if (importJob.signal.aborted) throw new Error('Media import cancelled.');
            if (relinkId) {
              if (!original || original.hash !== asset.hash || !sameAssetMetadata(original, asset))
                throw new Error(
                  'Relink rejected: bytes or stream metadata differ from the original.',
                );
              await repository.storeAsset(original, file, verifyHash, { signal, progress });
              set({ missingAssets: get().missingAssets.filter((id) => id !== relinkId) });
            } else {
              await repository.storeAsset(asset, file, verifyHash, { signal, progress });
              execute({ type: 'registerAsset', asset });
            }
          } catch (error) {
            if (
              !relinkId &&
              !videoOnly &&
              error instanceof MediaImportFailure &&
              error.videoOnlyAvailable &&
              !signal.aborted
            ) {
              pendingVideoOnly = file;
              set({ importChoice: { name: file.name, reason: error.message } });
              return;
            }
            throw error;
          } finally {
            importJob = null;
            set({ importing: false, importProgress: null });
          }
        }),
      selectedTool: 'Media',
      selectedTimelineItem: null,
      playbackUi: { status: 'paused', playheadFrame: 0, message: null },
      seekSerial: 0,
      updatePlayback: (playbackUi) => set({ playbackUi }),
      timelineZoom: 100,
      renameProject: (name) => {
        execute({ type: 'rename', name });
      },
      selectTool: (selectedTool) => set({ selectedTool }),
      selectTimelineItem: (id) =>
        set({
          selectedTimelineItem: sequenceOf(session.project).clips.some((c) => c.id === id)
            ? id
            : null,
        }),
      setPreviewRatio: (previewRatio) => {
        const [width, height] =
          previewRatio === '16:9'
            ? [1920, 1080]
            : previewRatio === '9:16'
              ? [1080, 1920]
              : [1080, 1080];
        execute({ type: 'sequenceSize', width: width!, height: height! });
      },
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
    };
  });
  return store;
}
export type WorkspaceStore = ReturnType<typeof createWorkspaceStore>;
