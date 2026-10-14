# M6 change inventory

Review inventory relative to published qualification commit `578ee5c`. Existing Makefile,
Dockerfile, Compose, CI, dependency declarations and lockfile are unchanged. Raw
qualification/provenance/failure reports are intentional documentation; generated media,
build/log/heap-snapshot outputs, local setup helpers and credentials are excluded.

## Modified files

| File | Purpose |
| --- | --- |
| `AGENTS.md` | Current approved M6 scope/qualification/commit gates; preserve historical instructions and failure evidence. |
| `README.md` | Current implemented feature-branch behavior and explicit release/device/performance limitations. |
| `apps/web/qualification/main.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/src/features/media/MediaPanel.tsx` | Current discriminated clip selection for existing media placement controls. |
| `apps/web/src/features/preview/PreviewPanel.tsx` | Explicit adaptive quality/full still controls, actual intent preview and visible capability/detail feedback. |
| `apps/web/src/features/properties/PropertiesPanel.tsx` | Accessible real effect/preset/fade/transition inspector/library controls and reset/toggle/history interactions. |
| `apps/web/src/features/timeline/TimelinePanel.tsx` | Transition windows/cut markers, FX badges, selection and clock-only children; no implicit timeline shifts. |
| `apps/web/src/services/export-job.ts` | Integrate effect composition/export/control messages with existing media, audio, cancellation and watchdog behavior. |
| `apps/web/src/services/export.worker.ts` | Integrate effect composition/export/control messages with existing media, audio, cancellation and watchdog behavior. |
| `apps/web/src/services/preview-media.ts` | Integrate effect composition/export/control messages with existing media, audio, cancellation and watchdog behavior. |
| `apps/web/src/state/workspace-context.ts` | Typed clip/transition selection, ordinary undoable commands, non-durable live effect intent and document-only subscriptions; existing persistence retained. |
| `apps/web/src/state/workspace-store.test.ts` | Typed clip/transition selection, ordinary undoable commands, non-durable live effect intent and document-only subscriptions; existing persistence retained. |
| `apps/web/src/state/workspace-store.ts` | Typed clip/transition selection, ordinary undoable commands, non-durable live effect intent and document-only subscriptions; existing persistence retained. |
| `apps/web/src/styles.css` | Responsive inspector/effect/timeline visual feedback and accessible control layouts. |
| `docs/PRODUCT.md` | Current implemented feature-branch behavior and explicit release/device/performance limitations. |
| `docs/architecture/PROJECT_FORMAT.md` | Current versioned persistence/rendering contracts, backward compatibility and shared preview/export behavior. |
| `docs/architecture/RENDERING.md` | Current versioned persistence/rendering contracts, backward compatibility and shared preview/export behavior. |
| `docs/decisions/README.md` | Document/index the approved shared adaptive rendering/schema/resource decision and alternatives. |
| `docs/implementation/AI_HANDOFF.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_PLAN.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_PR.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_REVISED_ARCHITECTURE.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_WEBGL_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/ROADMAP.md` | Current M6 gate versus historical milestone descriptions; preserve owner approval boundaries and future order. |
| `docs/implementation/TESTING.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/roadmap/CREATOR_FIRST.md` | Current M6 gate versus historical milestone descriptions; preserve owner approval boundaries and future order. |
| `packages/editor-core/src/timeline.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/editor-core/src/timeline.ts` | Pure immutable effect/transition commands, phase-preserving edits, atomic validation and existing inverse/history integration. |
| `packages/media-engine/src/decoder.ts` | Optional immutable preview raster/cache budgets; existing 960/default and original pixels preserved. |
| `packages/media-engine/src/index.ts` | Public media-engine exports for bounded source delivery/decoder contracts. |
| `packages/media-engine/src/preview-port.ts` | Typed optional complete-composition/quality/preparation interfaces without native data in documents. |
| `packages/media-engine/src/repository.ts` | Current/prior/backup/restore migration reporting without writing old projects on open. |
| `packages/project-schema/src/index.ts` | Public schema exports including current versioned effects/time contracts. |
| `packages/project-schema/src/m5.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/project-schema/src/model.ts` | Version-3 clip/sequence defaults and effect/transition fields. |
| `packages/project-schema/src/validation.ts` | Strict version-3 validation and lossless in-memory validated v1/v2 migration. |
| `packages/rendering/src/evaluator.ts` | Shared fades and complete-composition presentation with existing no-effect geometry/audio. |
| `packages/rendering/src/export.ts` | Immutable offline traversal through the same full sequence-grid renderer and original audio evaluator. |
| `packages/rendering/src/index.ts` | Public rendering exports for canonical effects, visual planning and source raster bounds. |
| `packages/rendering/src/playback.ts` | Prepare effects capability/capacity before existing audio anchoring; master-clock/freshness retained. |
| `tests/e2e/static-content.spec.ts` | Retain existing static-visual assertions with current clip selection/schema expectations. |

