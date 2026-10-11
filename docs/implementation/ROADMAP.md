# Dependency-aware implementation roadmap

Current: M4.1 merged at `316d3ef`; owner-approved M5 text/images/manual captions is implemented with complete native/container local qualification; PR/CI review remains the gate. See [M5 plan](MILESTONE_5_PLAN.md) and [M5 evidence](MILESTONE_5_STATUS.md). No M6 or automatic merge. [Creator-First](../roadmap/CREATOR_FIRST.md) is now authoritative for future milestones: M5 → M6 → M7 → M8 → M9 → M10 → M13 → M11 → M12 → M14. The original M5–M7 sections below are historical proposals, superseded by that order; they do not authorize implementation. [Shared handoff](AI_HANDOFF.md).

Historical pre-M4.1 gate: M3.2 is merged at e5b60ba, and the fresh M4 baseline passed before implementation. The isolated M4 video/audio export foundation passes its recorded qualification gates and awaits owner review. Full image/static-title/font MVP acceptance is not complete; no M5 work or automatic push/merge is authorized. [M4 evidence](MILESTONE_4_STATUS.md).

Historical gates: M0–M2 were approved; the owner explicitly authorized M3 media playback/preview from c0d12106592922b88f4df5b1b028aa8d7f799fec. M3's authorized video/audio scope is complete. The owner authorized the isolated M3.1 import-compatibility follow-up from its completed commit; current M3.1 evidence is in STATUS. M0–M3.1 are now merged. M4 was authorized but stopped at its mandatory failing playback baseline; M3.2 timing stabilization is the active scope. M4 implementation remains unstarted and requires M3.2 review/merge plus a clean baseline. Every later milestone requires owner approval. Completion requires recorded evidence for its authorized exit conditions. Dates and effort estimates remain unset for unqualified future capacity.

Critical path: M0 review → M1 foundation/qualification plan → M2 domain and persistence → M3 import/preview → M4 faithful export → M5 advanced parity → M6 optional inference → M7 production readiness. AI experiments may eventually be isolated, but must not delay or destabilize local editing.

## M0 — Architecture and documentation

Objective: establish durable contracts for subsequent sessions without application code.

Features/deliverables: repository inspection, public reference research, stack selection, product/MVP specification, system/timeline/rendering/project-format designs, testing strategy, risks, ADRs, engineering instructions and roadmap.

Dependencies: existing Git repository and public technical documentation.

Tasks: inspect tracked files and working state; distinguish actual versus planned behavior; resolve domain semantics and module ownership; document capability risks and service boundaries; validate links/whitespace/scope; commit docs on a feature branch.

Tests: documentation existence, relative-link resolution, Git whitespace checks and cross-document review. Runtime tests are not applicable.

Acceptance: required documents complete, decisions explain alternatives, no framework/dependency/app files introduced, future tasks have testable gates and the repo is reviewable.

Exit: documentation validation and dedicated branch commit recorded in STATUS; stop for owner review. Documentation delivery does not authorize M1.

## M1 — Frontend foundation and early media qualification

Objective: create maintainable tooling and an honest empty workspace, while resolving critical media assumptions early.

Features: React/TS/Vite app, Tailwind styling, Zustand adapters, responsive desktop panels, focus/shortcuts infrastructure and capability-report design. No pretend preview, timeline clips or export.

Dependencies: owner-approved M0, selected Node/npm versions, design tokens and module boundaries. The owner explicitly included bounded media qualification in M1; it is not an implementation of M3/M4.

Tasks:

1. Pin supported tool versions and direct/transitive license inventory; set npm workspaces, strict TypeScript, lint/format checks and root scripts.
2. Add only `apps/web` and actual contracts/package roots needed by the foundation. Establish public imports and UI/domain/runtime state boundaries.
3. Build top bar, empty media/timeline panels, preview empty state and properties context; panel resize/focus behavior must work. Show unsupported controls only with explanations.
4. Define command, transport, asset and job ports; in tests use explicit test doubles, never display synthetic projects as real editing.
5. Prepare a tiny reproducible WebCodecs/Mediabunny qualification harness after approval: actual import/decode, encode/mux and independently play a tiny owned file at one chosen profile. Record browser/OS, codec configs, license/version and unsupported results. Isolate or remove harness from production UI.
6. Configure Vitest/RTL/Playwright and CI for clean install, typecheck/lint/tests/build. Document verified setup commands.

