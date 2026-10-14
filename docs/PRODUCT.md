# Product specification

Current feature branch: owner-approved M6 implementation under mandatory qualification.
M5 is merged. M6 adds non-destructive clip fades, adjacent-cut transitions, brightness,
contrast, saturation, blur and four presets across video/image/title/caption layers.
Explicit approximate playback and original-grid still/export share effect evaluation;
worker/codec capability and resource limits remain visible. Audio behavior is preserved.
See [application evidence](implementation/MILESTONE_6_APPLICATION_STATUS.md) and
[editing guide](development/M6_EDITING.md). Earlier scope/milestone statements below
are historical where superseded. No universal mobile support, release, merge or M7
approval is implied.


Status: M0–M4.1 are merged; M5 image/title/manual-caption implementation is owner-approved and locally qualified on its isolated feature branch, awaiting PR/CI and owner review. [Current M5 evidence and limits](implementation/MILESTONE_5_STATUS.md). Later milestone descriptions and M3/M4 records below are historical where superseded; no M6 or automatic merge is authorized.

Historical M3 status: approved design baseline; owner-authorized M3 video/audio preview is implemented and qualified in the recorded local environment, awaiting owner review. Timeline edits/snapshots, bounded imports, Canvas composition and synchronized Web Audio playback work. Image/text import, analysis UI, effects and export remain unimplemented. The M3 task's explicit video/audio acceptance scope is narrower than the original roadmap; remaining full-MVP features still require delivery and parity before release. See implementation STATUS for exact evidence.

## Users and vision

Primary users are individual creators assembling local footage into short social videos or modest YouTube edits. Secondary users are learners and open-source contributors. Start with desktop editing by a single person; no account or network service should be needed to edit local media. Professional quality here means predictable edits and faithful output, not an early promise of broadcast workflows or unlimited media sizes.

Build an original ClipCraft workspace: top toolbar and project controls, media browser, preview and transport, contextual properties, and multi-track timeline. Accessible keyboard alternatives, visible state, actionable errors, and explicit capability limits take precedence over imitating another product's visual assets.

## Functional requirements and delivery ownership

- FR-01 Workspace (M1): responsive desktop panels, focus order, panel resizing, command interfaces, truthful empty states. Export/import/playback appear only as supported actions or explanatory disabled states.
- FR-02 Projects (M2–M3): create, rename, save, load, JSON backup, autosave recovery, immutable asset references, missing-media relink. Preserve originals.
- FR-03 Media (M3): user-selected video/audio/images, metadata, thumbnails, bounded waveform generation, selected audio/video streams, cancellation, format errors, quota-aware asset storage. No silent uploads.
- FR-04 Timeline (M2): visual and audio tracks; drag/drop and numeric placement; move, trim, split, delete, duplicate; snapping, zoom, playhead, selection, undo/redo, visibility/mute/lock. Source A/V linkage must survive edits.
- FR-05 Basic video (M3, parity M4): position, uniform/nonuniform scale, rotation, crop, opacity, fit, image/video overlays, and landscape/portrait/square output. Black/silent gaps have defined behavior.
- FR-06 Audio (M3, parity M4): multiple music/source tracks, gain, linear fades, waveforms, synchronized playback and mixing; deterministic clipping policy.
- FR-07 Basic text (M3, parity M4): static titles, font family/size/weight/color/alignment, position, and line wrapping. Font availability is validated. Animated text and subtitle authoring come later.
- FR-08 Export (M4): actual encoding and muxing, selected size/FPS, supported codec/container profiles, progress from real work, cancellation, readable errors, playable download, and fidelity to edits.
- FR-09 Advanced (M5): constant positive speed, audio speed policy, effects, transitions, filters/color adjustments, keyframes, text animation, masks; variable speed/reverse require additional qualified slices.
- FR-10 AI (M6): local optional speech recognition, editable captions and subtitle export; investigate segmentation, speech enhancement, and video analysis separately. Suggestions require user application through normal undoable commands.
- FR-11 Services (post-MVP): optional authentication, sync, remote asset management, rendering jobs, and AI orchestration. Their outage must not stop local editing.

## MVP boundaries: exit of M4

One active sequence per project with fixed rational FPS, integer-frame edits, multiple non-overlapping clips per track, and overlays via separate visual tracks. Support static text, still images, decoded video, linked source audio, separate audio, transforms/crop/opacity, gain/fades, editing operations, persistence/relink, and real export.

Target SDR sRGB/Rec.709 content, qualified legacy BT.601 PAL/NTSC metadata, and normal-rate forward playback. Reject HDR, unsupported multichannel layouts, DRM/encrypted media, and unqualified codecs with clear explanations. No nested sequences, collaborative editing, reverse playback, animated images, speed curves, transitions, GPU effects, AI, 4K guarantee, or mobile support in MVP. Preserve room in the model without showing fake controls.

Proposed qualification envelope: 60-second output, up to 1080p30, two concurrent visual media layers plus static text, four concurrent audio sources, and 500 timeline clips on an 8 GB desktop. This is a benchmark target, not a universal hard limit or a measured guarantee. M3/M4 establish actual limits. Longer YouTube projects remain a later performance target.