## New files

| File | Purpose |
| --- | --- |
| `apps/web/qualification/m6-adaptive-renderer.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-adaptive.test.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-adaptive.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-adaptive.worker.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-cooperative-tent.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-decode-profile.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-export-reference.ts` | Original-grid production-renderer witness and PCM/resource transport for real preview/export parity tests (shared, not independent algorithm oracle). |
| `apps/web/qualification/m6-export-reference.worker.ts` | Original-grid production-renderer witness and PCM/resource transport for real preview/export parity tests (shared, not independent algorithm oracle). |
| `apps/web/qualification/m6-frame-lane.test.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-frame-lane.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-overlap-lifecycle.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-overlap.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-overlap.worker.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-raster-lifecycle.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-raster-reference.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-raster-reference.worker.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-raster.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-raster.worker.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-source-port.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-source-raster.test.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-source-raster.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/qualification/m6-source.worker.ts` | Isolated approved feasibility/correctness/performance/resource study; kept separate from production editor imports and historical measurements. |
| `apps/web/src/features/properties/EffectsLibrary.tsx` | Accessible real effect/preset/fade/transition inspector/library controls and reset/toggle/history interactions. |
| `apps/web/src/features/properties/TransitionProperties.tsx` | Accessible real effect/preset/fade/transition inspector/library controls and reset/toggle/history interactions. |
| `apps/web/src/features/properties/VisualEffectsProperties.tsx` | Accessible real effect/preset/fade/transition inspector/library controls and reset/toggle/history interactions. |
| `apps/web/src/services/effect-media.ts` | Production app-owned canonical preview/source transport with immutable contexts, bounded RPC/leases/generations and cooperative cleanup. |
| `apps/web/src/services/effect-preview.ts` | Production app-owned canonical preview/source transport with immutable contexts, bounded RPC/leases/generations and cooperative cleanup. |
| `apps/web/src/services/effect-preview.worker.ts` | Production app-owned canonical preview/source transport with immutable contexts, bounded RPC/leases/generations and cooperative cleanup. |
| `apps/web/src/services/effect-source-port.ts` | Production app-owned canonical preview/source transport with immutable contexts, bounded RPC/leases/generations and cooperative cleanup. |
| `apps/web/src/services/effect-source.worker.ts` | Production app-owned canonical preview/source transport with immutable contexts, bounded RPC/leases/generations and cooperative cleanup. |
| `docs/decisions/0015-adaptive-visual-effects.md` | Document/index the approved shared adaptive rendering/schema/resource decision and alternatives. |
| `docs/development/M6_EDITING.md` | User-facing effect/transition/fade controls, preview approximation, migration, errors and limitations. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_ARCHITECTURE.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_DOCKER.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_NATIVE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_ORIGINAL_INPUTS.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_PROVENANCE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_SCALED_INPUTS_DOCKER.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_SCALED_INPUTS_NATIVE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_STAGE_PROFILE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_ADAPTIVE_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_FINAL_LIFECYCLE.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_FINAL_RESOURCE_AUDIT.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_FULL.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_HD_INITIAL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_PREFETCH.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_RESOURCE_AUDIT.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_1080x1920.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_1280x720.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_1920x1080.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_720x1280.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_INITIAL.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_UI.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_WARM_LIFECYCLE.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_DOCKER_WARM_RESOURCE_AUDIT.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_FINAL_PROVENANCE.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_LONG_PROVENANCE.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_ALPHA_INITIAL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_FULL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_FULL_TIMEOUT.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_INITIAL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_RESOURCE_AUDIT.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_REUSE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_TIMEOUT.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_TRANSITIONS_1080x1920.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_TRANSITIONS_1280x720.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_TRANSITIONS_1920x1080.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_TRANSITIONS_720x1280.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_WARM_LIFECYCLE.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_NATIVE_WARM_RESOURCE_AUDIT.json` | Raw application performance/resource/failure/provenance evidence; retain the measured source/environment/scope and unchanged thresholds. |
| `docs/implementation/MILESTONE_6_APPLICATION_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_FILES.md` | Review inventory of modified/new files and their purposes. |
| `docs/implementation/MILESTONE_6_LOCAL_GPU_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_OVERLAP_DOCKER_1.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_OVERLAP_DOCKER_2.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_OVERLAP_NATIVE_1.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_OVERLAP_NATIVE_2.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_OVERLAP_PROVENANCE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_OVERLAP_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_RASTER_DOCKER_1.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_DOCKER_2.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_MIXED_DOCKER.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_MIXED_NATIVE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_NATIVE_1.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_NATIVE_2.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_PROVENANCE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_RGB_REFERENCE_INITIAL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_SOURCE_REFERENCE_NATIVE.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `docs/implementation/MILESTONE_6_RASTER_STATUS.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_SOURCE_RASTER_PROPOSAL.md` | Milestone architecture/status/handoff/test/PR documentation with measured evidence, historical failures and remaining gates. |
| `docs/implementation/MILESTONE_6_WEBGL_UBUNTU_INTEL.json` | Raw qualification/failure/reference/resource/provenance evidence; retain measured source/environment/scope and original thresholds. |
| `packages/editor-core/src/m6.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/media-engine/src/frame-lane.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/media-engine/src/frame-lane.ts` | Bounded one-ready/one-flight/one-consumer leases, byte reservations and stale-generation close. |
| `packages/media-engine/src/video-raster.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/project-schema/src/effects.ts` | Versioned effect/preset/fade/transition descriptors, exact weights/handles and strict validation. |
| `packages/project-schema/src/m6.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/project-schema/src/v2-model.ts` | Preserved version-2 types for validated backward compatibility. |
| `packages/project-schema/src/v2-validation.ts` | Preserved strict version-2/version-1 validation before neutral migration. |
| `packages/rendering/src/effects/color.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/rendering/src/effects/color.ts` | Versioned preset/manual SDR color and premultiplied pair rules with explicit quantization. |
| `packages/rendering/src/effects/cpu.ts` | Canonical shared pixel composition, bounded cache/scratch/readback and equivalent alpha-support work. |
| `packages/rendering/src/effects/renderer.ts` | Shared ordered original/adaptive effect rasterization and tracked source ownership/input reservation. |
| `packages/rendering/src/effects/resources.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/rendering/src/effects/tent.test.ts` | Executable domain, migration, exact-frame, independent pixel, resource or decoder-contract coverage; existing assertions remain enforced. |
| `packages/rendering/src/effects/tent.ts` | Exact cooperative complementary-box tent blur, transparent-zero extension and equivalent support bounds. |
| `packages/rendering/src/source-raster.ts` | Geometry-aware explicitly approximate source-detail bound within existing 960 limit. |
| `packages/rendering/src/visual-plan.ts` | Exact ordered single/pair instructions, virtual source handles, boundaries and no-effect path selection. |
| `scripts/qualify-m6-adaptive.mjs` | Reproducible real native/Docker benchmark, independent FFmpeg checks, preserved raw measurements and explicit scope labels. |
| `scripts/qualify-m6-application.mjs` | Reproducible real native/Docker benchmark, independent FFmpeg checks, preserved raw measurements and explicit scope labels. |
| `scripts/qualify-m6-overlap.mjs` | Reproducible real native/Docker benchmark, independent FFmpeg checks, preserved raw measurements and explicit scope labels. |
| `scripts/qualify-m6-raster.mjs` | Reproducible real native/Docker benchmark, independent FFmpeg checks, preserved raw measurements and explicit scope labels. |
| `scripts/verify-m6-application-report.mjs` | Audit completed application outputs/lifecycles and strict native/worker/cache/port/byte ownership proof; reject partial studies. |
| `tests/e2e/effects-export.spec.ts` | Four actual portrait/landscape 720p/1080p effect exports, exact preview hashes, FFmpeg pixels/PCM, metadata and audio preservation. |
| `tests/e2e/effects.spec.ts` | Real editor effects/transitions/history/persistence/migration/intent/cancellation/capability/resource workflows. |