Tests: workspace smoke, focus/keyboard, resizing, empty/disabled states, import-boundary checks and actual codec smoke for the chosen qualification configuration. Qualifying a profile is distinct from implementing an editor/export engine.

Acceptance: app starts locally, panel interactions work, clean tooling checks pass, no paid/server prerequisite, dependencies pinned, media feasibility has actual evidence or a reviewed alternative path.

Exit: tooling and workspace checks pass, first media path is identified, README has accurate commands, owner reviews M1 before M2.

## M2 — Project model, timeline engine and persistence

Objective: make edits correct, non-destructive and durable before connecting complex media.

Features: executable version-1 schema, project/track/clip model, commands and undo/redo, timeline widgets, numeric/keyboard and drag edits, snapping/zoom/playhead, track flags, linked A/V rules, JSON manifest backup and snapshot recovery.

Dependencies: M1 ports/tooling; TIMELINE and PROJECT_FORMAT contracts. The owner’s M2 definition of done requires real clip placement: bounded video/audio metadata/storage import is brought forward from M3 by ADR 0007. Default projects remain genuinely empty; synthetic fixtures stay in tests.

Tasks: implement canonical rational helpers/validation; project creation; pure interval queries/commands with atomic inverses; immutable history; track UI/gestures; IndexedDB ProjectRepository and asset-binding interfaces; autosave/revision conflict/recovery; manifest import/export and version policy. Add boundary tests before connecting pointer operations.

Tests: unit/property cases for source mapping, splits/trims/collisions/links/locks and command inverses; persistence roundtrip and failure injection; UI keyboard/drag cancellation/snapping; malformed manifests and newer versions.

Acceptance: approved semantics hold at integer/rational boundaries, invalid edits roll back, drag coalesces, undo/redo is equivalent, save/load/recovery preserves data and storage conflicts/errors are visible.

Exit: core/schema/persistence suites pass, no domain dependency on React/browser codecs, no fake imported media, owner reviews M2. See STATUS for delivered evidence and remaining M3 media/performance gates.

## M3 — Real media import and synchronized preview

Objective: edit user-selected bytes and show their actual composed content with truthful capability limits.

Owner's M3 request narrows the original feature list below to real video/audio playback, exact seeks/steps, basic transforms, volume/mute, synchronization, cleanup and measurement. The implementation also evaluates the existing crop/rotation/fades. Images/static text/fonts, thumbnails/waveforms and larger streaming import remain undelivered full-MVP dependencies; this milestone's video/audio acceptance does not imply they work. [ADR 0008](../decisions/0008-synchronized-preview.md).

Features: import video/audio/images, metadata, thumbnails/waveforms, byte storage/relink, decoded frame seek/playback, master audio clock, multi-track preview, basic transforms/crop/opacity, static text, gain/fades and aspect ratios.

Dependencies: M2 domain/storage, M1 qualified media path and pinned adapter, deterministic fixtures. Export remains unavailable until M4.

Tasks: add media-engine and rendering implementations; normalize stream PTS/orientation/color policies; capability-specific import errors; staged OPFS/Blob writes and incremental hashing; worker queues/cancellation; shared frame/audio evaluator; audio scheduling and rebuffer behavior; text/font layout; live properties through commands; benchmark targets and cleanup instrumentation.

Tests: real fixture import/decode, VFR/keyframe/offset seek identity, waveform sample bounds, latest-seek-wins, linked A/V playback, transforms/text/layer visibility/audio fades, missing bytes/relink, denied/quota storage, corrupt media, context suspension and repeated disposal.

Acceptance: actual user files can be edited, preview obeys timeline and clocks, unsupported codecs/colors/layouts are explicit, all new properties undo/save/reload, no required network/backend, memory is bounded and benchmark results are recorded.

Exit: preview fixture fidelity/sync and persistence integration pass on declared browsers; performance limits documented, every exposed edit has a tested evaluation contract for M4; owner reviews M3.

