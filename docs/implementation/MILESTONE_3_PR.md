# Local PR draft — Synchronized media preview

Proposed title: **feat: add synchronized media preview and playback**

Imported clips previously had metadata and durable timeline edits but no playback. They now display actual decoded video and mixed audio from an immutable snapshot. Frame seeks/steps, play/pause/stop/end, transforms and saved output geometry share exact source mapping; Web Audio supplies the master clock. Edits, seeks and project changes cancel worker generations, stop audio and close stale images. Missing, unsupported or excessive active media produces visible recovery guidance.

Keep Mediabunny behind media-engine and composition/mixing behind rendering. Bounded source/PCM caches and composition lookahead address measured restart/composition lag and sample-loop overhead. Keep version-1 manifests and validated history commands. No new dependency, export engine or mandatory service.

## Validation

Clean install, type checking, lint/boundaries/formatting and production build pass. All 48 unit/component/integration tests, 41 development browser tests, 41 production browser tests and 14 headed preview tests pass, with zero skips/retries. [STATUS](STATUS.md) records exact gates, environment, qualification, performance and limits. [Raw qualification](MILESTONE_3_QUALIFICATION.json), [performance](MILESTONE_3_PERFORMANCE.json), [ADR 0008](../decisions/0008-synchronized-preview.md). No public PR exists.

Linux Chrome 154 qualifies VP8/H.264, Opus and signed 16-bit PCM WAV mono/stereo at 44.1/48 kHz. VFR MP4 works; ambiguous terminal WebM rejects. Three-second overlap measurements show 30 fps/zero drops/zero underruns and 6.67 ms software color-cut lag. These do not establish broad browser, long-project or physical-output guarantees.

## File inventory by responsibility

- Media: new `packages/media-engine/src/decoder.ts`, `preview-port.ts`; changed `inspect.ts`, `index.ts`. Actual video/PCM decoding, bounded caches, ownership/protocol and import qualification/budgets.
- Rendering: new `packages/rendering/src/evaluator.ts`, `playback.ts`, `evaluator.test.ts`; changed `index.ts`. Exact plans, shared Canvas geometry/PCM, master clock, transport and resource lifetimes.
- Commands: `packages/editor-core/src/timeline.ts`. Validated visual/audio properties, audio-only enable and sequence dimensions.
- Workers: new `apps/web/src/services/preview-media.ts`, `preview.worker.ts`. Local byte resolution, bounded generation RPC and real decode.
- UI: `apps/web/src/features/preview/PreviewPanel.tsx`, `properties/PropertiesPanel.tsx`, `media/MediaPanel.tsx`, `workspace/Toolbar.tsx`, `styles.css`. Functional canvas/controls/errors/diagnostics/properties, resizing and document-only subscriptions.
- State: `apps/web/src/state/workspace-store.ts`, `workspace-context.ts`, store tests and `App.test.tsx`. Transient playback, persisted shape and eventual storage-error assertions.
- Isolated qualification: new `apps/web/qualification/preview-fixtures.ts`, `preview-api.ts`; changed `main.ts`. Original generators and real PCM/allocation/cleanup oracles.
- Scripts: new `scripts/qualify-preview.mjs`, `benchmark-preview.mjs`. Reproducible media qualification and normal-UI measurement.
- Tests: new `tests/e2e/preview.spec.ts`, `tests/integration/rendering.test.ts`; changed `timeline.spec.ts`, `vitest.config.ts`. Native media acceptance and cross-package plans; bounded real-import wait replaces an assumed five-second budget, without retries/skips.
- Fixtures: six new originals `av-vp8-opus.webm`, `colors-avc.mp4`, `colors-vfr.mp4`, `colors-vfr.webm`, `mono-44100.wav`, `stereo-48000.wav` and updated `tests/fixtures/README.md`. CC0 recipe, expected identity/onset and hashes.
- Architecture: new `docs/architecture/MEDIA_ENGINE.md`, `docs/decisions/0008-synchronized-preview.md`; rendering/system/timeline/project-format/risks and ADR index updated.
- Delivery: `AGENTS.md`, `README.md`, `docs/PRODUCT.md`, roadmap/testing/status, M3 evidence/JSON/screenshots and historical `MILESTONE_2_STATUS.md`.

## Review limits and next step

Explicit M3 scope is video/audio preview. Images/text/fonts and waveform/thumbnail UI remain undelivered MVP dependencies. Two concurrent video/four audio sources and bounded imports are enabled. AAC/MP3/VP9, camera timing/HDR and other browsers need qualification. Linear resampling, long-run memory/sync and the full 1080p envelope remain limitations. M4 is neither authorized nor started. Review locally; do not push or merge automatically.
