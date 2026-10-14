import { transitionWindow, transitionActive } from '@clipcraft/project-schema';
import { selectedClipId } from '../../state/workspace-store';
import { useContext, useEffect, useRef, useState } from 'react';
import type { PointerEvent } from 'react';
import { sequenceOf, extent } from '@clipcraft/project-schema';
import type { Clip } from '@clipcraft/project-schema';
import { snapFrame, linkedClips, applyCommand } from '@clipcraft/editor-core';
import type { Command } from '@clipcraft/editor-core';
import {
  useWorkspace,
  useWorkspaceDocument,
  WorkspaceContext,
} from '../../state/workspace-context';
interface Gesture {
  clipId: string;
  kind: 'move' | 'trimStart' | 'trimEnd';
  frame: number;
  trackId: string;
  snap: number | null;
  valid: boolean;
}
/** Only transport markers subscribe to the clock; clip/transition DOM follows document edits. */
function TimelineRuler({ horizon, ppf, end }: { horizon: number; ppf: number; end: number }) {
  const frame = useWorkspace((s) => s.playbackUi.playheadFrame),
    store = useContext(WorkspaceContext)!;
  return (
    <div className="ruler-row">
      <span className="ruler-label">Frames</span>
      <div
        className="real-ruler"
        aria-label="Seek timeline"
        role="slider"
        tabIndex={0}
        aria-valuemin={0}
        aria-valuemax={end}
        aria-valuenow={frame}
        onClick={(e) => {
          const state = store.getState();
          state.selectTimelineItem(null);
          state.setPlayhead(
            Math.round((e.clientX - e.currentTarget.getBoundingClientRect().left) / ppf),
          );
        }}
        onKeyDown={(e) => {
          if (e.key === 'Home' || e.key === 'End') {
            e.preventDefault();
            store.getState().setPlayhead(e.key === 'Home' ? 0 : end);
          }
        }}
      >
        {Array.from({ length: Math.ceil(horizon / 30) + 1 }, (_, i) => (
          <span key={i} style={{ left: i * 30 * ppf }}>
            {i * 30}
          </span>
        ))}
      </div>
    </div>
  );
}
function TimelinePlayhead({ ppf }: { ppf: number }) {
  const frame = useWorkspace((s) => s.playbackUi.playheadFrame);
  return (
    <div
      className="real-playhead"
      style={{ left: 170 + frame * ppf }}
      aria-label={`Playhead at frame ${frame}`}
    />
  );
}
function TimelineSeek({ end }: { end: number }) {
  const frame = useWorkspace((s) => s.playbackUi.playheadFrame),
    store = useContext(WorkspaceContext)!;
  return (
    <label>
      Seek frame{' '}
      <input
        aria-label="Seek frame"
        type="number"
        min="0"
        max={end}
        value={frame}
        onChange={(e) => store.getState().setPlayhead(Number(e.target.value))}
      />
    </label>
  );
}
export function TimelinePanel() {
  const state = useWorkspaceDocument(),
    store = useContext(WorkspaceContext)!;
  const s = sequenceOf(state.project);
  const [gesture, setGesture] = useState<Gesture | null>(null);
  const cancelGesture = useRef<(() => void) | null>(null);
  const timeline = useRef<HTMLElement>(null);
  const scroll = useRef<HTMLDivElement>(null);
  const ppf = (3 * state.timelineZoom) / 100;
  const horizon = Math.max(300, extent(s) + 60);
  const width = horizon * ppf;
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const current = store.getState();
      if (e.key === 'Escape') {
        cancelGesture.current?.();
        return;
      }
      const target = e.target as HTMLElement;
      if (target.matches('input,select,textarea') || target.isContentEditable) return;
      const mod = e.ctrlKey || e.metaKey;
      if (mod && e.key.toLowerCase() === 's') {
        e.preventDefault();
        void current.save();
        return;
      }
      if (mod && e.key.toLowerCase() === 'z') {
        e.preventDefault();
        if (e.shiftKey) current.redo();
        else current.undo();
        return;
      }
      if (mod && e.key.toLowerCase() === 'y') {
        e.preventDefault();
        current.redo();
        return;
      }
      if (!timeline.current?.contains(target)) return;
      if (e.key === 'Delete' || e.key === 'Backspace') {
        e.preventDefault();
        current.deleteSelected();
      } else if (e.key.toLowerCase() === 's' && !mod) {
        e.preventDefault();
        current.splitSelected();
      } else if (mod && e.key.toLowerCase() === 'd') {
        e.preventDefault();
        current.duplicateSelected();
      } else if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
        e.preventDefault();
        const delta = (e.key === 'ArrowRight' ? 1 : -1) * (e.shiftKey ? 10 : 1);
        const seq = sequenceOf(current.project),
          c = seq.clips.find((c) => c.id === selectedClipId(current));
        if (c)
          current.execute({
            type: 'move',
            clipId: c.id,
            startFrame: c.startFrame + delta,
            trackId: c.trackId,
          });
        else current.setPlayhead(current.playbackUi.playheadFrame + delta);
      }
    };
    window.addEventListener('keydown', key);
    return () => {
      window.removeEventListener('keydown', key);
      cancelGesture.current?.();
    };
  }, [store]);
  function zoomTo(zoom: number) {
    const left = scroll.current?.scrollLeft ?? 0;
    const frame = store.getState().playbackUi.playheadFrame,
      anchor = frame * ppf - left;
    state.setTimelineZoom(zoom);
    requestAnimationFrame(() => {
      if (scroll.current) scroll.current.scrollLeft = (frame * 3 * zoom) / 100 - anchor;
    });
  }
  function start(e: PointerEvent<HTMLButtonElement>, c: Clip, kind: Gesture['kind']) {
    if (e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    state.selectTimelineItem(c.id);
    const el = e.currentTarget;
    el.focus();
    const initialX = e.clientX,
      initialScroll = scroll.current?.scrollLeft ?? 0,
      revision = state.project.revision,
      playhead = store.getState().playbackUi.playheadFrame;
    let preview: Gesture | null = null;
    const members = linkedClips(s, c.id).map((x) => x.id);
    el.setPointerCapture(e.pointerId);
    const command = (g: Gesture): Command =>
      g.kind === 'move'
        ? { type: 'move', clipId: c.id, startFrame: g.frame, trackId: g.trackId }
        : { type: g.kind, clipId: c.id, frame: g.frame };
    const cleanup = () => {
      el.removeEventListener('pointermove', move);
      el.removeEventListener('pointerup', finish);
      el.removeEventListener('pointercancel', cancel);
      el.removeEventListener('lostpointercapture', cancel);
      if (el.hasPointerCapture(e.pointerId)) el.releasePointerCapture(e.pointerId);
      cancelGesture.current = null;
      setGesture(null);
    };
    const cancel = () => cleanup();
    const move = (event: globalThis.PointerEvent) => {
      const delta = Math.round(
        (event.clientX - initialX + (scroll.current?.scrollLeft ?? 0) - initialScroll) / ppf,
      );
      const raw = (kind === 'trimEnd' ? c.startFrame + c.durationFrames : c.startFrame) + delta;
      const lane = document
        .elementFromPoint(event.clientX, event.clientY)
        ?.closest<HTMLElement>('[data-track-id]');
      const trackId = kind === 'move' ? (lane?.dataset.trackId ?? c.trackId) : c.trackId;
      let frame = raw,
        snap: number | null = null;
      const test = (value: number) =>
        applyCommand(
          state.project,
          command({ clipId: c.id, kind, frame: value, trackId, snap: null, valid: true }),
          state.project.updatedAt,
        ).ok;
      if (!event.altKey && state.project.timelineSettings.snapping) {
        const snapped = snapFrame(
          s,
          raw,
          members,
          playhead,
          ppf,
          state.project.timelineSettings.snapPixels,
          test,
        );
        frame = snapped.frame;
        snap = snapped.targetId ? frame : null;
      }
      preview = { clipId: c.id, kind, frame, trackId, snap, valid: test(frame) };
      setGesture(preview);
    };
    const finish = () => {
      const g = preview;
      cleanup();
      if (g) {
        const current = store.getState();
        if (current.project.revision !== revision || !current.ready) {
          current.reportError('Project changed during the gesture. The preview was discarded.');
          return;
        }
        current.execute(command(g));
      }
    };
    el.addEventListener('pointermove', move);
    el.addEventListener('pointerup', finish, { once: true });
    el.addEventListener('pointercancel', cancel, { once: true });
    el.addEventListener('lostpointercapture', cancel, { once: true });
    cancelGesture.current = cancel;
  }
  function view(c: Clip) {
    if (!gesture) return c;
    const selected = s.clips.find((x) => x.id === gesture.clipId)!;
    if (c.id !== selected.id && (!c.linkGroupId || c.linkGroupId !== selected.linkGroupId))
      return c;
    if (gesture.kind === 'move')
      return { ...c, startFrame: c.startFrame + gesture.frame - selected.startFrame };
    if (gesture.kind === 'trimStart')
      return {
        ...c,
        startFrame: gesture.frame,
        durationFrames: c.startFrame + c.durationFrames - gesture.frame,
      };
    return { ...c, durationFrames: gesture.frame - c.startFrame };
  }
  return (
    <section ref={timeline} className="timeline-panel" aria-label="Timeline" tabIndex={-1}>
      <div className="timeline-toolbar">
        <div className="timeline-title">
          <h2>Timeline</h2>
          <span className="subtle-label">
            {s.clips.length} clips · {s.fps.num}/{s.fps.den} FPS
          </span>
        </div>
        <div className="timeline-actions">
          <button onClick={() => state.addTrack('visual')}>Add video track</button>
          <button onClick={() => state.addTrack('audio')}>Add audio track</button>
          <button disabled={!selectedClipId(state)} onClick={state.splitSelected}>
            Split
          </button>
          <button disabled={!selectedClipId(state)} onClick={state.duplicateSelected}>
            Duplicate
          </button>
          <button disabled={!state.timelineSelection} onClick={state.deleteSelected}>
            {state.timelineSelection?.kind === 'transition' ? 'Delete transition' : 'Delete clip'}
          </button>
        </div>
        <div className="zoom-controls">
          <button
            aria-label="Zoom out timeline"
            disabled={state.timelineZoom === 50}
            onClick={() => zoomTo(state.timelineZoom - 10)}
          >
            −
          </button>
          <label className="sr-only" htmlFor="timeline-zoom">
            Timeline zoom
          </label>
          <input
            id="timeline-zoom"
            type="range"
            min="50"
            max="200"
            step="10"
            value={state.timelineZoom}
            onChange={(e) => zoomTo(Number(e.target.value))}
          />
          <button
            aria-label="Zoom in timeline"
            disabled={state.timelineZoom === 200}
            onClick={() => zoomTo(state.timelineZoom + 10)}
          >
            +
          </button>
          <output>{state.timelineZoom}%</output>
        </div>
      </div>
      <div className="timeline-scroll" ref={scroll}>
        <div
          className="real-timeline-content"
          data-testid="timeline-guide"
          style={{ width: width + 170 }}
        >
          <TimelineRuler horizon={horizon} ppf={ppf} end={extent(s)} />
          {s.trackOrder
            .slice()
            .reverse()
            .map((id) => {
              const t = s.tracks.find((t) => t.id === id)!;
              return (
                <div className={`real-track ${t.kind === 'audio' ? 'audio-track' : ''}`} key={id}>
                  <div className="real-track-header">
                    <strong>{t.name}</strong>
                    <div>
                      <button
                        aria-label={`${t.locked ? 'Unlock' : 'Lock'} ${t.name}`}
                        onClick={() =>
                          state.execute({
                            type: 'trackFlag',
                            trackId: id,
                            flag: 'locked',
                            value: !t.locked,
                          })
                        }
                      >
                        {t.locked ? 'Unlock' : 'Lock'}
                      </button>
                      <button
                        aria-label={`${t.kind === 'visual' ? (t.visible ? 'Hide' : 'Show') : t.muted ? 'Unmute' : 'Mute'} ${t.name}`}
                        disabled={t.locked}
                        onClick={() =>
                          state.execute({
                            type: 'trackFlag',
                            trackId: id,
                            flag: t.kind === 'visual' ? 'visible' : 'muted',
                            value: t.kind === 'visual' ? !t.visible : !t.muted,
                          })
                        }
                      >
                        {t.kind === 'visual'
                          ? t.visible
                            ? 'Hide'
                            : 'Show'
                          : t.muted
                            ? 'Unmute'
                            : 'Mute'}
                      </button>
                      <button
                        aria-label={`Raise ${t.name}`}
                        disabled={t.locked || s.trackOrder.indexOf(id) === s.trackOrder.length - 1}
                        onClick={() =>
                          state.execute({
                            type: 'reorderTrack',
                            trackId: id,
                            index: s.trackOrder.indexOf(id) + 1,
                          })
                        }
                      >
                        ↑
                      </button>
                      <button
                        aria-label={`Lower ${t.name}`}
                        disabled={t.locked || s.trackOrder.indexOf(id) === 0}
                        onClick={() =>
                          state.execute({
                            type: 'reorderTrack',
                            trackId: id,
                            index: s.trackOrder.indexOf(id) - 1,
                          })
                        }
                      >
                        ↓
                      </button>
                      <button
                        aria-label={`Remove ${t.name}`}
                        disabled={t.locked}
                        onClick={() => {
                          if (
                            !t.clipIds.length ||
                            window.confirm(
                              `Remove ${t.name} and its clips (including linked partners)? This can be undone.`,
                            )
                          )
                            state.execute({ type: 'removeTrack', trackId: id, confirmed: true });
                        }}
                      >
                        ×
                      </button>
                    </div>
                  </div>
                  <div className="real-lane" data-track-id={id}>
                    {s.transitions
                      .filter((edge) => edge.trackId === id)
                      .map((edge) => {
                        const w = transitionWindow(s, edge),
                          active = transitionActive(s, edge);
                        return (
                          <div
                            key={edge.id}
                            className={`timeline-transition ${active ? '' : 'inactive'}`}
                          >
                            <span
                              className="transition-window"
                              style={{ left: w.start * ppf, width: edge.durationFrames * ppf }}
                            />
                            <button
                              className="transition-marker"
                              style={{ left: w.cut * ppf - 12 }}
                              aria-label={`Select ${edge.kind} transition at frame ${w.cut}`}
                              aria-pressed={
                                state.timelineSelection?.kind === 'transition' &&
                                state.timelineSelection.id === edge.id
                              }
                              title={`${edge.kind} · ${edge.durationFrames} frames · window [${w.start}, ${w.end})${active ? '' : ' · inactive'}`}
                              onClick={() => state.selectTransition(edge.id)}
                            >
                              ⇄
                            </button>
                          </div>
                        );
                      })}
                    {s.clips
                      .filter((c) => c.trackId === id)
                      .map((c) => {
                        const v = view(c),
                          asset = {
                            name:
                              c.kind === 'text'
                                ? 'Title'
                                : c.kind === 'caption'
                                  ? 'Caption'
                                  : state.project.assets.find((a) => a.id === c.assetId)!.name,
                          };
                        return (
                          <div
                            className={`timeline-clip ${selectedClipId(state) === c.id ? 'selected' : ''} ${!c.enabled ? 'clip-disabled' : ''} ${gesture?.clipId === c.id && !gesture.valid ? 'invalid-gesture' : ''}`}
                            data-testid="timeline-clip"
                            data-clip-id={c.id}
                            data-start={c.startFrame}
                            data-duration={c.durationFrames}
                            key={c.id}
                            style={{
                              left: v.startFrame * ppf,
                              width: Math.max(3, v.durationFrames * ppf),
                            }}
                            role="group"
                            aria-label={`${asset.name} ${c.kind} clip`}
                          >
                            <button
                              className="clip-body"
                              aria-label={`Select ${asset.name} ${c.kind} clip`}
                              aria-pressed={selectedClipId(state) === c.id}
                              onClick={() => state.selectTimelineItem(c.id)}
                              onPointerDown={(e) => start(e, c, 'move')}
                            >
                              {asset.name}
                              <small>
                                {c.durationFrames}f{c.linkGroupId ? ' · linked' : ''}
                                {c.visualEffects &&
                                Object.values(c.visualEffects).some((e) => e?.enabled)
                                  ? ' · FX'
                                  : c.visualEffects &&
                                      Object.values(c.visualEffects).some((e) => e !== null)
                                    ? ' · FX off'
                                    : ''}
                                {c.assetId !== null && state.missingAssets.includes(c.assetId)
                                  ? ' · missing'
                                  : ''}
                              </small>
                            </button>
                            <button
                              className="trim-handle trim-left"
                              aria-label={`Trim start ${asset.name} ${c.kind}`}
                              disabled={t.locked}
                              onPointerDown={(e) => start(e, c, 'trimStart')}
                              onKeyDown={(e) => {
                                if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
                                  e.stopPropagation();
                                  e.preventDefault();
                                  state.execute({
                                    type: 'trimStart',
                                    clipId: c.id,
                                    frame: c.startFrame + (e.key === 'ArrowRight' ? 1 : -1),
                                  });
                                }
                              }}
                            />
                            <button
                              className="trim-handle trim-right"
                              aria-label={`Trim end ${asset.name} ${c.kind}`}
                              disabled={t.locked}
                              onPointerDown={(e) => start(e, c, 'trimEnd')}
                              onKeyDown={(e) => {
                                if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') {
                                  e.stopPropagation();
                                  e.preventDefault();
                                  state.execute({
                                    type: 'trimEnd',
                                    clipId: c.id,
                                    frame:
                                      c.startFrame +
                                      c.durationFrames +
                                      (e.key === 'ArrowRight' ? 1 : -1),
                                  });
                                }
                              }}
                            />
                          </div>
                        );
                      })}
                  </div>
                </div>
              );
            })}
          <TimelinePlayhead ppf={ppf} />
          {gesture?.snap !== null && gesture && (
            <div
              className="snap-indicator"
              style={{ left: 170 + gesture.snap! * ppf }}
              role="status"
            >
              Snap {gesture.snap}f
            </div>
          )}
        </div>
      </div>
      <div className="timeline-empty-note">
        {s.tracks.length === 0
          ? 'Add a track or import media to begin.'
          : 'Drag to move; handles trim; Alt disables snapping; Escape cancels.'}
        <TimelineSeek end={extent(s)} />
        <span>S split · Delete · Ctrl/⌘ D duplicate · Ctrl/⌘ Z undo</span>
      </div>
    </section>
  );
}