## M4 — Export engine and MVP completion

Objective: create playable downloaded video/audio faithful to every MVP edit.

Features: immutable render jobs, output profiles/resolution/FPS, offline frame/audio evaluation, encode/mux, real progress, cancellation, error recovery and download.

Dependencies: M3 evaluator/resources/fonts, encoder profile evidence, streaming destination strategy and independent FFmpeg validation tooling. Missing feature parity blocks MVP.

Tasks: implement preflight and snapshot freezing; deterministic output timestamps/sample counts; chunked mix/resample with continuity; encoder queue/backpressure; streaming mux finalization; partial output cleanup; progress from completed work; output-size budgets; UI settings and playback/download verification.

Tests: PRODUCT end-to-end scenario; first/cut/last frame identities, transforms/text/gaps/hidden tracks, gain/fades/link offsets; duration/FPS conversion/padding; codec/container profile; unsupported configs and failed writer/encoder; cancellation/worker crash; real downloaded outputs decoded independently.

Acceptance: actual outputs are playable, every supported edit is reflected, audio sync stays within a frame without growing drift, real progress/error/cancel behavior is verified, no fake success/format substitution, memory targets and limits are reported.

Exit: all MVP acceptance and output-validation suites pass in the declared qualification environment; unsupported configurations are documented, owner reviews release readiness. Broader compatibility is not implied.

## M5 — Advanced editing through parity-tested slices

Objective: add expressive features while preserving timeline and output fidelity.

Features: constant speed with defined pitch policy, keyframes, transitions, effects/filters/color correction, text animations, masks. Variable speed/reverse is a later sub-scope needing its own design and tests.

Dependencies: M4 export, versioned effect schemas, transition handles/overlap design, GPU/CPU fidelity policy and migration fixtures.

Tasks: choose one feature slice at a time; specify time/source behavior and versioned serialized parameters; implement evaluator and property controls; add WebGL2 only for measured needs; maintain fallback/capability contract; implement keyframe interpolation and transition constraints; update project migrations.

Tests: boundary/keyframe interpolation, speed/audio resampling, transition source handles, shader/compositor reference frames, preview/export parity, context loss/cancellation, schema migration and unsupported effect recovery.

Acceptance: each enabled effect is undoable/persisted and rendered in both paths; unknown/unavailable features are preserved or blocked explicitly. No universal GPU guarantee.

Exit: approved slices pass parity/migration/performance gates; remaining advanced capabilities stay listed as unimplemented; owner review before M6.

## M6 — Optional local AI editing

Objective: provide independently deployable assistance without mandatory paid services or loss of local control.

Features: speech recognition and editable captions first; optional subtitle import/export and caption burn-in; separately scoped background removal, enhancement and analysis experiments.

Dependencies: stable M4/M5 contracts, licensed model/code inventory, explicit local service protocol, fixture rights, CPU/RAM budget and consent/download UX.

Tasks: benchmark whisper.cpp CPU-first; define timestamped transcript/caption schema and caption layout; apply suggestions as normal undoable commands; isolate inference runtime; bounded jobs/progress/cancel; identify network/model downloads; investigate segmentation/enhancement only after individual plans. Captions need preview/export parity before being enabled.

Tests: known transcript/timing fixtures across chosen languages, quality/error bounds, source offset conversion, editable subtitle roundtrip/rendering, offline inference after model download, unavailable service/model and cancellation. No accuracy guarantees based only on demos.

Acceptance: basic editor works without inference, no automatic uploads, model terms checked, actual results/progress shown, user reviews edits, CPU execution and resource limits documented.

Exit: approved AI slices pass accuracy/timing/parity/privacy/resource criteria with measured evidence; optional experiments remain explicitly unqualified; owner reviews M6.

## M7 — Production readiness and declared compatibility

Objective: harden a proven editor for a clearly stated supported environment.

Features: measured performance, expanded browser matrix, accessible workflows, error reporting without content leakage, static deployment, upgrade/recovery, license notices and optional offline cold-start support.

Dependencies: completed core MVP and approved later slices; actual benchmark/fixture evidence; owner project-license decision. Cloud sync/Laravel is a separate product decision, not a prerequisite.

