# System architecture

Status: owner-authorized M4 integrates isolated offline video/audio export jobs; original project/schema ownership is unchanged. Image/static-text/font MVP dependencies remain unavailable. [Current evidence](../implementation/MILESTONE_4_STATUS.md).

Historical M3 status: approved design advanced through owner-authorized M3. Decoder, renderer and synchronized preview have recorded local qualification; export and full-MVP image/text remain future work. See [ADRs](../decisions/README.md) and [executed evidence](../implementation/STATUS.md).

## Structure and module responsibilities

Use a small npm-workspace monorepo with one deployable browser application. Keep domain rules independent of React and media APIs. Create the following paths only as implemented:

```text
clipcraft/
  apps/web/                     React workspace, feature UI, composition root
  packages/project-schema/      persisted contracts, validation, time utilities
  packages/editor-core/         timeline commands, queries, history
  packages/media-engine/        container/codecs, assets, storage, jobs
  packages/rendering/           visual/audio evaluation, preview/export planning
  tests/fixtures/               owned deterministic media and provenance
  tests/integration/            cross-package validation
  tests/e2e/                    user journeys
  docs/                         product, architecture, decisions, implementation
  apps/api/                     future optional Laravel deployment
  services/ai/                  future optional local inference
  infrastructure/               future hosting/CI/deployment requirements
```

Do not create separate `timeline` or `shared` packages initially. Timeline widgets belong under `apps/web/src/features/timeline`; pure timeline semantics belong in editor-core. Extract UI packages only with an independent consumer or demonstrated maintenance benefit.

- project-schema: versioned JSON types, structural/semantic validators, canonical rational arithmetic and IDs. No DOM, React, Zustand, browser I/O, or codec library.
- editor-core: transactional commands, inverses/history, interval queries, selection-independent edits and snapping candidates. Imports project-schema only.
- media-engine: AssetRepository, ProjectRepository implementations, metadata/container I/O, decode/encode adapters, capability probes, thumbnail/waveform jobs and resource disposal. Imports project-schema, not editor UI or rendering. Mediabunny remains behind this boundary.
- rendering: compile immutable project revisions into frame/audio plans; transforms, compositing, gain envelopes, clock and export orchestration. Imports schema/core query APIs; consumes media-engine interfaces without constructing global media services.
- web: wires services, worker entrypoints, Zustand slices, React features, shortcuts, capability messages, storage status, and download interactions. Project document, transient UI state, and runtime resource state remain separate.

```mermaid
flowchart TD
  UI[React workspace and Zustand adapters] --> CORE[editor-core commands and history]
  UI --> RENDER[rendering evaluator and job controllers]
  UI --> MEDIA[media-engine asset and persistence adapters]
  CORE --> SCHEMA[project-schema and exact time]
  RENDER --> CORE
  RENDER --> SCHEMA
  RENDER --> MEDIA
  MEDIA --> SCHEMA
  MEDIA --> CODECS[WebCodecs and container adapter]
  MEDIA --> STORE[IndexedDB and OPFS]
  RENDER --> CANVAS[Canvas compositor and Web Audio]
```

## Contracts and dependency control

ProjectRepository loads/saves validated revisions and reports quota/conflict failures. AssetRepository resolves stable asset IDs to byte sources and stores/relinks user-selected bytes. DecoderAdapter returns owned timestamped frames/PCM; EncoderAdapter consumes composed samples with backpressure. CapabilityService returns per-config support plus reasons. FrameEvaluator produces ordered visual instructions; AudioEvaluator produces timed source/gain plans. JobController exposes start, progress, cancellation, completion, and structured failures.

These are planned interfaces; M1 defines UI ports, M2 fixes domain contracts, and M3 qualifies media signatures. Use dependency injection at the application composition root, public package exports, and import-boundary lint checks when tooling exists. Prevent imports into another package's internals. Document ownership of transferable buffers and frames explicitly.

## Data flow

1. User selects a file; validate budgets, inspect streams, probe decoder, store bytes, and register metadata only after successful storage. Generate thumbnails/waveforms asynchronously.
2. UI dispatches a typed edit; core validates references, source ranges, locks and overlaps, then returns a new revision and undo data atomically.
3. A debounced persistence adapter commits the revision; UI reports saved only after the transaction succeeds. Runtime URLs/decoders never enter the document.
4. Preview reads the revision and playhead, evaluates clips, requests frames/PCM, composites visuals and schedules audio. Stale seek results are discarded.
5. Export freezes a revision, checks all used assets/features and output config, then evaluates the same rules at offline timestamps, encodes and muxes, finalizes, and provides a download only after success.

