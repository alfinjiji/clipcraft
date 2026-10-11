# PR draft — Fix media import compatibility and sustained preview playback

Base: completed M3 `b09e1fb0fffe8220033b30ecff27b4b0fe43161f`. Head: `feature/milestone-3.1-media-import-fixes`. The owner authorized branch pushes and a stacked PR after verification. This PR is based on M3, following M0 → M1 → M2 → M3 toward main; merging requires separate approval.

## Summary

H.264/AAC MP4 and MP3 were rejected even when Chrome decoded them. Import now probes actual native samples, preserves AAC's exact common clock, and offers a deliberate video-only choice for unsupported optional audio. Files above ten MiB use bounded reads/incremental SHA-256 and journaled OPFS persistence, with actual progress, cancellation, quota/failure cleanup and safe recovery across tabs/restarts. Native sources through a 4K pixel budget use scaled preview bitmaps; arbitrary ten-minute rejection is replaced with the schema ceiling.

The follow-up also corrects false HDR classification of BT.601 PAL SDR metadata in both inspection and preview, with an owned rendered-frame regression fixture and anonymized owner-media checks. README explains isolated worktree URLs and the empty frame ruler. The playback follow-up replaces repeated keyframe-prefix decode with at most two forward native iterators, converts only requested source frames, reuses Canvas surfaces, prepares ahead using measured latency and refills bounded audio headroom before video. Resize during pre-roll preserves Play; paused/ended diagnostic time no longer double-counts elapsed audio time.

## Architecture impact

Mediabunny remains behind media-engine; the sole new runtime dependency is pinned MIT-licensed @noble/hashes 2.4.0. Workers inspect/hash and verify stored bytes without repeated decode. IndexedDB upgrades additively to v2 for a staging journal, while project manifests remain v1. Binding insertion and journal removal are atomic. A per-job Web Lock prevents recovery from deleting live imports. Byte/native resources remain outside React's document and serialized project data. Pure timeline/schema/evaluator semantics remain unchanged; bounded transport preparation/audio headroom change while presentation retains the master clock; the inspector and decoder perform rational common-origin cancellation before native numeric timestamps.

## Validation and evidence

Current final gates: type checking, lint/public-package/qualification boundaries/Prettier, 56 unit/component/integration tests across 11 files, and production build pass. Full Chrome development/production suites each pass 60 tests (4.7/2.3 minutes), two workers, zero skips/retries. The six-second transient-stall test retains its presentation-count assertion and verifies post-stall refill, exact end/last-frame pixels and cleanup. Earlier failed qualification attempts are retained and described in STATUS.

[STATUS](STATUS.md) records final quality-gate results. [Compatibility/root causes/performance](MILESTONE_3_1_MEDIA.md), [production large-file evidence](MILESTONE_3_1_LARGE_IMPORT_PRODUCTION.json), [current full-duration playback](MILESTONE_3_1_PLAYBACK_PERFORMANCE.json), [current AAC/MP3 overlap](MILESTONE_3_1_PLAYBACK_OVERLAP.json), [historical benchmark](MILESTONE_3_1_PERFORMANCE.json), [owned fixtures](../../tests/fixtures/README.md). Existing M2/M3 checks remain enabled. New coverage crosses real workers, native decoders, OPFS, database migration, hash mismatch, interrupted/cancelled writes, quota rollback, concurrent live tabs, relinking and exact AAC frame markers/linked tone onset. No skipped assertions or automatic retries qualify a result.

## Known limitations and risks

The exact two-GiB fixture uses legal MP4 padding: it qualifies I/O, not arbitrary camera decoding. Initial encoded-file qualification covered 19.95 MiB; owner-media follow-up now verifies actual 118.12-MiB H.264/AAC recording import/reopen/seek and linked edits, with sustained playback results in the follow-up evidence linked from STATUS. Historical one-second 4K/high-bitrate 720p measurements were slower than real time and are not requalified here. Current full-duration owner-media playback is reported separately; no universal native decode/proxy throughput is claimed. The current AAC/MP3 overlap completes three cycles at 30 FPS with zero drops/underruns; historical cycles and slower 4K measurements remain documented. Full supplied-video playback reaches 30.03 FPS for both samples and 29.69 FPS for the portrait recording, with 20 portrait drops and zero underruns. Occasional held frames remain, and headless portrait throughput is 14.09 FPS. Audio/clock measurements do not calibrate physical speaker/display latency. Native MP3 delay is retained, without a gapless promise. Other browsers and prolonged camera/long-project behavior remain unqualified.