Tasks: profile long projects and virtualization; qualify more codecs/platforms; audit parser budgets/privacy/dependencies; exercise recovery across releases; test keyboard/contrast/reduced motion; document safe local/static hosting headers; add offline caching only with update/storage tests; prepare release notes and support matrix.

Tests: full unit/integration/E2E/media suites, regression exports, headed multi-browser qualifications, corruption/quota/upgrade recovery, memory/performance soak, accessibility checks, offline/network failure and deployment smoke.

Acceptance: published scope matches working features; supported environments and limits have evidence; no unresolved blocking correctness/data-loss/security defects; distribution notices and owner approval are present.

Exit: owner accepts release checklist and deployment plan. Publishing and optional backend/service rollout require explicit authorization; do not infer permission to deploy or merge.

## Current implementation status and next gate

M0 architecture was committed at 4bfc48e and approved by the owner. M1 foundation is delivered on `feature/milestone-1-foundation`: pinned workspace/tooling, genuine empty editor UI, working transient controls, contract boundaries, isolated media exercise, tests and CI. Exact evidence and limitations are in [STATUS](STATUS.md) and [MEDIA_QUALIFICATION](MEDIA_QUALIFICATION.md).

M2's domain/persistence is delivered at c0d12106592922b88f4df5b1b028aa8d7f799fec; [historical M2 report](MILESTONE_2_STATUS.md). M3 qualifies and implements shared video/audio preview; [historical evidence](MILESTONE_3_MEDIA.md). M3.1 adds qualified native AAC/MP3 and resource-aware import; [current evidence](MILESTONE_3_1_MEDIA.md). Next gate is owner review of M3.1 and the Git integration plan. Do not start M4 until explicitly approved. Export depends on shared evaluator reuse, independent codec/mux/destination validation, complete supported-feature parity and the remaining image/text/font work for full MVP acceptance.

## M3.1 — Owner-authorized import compatibility fixes

Authorized from completed M3 commit b09e1fb0fffe8220033b30ecff27b4b0fe43161f on `feature/milestone-3.1-media-import-fixes`. Scope: reproduce actual AAC/MP3 and byte/duration/resolution restrictions; qualify native decoding, explicit video-only choice, chunked identity/OPFS persistence, quota/progress/cancel/restart recovery, scaled higher-resolution preview and M2/M3 regressions. No export or M4 work. [ADR 0009](../decisions/0009-resource-aware-media-import.md), [status](STATUS.md), [media limits](MILESTONE_3_1_MEDIA.md).

The next gate is owner review of M3.1 and the separately prepared Git integration plan. Do not push/merge without approval. M4 still requires explicit approval plus full-resolution evaluator/output parity and independent codec/mux qualification.

The owner subsequently requested playback-stutter correction and, after verification, publication of the complete stacked feature PRs. M3.1 now also qualifies bounded forward native iterator reuse, requested-frame scaling, Canvas reuse, latency-aware composition preparation, audio headroom and buffered-start resize safety. The protected M3 branch remains intact; no export/M4 scope or merge approval is implied.


## M3.2 timing follow-up

M0–M3.1 are merged at ae932b9. M4 was authorized but stopped at its required failing production baseline (41.33 ms against <40 ms). Owner-authorized M3.2 addresses that playback timing race only. Next gate: M3.2 qualification, owner review/merge, then a complete M4 baseline rerun before codec qualification or export implementation. [M3.2 evidence](MILESTONE_3_2_STATUS.md).

## Current M4 continuation

M3.2 merged at e5b60ba; the renewed owner-authorized M4 baseline passes all static/unit/dev/production checks before implementation. The video/audio export foundation now implements immutable offline jobs, original-resolution shared composition/mixing, qualified VP9/Opus, runtime-gated video-only MP4, streaming OPFS, real progress, cooperative cancellation/recovery and independent output validation. All recorded video/audio regression gates pass; owner review is the current gate. Image/static-text/font MVP dependencies remain unavailable; their broader release scenario is not marked complete. No M5 work or automatic publication/merge. [M4 evidence](MILESTONE_4_STATUS.md).