Edits during export affect the live project, not the job snapshot. Deletion of bytes referenced by an export or history is prohibited until those references are released.

## State and worker communication

Zustand slices contain document revision references and transient selection, panels, zoom, tool and transport state. Keep native resources in injected registries. Playhead ticks use a transport subscription/canvas update rather than re-rendering the whole React tree every frame.

Start with a media worker and an export worker rather than one worker per clip. Messages carry protocol version, request/job ID, project revision, seek generation, bounded payload, and typed result/error. Use transferables where safe; receiving owner must close transferred VideoFrames. Reject malformed messages. AbortSignal at API boundaries maps to cancel messages; stale jobs never publish newer state. Worker crashes release job registries and expose restart/retry.

## Local deployment and future services

MVP runs from a local Vite server or static HTTPS hosting, with local byte sources and no API. Secure-context APIs require HTTPS or a qualified localhost context. The core editing pipeline works without network access while the app is loaded; cold-start offline/PWA caching is a later qualified feature. Never describe a static hosted page as cold-start offline-ready before implementing asset caching.

Self-host app assets and fonts. Cross-origin isolation is not needed for the baseline; a future multithreaded Wasm adapter may require COOP/COEP and must assess embedding/asset compatibility. Add Laravel only for authenticated synchronization, durable cloud asset storage or job orchestration; queue render jobs in isolated workers, not HTTP request handlers. Local AI is independently deployable and optional. No database, Redis, container, or remote render service is initialized in M0.

## Failure boundaries

Project errors must not corrupt saved revisions; failed media imports must not leave visible fake assets; codec failures must not be presented as valid preview/export. Recover worker/context failures by restarting or falling back to the same qualified compositor. A fallback that changes content fidelity is a different unsupported capability, not a silent recovery. See [RISKS](RISKS.md) and [RENDERING](RENDERING.md).

## M1 implementation boundary

At M1, the four packages exported identity and availability contracts only. Their future responsibilities above remain unchanged. The browser app has per-feature components and a per-provider Zustand store; no serialized timeline model or native resource registry is implemented. Session name changes are honest unsaved identity updates; preview shape/scale and timeline zoom are transient geometry settings. `apps/web/qualification` is a separate page/worker build entry and is excluded from editor imports by boundary checks. [ADR 0006](../decisions/0006-foundation-scope-and-state.md).

Development and built-preview servers bind to loopback; CI checks the same scripts with pinned versions. There is no application API, sync, cold-start offline cache or runtime export service.

## M2 implementation baseline (historical)

The authoritative immutable Project lives behind EditorSession; Zustand exposes one revision reference and transient UI state. Schema/core remain browser-independent. M2 added metadata inspection/storage and app-owned import/autosave lifetimes. [ADR 0007](../decisions/0007-timeline-and-persistence.md) records that milestone's metadata-only boundary.

## M3 media and runtime ownership

media-engine now owns real stream/sample decoding, six pooled byte Inputs, a 64 MiB/12-image video bitmap LRU, fixed one-second PCM windows with pre-roll and an eight-MiB/12-window cache. The app resolves verified local bindings and owns one serial RPC worker per transport generation; request/reply carries version, ID, revision and generation. Transfers give bitmap ownership to rendering and copied PCM ownership to the receiver. Worker/native faults and 15-second deadlines release pending requests; reset terminates the worker. No codec library enters React.

rendering evaluates exact source times, ordered layers, Canvas geometry and absolute-sample audio mixing. A PlaybackController owns its offscreen composition surface, front canvas, AudioContext, bounded source nodes, rAF and generation. React presents controls/status; document-only panels ignore cursor ticks. Timeline/transport UI subscribe to transient frames, with no document revision changes. Seeks, edits, loads and missing-asset relinks invalidate generations; stale results close rather than publish. Resizing changes the preview surface, preserving sequence coordinates and the audio anchor. Missing/unsupported media, context suspension, hidden tabs and underruns are visible states. [ADR 0008](../decisions/0008-synchronized-preview.md), [media contract/evidence](../implementation/MILESTONE_3_MEDIA.md).

