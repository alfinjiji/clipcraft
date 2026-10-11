# PR draft: Implement deterministic timeline editing and local project persistence

## Resulting behavior

ClipCraft previously exposed a foundation workspace only. This change lets users import a bounded real video/audio file, place genuine clips, edit exact frame boundaries, undo/redo, save locally and reopen the same valid document. Playback and video export stay unavailable. Project creation is empty; fixtures never populate ordinary projects automatically.

## Architecture and implementation

- project-schema adds bounded version-1 types, graph/timeline/source validation, safe JSON parse/serialize and BigInt rational arithmetic. sourceOut is validated against sourceIn, duration and normal rate. Mixed source/sequence FPS maps through exact seconds, never source-frame rounding.
- editor-core adds typed pure commands, atomic linked edits, queries/snapping, inverse branch patches and a frozen structurally shared session with 100-transaction/8 MiB history. Rejection rolls back batches/history; view state is not undo history.
- media-engine adds primary-stream inspection, project/asset repositories, transactional current/prior snapshots, revision CAS/optional Web Locks and debounced serialized autosave. The app owns bounded metadata/hash workers and cancellation; OPFS or bounded IDB Blob bytes are verified before registration. Stable asset identity, missing bindings and hash/metadata relink remain separate from manifests.
- Timeline widgets render actual tracks/clip blocks, pointer previews/trim/drop, numeric/keyboard edits, track flags/removal/order, seek/zoom and snap indicators. Toolbar/media/properties expose real capabilities, project storage/recovery and manifest backup/restore. Confirmed discard/reopen resolves stale-tab conflicts without silently overwriting newer storage.
- ADR 0007 documents bringing only bounded metadata/storage import forward from M3, as required by the owner's M2 definition of done. No preview/rendering/audio/export engine or new dependency version is introduced. M1 documentation/evidence is retained historically.

## Validation and performance

Clean install, strict typecheck, ESLint/boundaries/formatting, 40 unit/component tests, production build and 27 development + 27 production browser tests pass. Tests cover 960 seeded commands, repeated rational splits, linked transactions/locks/collisions, inverses/history budgets, schema/JSON safety, autosave ordering/errors, real VP8 and PCM WAV import/byte durability, editing/gesture cancellation, backup/restore, prior recovery, missing bindings/relink, quota injection, fallback Blobs and real tab conflicts. M1 media-lab checks remain enabled; remote CI execution is not claimed.

The 500-clip core diagnostic observed roughly 29–88 ms for a validated edit and 9–31 ms for 1,000 queries under concurrent local tests on an i5-9300H/8 GiB Linux system. No large-project UI, playback or export budget is qualified. Screenshots in STATUS show actual edits on the owned test fixture.

## Risks and deferred work

Metadata import is bounded to 10 MiB, 1080p, ten minutes, mono/stereo; it recognizes containers without claiming broad codec/color/PTS decode fidelity. Only normal-rate video/audio editing is enabled; image/text import, processing, thumbnail/waveform, player/rendering/export, safe orphan cleanup and large-file streamed hashing remain future work. Browser storage is evictable; manifests omit original bytes. Unknown schemas/features fail safely. Application license and full redistribution notices remain release gates. No push, merge or public PR; M3 is not started.

## Changed files

The inventory below includes all implementation, test and documentation files in this milestone.

- `AGENTS.md`
- `README.md`
- `apps/web/src/App.test.tsx`
- `apps/web/src/App.tsx`
- `apps/web/src/features/media/MediaPanel.tsx`
- `apps/web/src/features/preview/PreviewPanel.tsx`
- `apps/web/src/features/properties/PropertiesPanel.tsx`
- `apps/web/src/features/timeline/TimelinePanel.tsx`
- `apps/web/src/features/workspace/Toolbar.tsx`
- `apps/web/src/services/import-media.ts`
- `apps/web/src/services/media.worker.ts`
- `apps/web/src/state/WorkspaceProvider.tsx`
- `apps/web/src/state/workspace-store.test.ts`
- `apps/web/src/state/workspace-store.ts`
- `apps/web/src/styles.css`
- `docs/PRODUCT.md`
- `docs/architecture/PROJECT_FORMAT.md`
- `docs/architecture/RENDERING.md`
- `docs/architecture/RISKS.md`
- `docs/architecture/SYSTEM.md`
- `docs/architecture/TIMELINE.md`
- `docs/decisions/0006-foundation-scope-and-state.md`
- `docs/decisions/0007-timeline-and-persistence.md`
- `docs/decisions/README.md`
- `docs/implementation/DEPENDENCIES.md`
- `docs/implementation/DEPENDENCY_LICENSES.json`
- `docs/implementation/MILESTONE_1_STATUS.md`
- `docs/implementation/MILESTONE_2_PR.md`
- `docs/implementation/ROADMAP.md`
- `docs/implementation/STATUS.md`
- `docs/implementation/TESTING.md`
- `docs/implementation/screenshots/m2-workspace-desktop.png`
- `docs/implementation/screenshots/m2-workspace-narrow.png`
- `package-lock.json`
- `packages/editor-core/src/history.ts`
- `packages/editor-core/src/index.ts`
- `packages/editor-core/src/timeline.test.ts`
- `packages/editor-core/src/timeline.ts`
- `packages/media-engine/package.json`
- `packages/media-engine/src/asset-identity.test.ts`
- `packages/media-engine/src/asset-identity.ts`
- `packages/media-engine/src/autosave.test.ts`
- `packages/media-engine/src/index.ts`
- `packages/media-engine/src/inspect.ts`
- `packages/media-engine/src/repository.ts`
- `packages/project-schema/src/index.ts`
- `packages/project-schema/src/model.ts`
- `packages/project-schema/src/time.ts`
- `packages/project-schema/src/validation.test.ts`
- `packages/project-schema/src/validation.ts`
- `packages/rendering/src/index.ts`
- `scripts/check-boundaries.mjs`
- `tests/e2e/timeline.spec.ts`
- `tests/e2e/workspace.spec.ts`