The one-way IndexedDB upgrade means older M3 code requesting version 1 cannot reopen the upgraded store. Close old tabs and retain originals/manifests. Browser storage can be evicted; quota estimates are advisory. Without Web Locks deferred abandoned-stage cleanup is safer than deleting live work. Committed originals remain conservatively retained. Preview bitmap cache budgets do not bound all native/browser/GPU memory. Export and M4 remain unavailable.

## Verification instructions

From this feature checkout: `npm ci`, `npm run typecheck`, `npm run lint`, `npm run test`, `npm run build`. Run full dev/production Chrome suites on isolated ports as documented in [TESTING](TESTING.md). Import an owned H.264/AAC MP4 or MP3, place it, play/seek/trim/change volume, undo/redo and reopen. For ALAC MP4, cancel or deliberately choose video only; confirm no silent fallback. Run the separate generated-large-file qualification only with adequate storage; do not place large generated media in Git.

## Files changed

- `AGENTS.md`
- `README.md`
- `apps/web/qualification/preview-api.ts`
- `apps/web/src/features/media/MediaPanel.tsx`
- `apps/web/src/services/import-media.ts`
- `apps/web/src/services/media.worker.ts`
- `apps/web/src/state/workspace-store.ts`
- `docs/PRODUCT.md`
- `docs/architecture/MEDIA_ENGINE.md`
- `docs/architecture/PROJECT_FORMAT.md`
- `docs/architecture/RENDERING.md`
- `docs/architecture/RISKS.md`
- `docs/architecture/SYSTEM.md`
- `docs/decisions/0009-resource-aware-media-import.md`
- `docs/decisions/0010-sequential-preview-decoding.md`
- `docs/decisions/README.md`
- `docs/implementation/DEPENDENCIES.md`
- `docs/implementation/DEPENDENCY_LICENSES.json`
- `docs/implementation/MILESTONE_3_1_AFTER.json`
- `docs/implementation/MILESTONE_3_1_AUDIO_REFERENCE.json`
- `docs/implementation/MILESTONE_3_1_BEFORE.json`
- `docs/implementation/MILESTONE_3_1_LARGE_IMPORT.json`
- `docs/implementation/MILESTONE_3_1_LARGE_IMPORT_PRODUCTION.json`
- `docs/implementation/MILESTONE_3_1_MEDIA.md`
- `docs/implementation/MILESTONE_3_1_OWNER_MEDIA.json`
- `docs/implementation/MILESTONE_3_1_PERFORMANCE.json`
- `docs/implementation/MILESTONE_3_1_PERFORMANCE_BASELINE.json`
- `docs/implementation/MILESTONE_3_1_PERFORMANCE_INTERMEDIATE.json`
- `docs/implementation/MILESTONE_3_1_PLAYBACK_OVERLAP.json`
- `docs/implementation/MILESTONE_3_1_PLAYBACK_PERFORMANCE.json`
- `docs/implementation/MILESTONE_3_1_PR.md`
- `docs/implementation/MILESTONE_3_1_RESOLUTION_PERFORMANCE.json`
- `docs/implementation/MILESTONE_3_STATUS.md`
- `docs/implementation/ROADMAP.md`
- `docs/implementation/STATUS.md`
- `docs/implementation/TESTING.md`
- `docs/implementation/screenshots/m3-1-workspace-desktop.png`
- `docs/implementation/screenshots/m3-1-workspace-narrow.png`
- `package-lock.json`
- `packages/media-engine/package.json`
- `packages/media-engine/src/decoder.ts`
- `packages/media-engine/src/import-policy.ts`
- `packages/media-engine/src/index.ts`
- `packages/media-engine/src/inspect.ts`
- `packages/media-engine/src/repository.ts`
- `packages/media-engine/src/video-color.test.ts`
- `packages/rendering/src/playback.ts`
- `playwright.config.ts`
- `scripts/benchmark-import-preview.mjs`
- `scripts/benchmark-preview.mjs`
- `scripts/check-boundaries.mjs`
- `scripts/diagnose-import.mjs`
- `scripts/generate-compatibility-fixtures.mjs`
- `scripts/qualify-large-import.mjs`
- `tests/e2e/media-import.spec.ts`
- `tests/e2e/preview.spec.ts`
- `tests/e2e/timeline.spec.ts`
- `tests/fixtures/README.md`
- `tests/fixtures/av-h264-aac.mp4`
- `tests/fixtures/av-h264-alac.mp4`
- `tests/fixtures/compatibility.json`
- `tests/fixtures/long-601s.mp4`
- `tests/fixtures/pal-sdr-avc.mp4`
- `tests/fixtures/red-4k.mp4`
- `tests/fixtures/tone.mp3`
- `tests/integration/asset-identity.test.ts`
- `vitest.config.ts`