The controller prepares four future composed frames but presents only the master clock's current identity. Its queue holds at most five images plus one in flight; superseded/presented images close. Worker cache bytes and composition/source ownership counts are separate from native/GPU memory. [Media engine contract](MEDIA_ENGINE.md).

## M3.1 import integration

Workers now inspect/hash with bounded chunks and report actual stage/byte progress. Storage uses one-MiB OPFS writes and independent stored-byte hashes, a version-2 IndexedDB stage journal and per-import Web Locks for safe cancellation/restart recovery. Commit bindings only after length/hash verification. Native AAC/MP3 qualifies in the recorded Chrome environment; explicit video-only selection persists in existing stream descriptors. Source metadata remains native resolution while cached preview images are scaled to 960 pixels per axis. No new service or project schema is introduced. [ADR 0009](../decisions/0009-resource-aware-media-import.md), [current evidence](../implementation/MILESTONE_3_1_MEDIA.md).

## SDR validation correction

Inspection and preview share one color-profile guard in media-engine. BT.601 PAL (`bt470bg`) primaries/matrix are accepted alongside existing BT.709 and SMPTE 170M SDR metadata; an owner-provided H.264/AAC portrait MP4 had been incorrectly classified as HDR because this metadata was missing from the old allowlist. Native decoding/Canvas conversion retains the declared configuration. Unsupported profiles produce a structured video error, while HDR/wide-gamut input remains restricted. This correction changes neither project schema nor codec/storage ownership. An owned PAL-tagged regression fixture covers first/last rendering, playback and reopen.

## Forward preview decoding correction

Media-engine retains at most two native video sample iterators for forward requests, retaining the same keyframe group across transient gaps and seeking only when a nearer keyframe makes a large jump cheaper, with exact presentation-packet lookup, scaled bitmap LRU ownership and explicit iterator cancellation. Only requested source frames become preview images; a 60 FPS original on a 30 FPS sequence does not require 60 scaled images per second. Worker and composition drawing surfaces resize only when dimensions change. Preparation uses measured latency to aim ahead in monotonic source order, capped at 500 ms plus the five-image queue, rather than chasing expired frames. Only the current master-clock frame can be presented. Native queues remain subject to the pinned adapter's backpressure and are outside application cache byte counts. Audio pre-roll/refill uses bounded two-second headroom in half-second chunks, with refill below 1.5 seconds enqueued before video preparation. Exhausted buffers still pause visibly. Paused/ended diagnostics use the retained anchor without double-counting elapsed time. Worker serialization, audio master-clock presentation, rational mapping, generation invalidation and saved project contracts are unchanged. [ADR 0010](../decisions/0010-sequential-preview-decoding.md).

## M4 offline job integration

React presents export configuration/status/download; `ExportJob` owns its app worker, deadlines, Web Lock and stage lifetime. Rendering owns immutable offline traversal and shared evaluation; media-engine owns original-resolution decode, encoder/mux capabilities, OPFS target and final file inspection. Jobs carry version/UUID and validated cloned project/profile DTOs. Files/native resources remain outside saved projects. Output work never runs from the playback clock, and original bytes remain conservatively retained. [ADR 0012](../decisions/0012-offline-video-audio-export.md).

## M4.1 optional developer tooling

Docker serves the same Vite app to a host browser, with a loopback-only published port and separate dependency/download caches. It does not host media/project storage or add a backend/render service. Native development stays unchanged. Build validation and controlled Chromium/FFmpeg test stages are separate; host/GPU/physical audio qualification remains necessary. [ADR 0013](../decisions/0013-developer-containers-and-handoff.md), [setup](../development/SETUP.md).

## M5 static visuals and captions

Schema v2 discriminates timed media/image/text/caption clips and sequence caption-group styles. Strict v1 migration retains identities/time mappings and current/prior snapshots; no database upgrade or automatic migrated save. media-engine owns raster byte validation/native decoding and verified bundled font resources; rendering owns shared plain-text layout and bounded static bitmap cache. The app owns the preview static worker and existing offline export worker. Preflight, visibility, rational boundary selection and Canvas transforms are shared; React does not draw authoritative titles. Static bitmap clones transfer ownership to compositors and are closed in finally. [ADR 0014](../decisions/0014-static-visuals-and-caption-documents.md), [M5 qualification](../implementation/MILESTONE_5_STATUS.md).