Export choices initially include 720p/1080p profiles at 24/25/30 FPS and qualified rational rates. MP4 H.264 + AAC is available only after an exact configuration probe and real encode succeed; offer WebM VP8/VP9 + Opus where qualified. No automatic format substitution. Export FPS conversion samples the same source mapping at output timestamps without changing the sequence's edit grid.

## Nonfunctional requirements

- NFR-01 Correctness: exact edit boundaries, deterministic commands, source preservation, no cumulative frame drift.
- NFR-02 Fidelity: shared render/audio evaluation; unsupported features block export instead of being dropped.
- NFR-03 Privacy: local media stays local by default; optional services require explicit user initiation and explain transfers.
- NFR-04 Durability: saved revisions are transactional, failed saves do not replace valid data, missing bytes are recoverable by relink, JSON backups are portable manifests rather than media backups.
- NFR-05 Performance: bounded memory, worker queues, cancellation, responsive gestures and measured preview budgets; see TESTING.
- NFR-06 Compatibility: capability-based support with recorded browser/OS/device configurations; lack of hardware acceleration must be handled, not hidden.
- NFR-07 Accessibility: labeled controls, visible focus, keyboard editing, contrast, reduced motion, and focus-safe shortcuts.
- NFR-08 Maintainability/security: module contracts, runtime input validation, license inventory, deterministic fixtures, and documented failure states.

## MVP acceptance scenario

Import two owned test videos, one image, and one audio file; create visual overlays and a static title; move, trim, split, duplicate, undo and redo; set crop/rotation/opacity and audio gain/fades. Save, reload, relink a deliberately missing file, and verify edit equivalence. Play and seek across boundaries. Export a supported profile and independently decode the result to verify dimensions, duration, frame order, composition, text, cuts, and audio timing. Cancel an export and recover without damaging the project. An unsupported codec, denied storage, invalid project, or missing asset must produce an actionable error with no false success.

MVP release requires every M4 exit criterion and this scenario to pass on the declared qualification environment. No prior milestone implies the full editor or export is ready.

## M3.1 media import update

Owner-authorized M3.1 expands video/audio importing in Linux Chrome with native AAC-LC/MP3, up to the measured 2 GiB OPFS I/O boundary, scaled 4K-pixel source preview and 601-second import/seek evidence. All byte operations are chunked; validation/progress/cancellation/quota/restart recovery are visible. Optional unsupported audio needs explicit video-only consent. Original metadata/bytes and existing timeline properties persist. The padded 2 GiB qualification is not a universal large-camera or long/4K playback guarantee. Export/images/text remain future work. [Compatibility and tested limits](implementation/MILESTONE_3_1_MEDIA.md).

## M3.1 playback correction scope

The owner-requested stutter correction retains browser-only, non-destructive video/audio preview and existing edits. Sequential decoding, requested-frame-only scaling, Canvas reuse, latency-aware preparation and bounded audio headroom improve playback without generating converted/proxy media. Per-file consent remains required before any future incompatible-file conversion. A time-based ruler, broader formats and export remain separate undelivered work; actual measured limits are in STATUS.


## M3.2 timing follow-up

The owner authorized M3.2 to stabilize strict playback timing after the merged-main production baseline failed. This focused scope preserves existing browser-only edits and audio clock behavior; it does not authorize export implementation in this branch. [M3.2 evidence](implementation/MILESTONE_3_2_STATUS.md).

## M4 video/audio foundation

Owner-authorized M4 adds the real video/audio import/edit/preview/export/download/play workflow at qualified 720p/1080p, landscape/portrait/square, 30 FPS. Existing transforms/crop/rotation/opacity/fit, trim/split/gaps/order/visibility and gain/mute/fades share evaluation with preview. VP9/Opus is the qualified audible profile here; MP4 requires every needed encoder and is currently video-only because AAC encoding is absent. VP8 is excluded after independent mixed-color failure. OPFS/Web Locks, immutable snapshots, real progress, cooperative cancellation, failure recovery, final output checks and download are implemented. Safety ceilings are ten minutes/500 clips/one-GiB output; measured scope is shorter and explicit.

This video/audio foundation does **not** satisfy the broader image/static-title/font MVP scenario above. Those earlier deferred features remain unavailable, and unsupported content blocks export. Do not describe full MVP/release readiness as complete. [M4 qualification](implementation/MILESTONE_4_STATUS.md).

## Creator-First delivery order

The owner-approved [master roadmap](roadmap/CREATOR_FIRST.md) supersedes the historical future milestone grouping: M5 text/images/manual captions, M6 transitions/filters/effects, M7 keyframes/animation, M8 advanced audio, M9 optional AI auto captions, M10 smart-edit suggestions, M13 templates/creator tools, M11 optional generation feasibility, M12 performance/scale, M14 public beta. Every slice retains non-destructive commands, local privacy, shared preview/export parity and explicit qualification. Order approval does not authorize implementation or model/service adoption.

## M5 authorized creator essentials

Feature-branch scope: bounded PNG/JPEG overlays, plain static titles with bundled licensed regular/bold fonts, manual captions and validated plain SRT/VTT import/export. All enabled content shares preview/export composition, commands/history and durable v2 manifests with validated v1 migration. Complex scripts/emoji, custom/system font fallback, animated/profile-tagged images, rich subtitle markup and ASR remain unavailable. This is an authorized implementation with [local qualification complete; PR/CI and owner review pending](implementation/MILESTONE_5_STATUS.md), not a full release or M6 approval.
