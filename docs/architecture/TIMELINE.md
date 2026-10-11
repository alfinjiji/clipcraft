# Timeline semantics

Status: approved semantics implemented in M2 and preserved by M3 video/audio preview. Image placement and text remain unimplemented.

This contract is independent of pointer coordinates and browser media clocks. Source files are immutable; commands alter references and parameters only.

## Exact time and invariants

A sequence has fixed FPS `p/q` with positive coprime integer numerator/denominator. Frame `n` begins at exact seconds `n*q/p`. Clip `startFrame` and `durationFrames` are nonnegative safe integers, with duration at least one. Initial validation bounds sequence duration to 24 hours and rejects unsafe arithmetic; qualification targets are much smaller. Intervals are half-open `[startFrame, startFrame + durationFrames)`.

Source times are canonical rational seconds `{num: decimal-string, den: positive-decimal-string}`. Use BigInt arithmetic internally; normalize by GCD and serialize strings, never native BigInt. Positive speed is a rational `a/b`; MVP accepts only `1/1`. For sequence time `t`, clip start time `T`, and source in-point `I`:

```text
sourceTime(t) = I + (t - T) * a/b
sourceSpan = durationFrames * q/p * a/b
```

Do not round source offsets on split/trim. Browser timestamps are rounded once at the adapter boundary using nearest integer microseconds with ties upward for nonnegative values. Derived timestamps come from absolute exact times, never accumulated rounded deltas. Variable-frame-rate media uses actual presentation timestamps, not a guessed source FPS. FPS changes to an existing edited sequence are out of MVP; export FPS conversion does not alter the document.

Example: at 30 FPS, a clip starts at frame 90, lasts 120 frames, and has sourceIn 2 seconds. Splitting at frame 150 creates durations 60/60 and right sourceIn 4 seconds. At 30000/1001 FPS the same 60-frame offset is exactly 1001/500 seconds; preserve that rational.

## Tracks, clips and links

Sequence `trackOrder` is bottom-to-top visual order; audio tracks have no z-order effect. Track kind is visual or audio; clips are video/image/text or audio respectively. Clip lists are evaluated by start then stable ID, not incidental array order. MVP prohibits within-track overlaps; overlays and overlapping audio use additional tracks. Empty intervals render sequence background and silence.

Hidden visual tracks do not render in preview or export; muted audio tracks do not mix. Locking prohibits editing, including moving out of a track, but does not change output. A linked video/audio pair lives on visual/audio tracks with shared `linkGroupId`, original stream references, matching placement and source mapping. Linked edits operate atomically by default. Unlink is explicit and undoable; selecting only one member cannot silently desynchronize the group. Embedded video audio is not mixed a second time.

Source bounds use the common asset clock: ordinary video/standalone audio must consume within the selected stream interval `[streamStart, streamStart + streamDuration)`, with `sourceIn >= 0`. Linked source audio uses the paired video's source interval and emits silence outside its own declared audio interval to preserve real stream offsets/shorter audio; it never requests samples beyond decoded audio bounds. This padding applies only to known stream coverage, not missing/corrupt media. Image/text durations are independent of media duration. Track IDs, clip IDs and referenced asset/stream IDs must be valid and unique. Rejected operations leave document and history unchanged.

## Commands and editing rules

- Move: preserve duration and sourceIn; translate selection by integer delta. Check destination type, locks, linked members, nonnegative starts and collisions atomically.
- Left trim by `d` frames: start becomes start+d, duration becomes duration-d, sourceIn becomes I+d*q/p*rate. Negative d extends only with available source handles and nonnegative start. No implicit slip.
- Right trim by `d` frames: duration becomes duration+d; start and sourceIn stay fixed. Enforce source bounds and adjacent clip collision.
- Split at frame P: require start < P < end. Left retains ID, right receives new ID; right sourceIn advances exactly by (P-start)*q/p*rate. Split links as one transaction with new paired groups.
- Delete: remove selected clips and linked members according to explicit link mode; leave a gap by default. Assets stay available for undo.
- Duplicate: create new IDs, preserve sources/parameters, and propose explicit placement at the selection end. Reject collisions rather than silently overwriting or shifting. Duplicate link groups receive new group IDs.
- Add/insert/drop: validate real asset metadata; choose a compatible unlocked track and actual available interval. No automatic ripple in MVP.
- Track changes: reorder changes compositing order; visibility/mute/lock are undoable document commands. Deleting a populated track requires an explicit destructive action with undo.

Drag gestures create a transient preview; commit one command on release. Escape/pointer cancellation restores the original state. Numeric and keyboard operations call the same core commands. No pixel offsets in persisted data. Initial asset placement duration rounds source availability down to whole sequence frames; reject media shorter than one usable frame rather than reading beyond its end.

## Snapping, zoom and playhead

Convert pixels to candidate frames at the UI boundary, with nearest-frame rounding. Snapping considers playhead, sequence start, and other clip boundaries, excluding moving selection. Default tolerance is 8 CSS pixels converted through zoom; configurable and temporarily disabled by modifier. Choose the nearest valid candidate, then lower frame, then stable ID for ties. Test at several zoom levels. Snapping never bypasses collision/source validation.

Zoom and scroll are transient view state; anchor zoom at the playhead or pointer. Playhead can seek gaps but clamps to sequence extent; stopping at extent shows an end state, not a repeated extra output frame. Playback position is continuous exact/boundary-converted time; the displayed edit frame is floor(t*p/q). Timeline labels use sequence frames or clearly named timecode; drop-frame timecode formatting is deferred and must not be confused with dropping video frames.

## Undo/redo and transactional history

Command execution returns new document, inverse data, and description. Use immutable structural sharing and bounded in-memory history initially; limit to 100 committed transactions with a configurable byte budget. Drag events coalesce into one transaction. New edits clear redo. Undo/redo preserves stable asset references, track order, source mapping, and link relationships. View selection/zoom is not content history. Reset history on load; autosave stores document revisions, not native resources or an unbounded command log.

## Future ripple, speed and transitions

Ripple is explicitly deferred. Future ripple delete removes an interval across a chosen sync-lock scope and shifts later material atomically; it must specify crossing clips, locked tracks and links before UI exposure. Speed changes need an explicit duration/placement policy and qualified audio resampling. Transitions require a versioned overlap/handle model; do not reinterpret MVP collisions as transitions. Keyframes use clip-local frame offsets and shared interpolation rules. See [ROADMAP](../implementation/ROADMAP.md).

## Required tests

Boundary/end-exclusive queries; split at first/last invalid boundaries; rational FPS and nonzero sourceIn; repeated splits with no drift; trim extension limits; multi-selection collision rollback; linked A/V edits; locks; duplicate IDs; deterministic snapping; undo/redo equivalence; random valid command sequences with invariant checks. Real frame identity is verified separately in M3/M4 media fixtures.

## M2 executable contract and M3 extension

`project-schema` implements canonical rational seconds and fixed rational FPS; `editor-core` implements typed commands, half-open queries, deterministic valid-candidate snapping and seeking. Commands receive IDs and informational timestamps from callers, never randomize internally. Content commands return a validated revision, description and inverse branch patch. The session freezes revisions, structurally shares unchanged objects, and stores bounded before/after patches only for changed document branches (100 transactions, 8 MiB conservative JSON estimate). This is controlled branch-snapshot history, not a per-pointer log. Undo/redo increments revision while restoring content/IDs; loading resets history. Rejected batches leave both content and history unchanged.

Linked pairs move/trim/split/duplicate/delete together. Lock checks include the partner track. Unlink rejects a standalone audio interval outside its real coverage rather than silently changing its mapping. Track removal confirms populated deletion, including linked partners, and is undoable. Asset byte deletion is not exposed. Placement rounds primary-stream availability down to full sequence frames; linked audio shares the video's interval and preserves its own coverage metadata for future evaluation.

The UI keeps gesture previews separate, validates candidate placements, commits once on release, and cancels on Escape, pointercancel, lost capture or unmount. Numeric/keyboard edits dispatch the same commands. Selection, playhead and zoom live only in transient UI state. Document FPS defaults to 30 at creation; imported 24/25/29.97/etc. sources retain their metadata without moving the sequence grid. Each clip carries validated `sourceOut = sourceIn + frameTime(durationFrames) * rate`; no rounded offset accumulation. Actual presentation-interval qualification is separate from these semantics: M3 tests CFR and VFR MP4 identity, while camera B-frame/edit-list/offset behavior remains unqualified. Performance evidence is in STATUS; UI virtualization and large-scale interaction qualification remain open.

M3 adds validated `setTransform`, `setAudio`, `sequenceSize` and audio-only `setAudioEnabled` commands. Ordinary enabled/edit operations still act on linked groups; audio-only enabling provides clip mute while preserving linked video and exact source mapping. Output shape is document history; preview size remains transient. Playback never calls a content command or increments revision. AudioContext time maps through one absolute anchor; pause retains its continuous cursor, while seek/step uses frameTime. Displayed frame floors the clock, extent is exclusive, and late preview frames are counted. Owned VFR MP4 verifies actual frame identity without source FPS guessing; B-frame/edit-list camera timing remains unqualified.
