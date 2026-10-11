# feat: add qualified offline video/audio export

Local PR draft for `feature/milestone-4-export` → `main`, based on merged M3.2 `e5b60ba`. Publication and merging require owner authorization.

## Summary

A project containing supported video/audio edits can now render an immutable snapshot offline, finalize and validate a real encoded file, download it, and play it. Existing timeline edits, transforms, composition and audio mixing use the same evaluation as preview. The job reports actual rendering/encoding/writing progress, supports cooperative cancellation and recovery, and retains original media and saved edits.

Qualified output is 720p/1080p landscape/portrait/square at 30 FPS. VP9/Opus WebM is the audible profile in the recorded Chrome environment. MP4 requires all needed native encoders; here it is video-only because AAC encoding is unavailable. VP8 is excluded after an independently decoded color-parity failure. Unavailable formats have explicit reasons and are never silently substituted.

## Files and architecture impact

- `packages/rendering`: exact arbitrary rational-time visual evaluation, immutable offline plan/traversal and chunked shared audio mixing, with endpoint/profile tests.
- `packages/media-engine`: original-resolution decoder mode, native encoder/mux adapter, actual configuration probes, final-file validation, bounded streaming OPFS output and lock-safe recovery.
- `apps/web/src/services`: versioned export worker/job lifecycle, original asset resolution, deadlines, cancellation, resource ownership and stage cleanup.
- `apps/web/src/features/export`, workspace toolbar/styles: accessible modal configuration, truthful estimates/progress/errors, cancel/retry, validated download/playback. React does not decode or encode.
- `apps/web/qualification`, scripts and browser tests: separate codec/reference/performance tools; twelve real export scenarios and independent FFmpeg checks. CI installs FFmpeg only as a development test tool.
- Documentation: ADR 0012, product/system/media/rendering contracts, roadmap/status, qualification artifacts and verification instructions.

No new runtime dependency or serialized project schema. No changes to the playback audio master clock. No later milestone features.

## Validation evidence

The fresh merged-main baseline passed all gates before implementation: 56 unit/integration tests and 61 tests in each browser suite. The updated suite contains 58 unit/integration and 73 browser tests, including unchanged strict M3.2 timing regressions. Final type checking, lint/boundaries/formatting and build pass; **58 unit/integration tests, 73 development browser tests (7.9 min) and 73 production browser tests (3.2 min) pass**, with zero skips/retries. [M4 status](MILESTONE_4_STATUS.md).

Thirty actual codec/profile outputs fully decoded independently. Retained rejected VP8 RGB MAE was 17.50 against limit 8; qualified VP9 maximum sampled RGB MAE was 1.21 and PCM MAE below 0.01. Tests cover real H.264/AAC, VP8/Opus, MP3 and PCM sources; trim/split/gaps/layers/transforms/audio edits; portrait geometry; an encoded source above ten MiB; actual downloaded-file playback; cancellation, quota failure, worker crash, stage recovery and original project preservation.

A separate headed sixty-second two-video/four-audio workload exported all 1,800 frames with matching stream durations: 24.66 s at 720p and 43.87 s at 1080p. Cancellation cleanup took 233 ms. Recorded Inputs/samples/bitmaps/iterators balanced and temporary stages were removed. Peak browser-tree RSS was approximately 1.44/1.68 GiB; application cache counts alone do not capture native/browser memory. [Raw performance evidence](MILESTONE_4_PERFORMANCE.json), [codec evidence](MILESTONE_4_CODECS.json), [retained failures](MILESTONE_4_BEFORE.json).

## Known limitations and risks

This completes the implemented video/audio export foundation, **not full MVP release**: earlier image/static-title/font requirements remain unavailable and block the broader PRODUCT acceptance scenario. The ten-minute/500-clip/one-GiB safety bounds are not long-project performance guarantees. Only the stated Chrome/Linux workload is measured. Other browsers, camera/color/HDR edge cases and 4K/long-project performance remain unqualified. OPFS/Web Locks and qualified native encoders are required. Storage can fill after preflight or be evicted. Native crashes can require reopening Export to clean an abandoned stage. AAC audio MP4 and VP8 are unavailable here. Close releases the temporary result, so download first.

## Verification

Use pinned Node/npm, `npm ci`, and development-only FFmpeg/ffprobe on PATH (or `CLIPCRAFT_FFMPEG`/`CLIPCRAFT_FFPROBE`). Run typecheck, lint, unit/integration tests, build, and both full Playwright suites with two workers. See [exact instructions and manual review](MILESTONE_4_STATUS.md#reproduction). Benchmark separately from tests. Review available format reasons; edit/import/export/download/play an owned project; cancel and retry; verify the original saved edits reopen unchanged. No automatic push, merge or M5 work.

## Complete changed-file inventory

```text
.github/workflows/ci.yml
AGENTS.md
README.md
apps/web/qualification/export-codecs.ts
apps/web/qualification/export-codecs.worker.ts
apps/web/qualification/export-reference.ts
apps/web/qualification/export-reference.worker.ts
apps/web/qualification/main.ts
apps/web/src/App.test.tsx
apps/web/src/features/export/ExportPanel.tsx
apps/web/src/features/workspace/Toolbar.tsx
apps/web/src/services/export-job.ts
apps/web/src/services/export.worker.ts
apps/web/src/styles.css
docs/PRODUCT.md
docs/architecture/MEDIA_ENGINE.md
docs/architecture/RENDERING.md
docs/architecture/RISKS.md
docs/architecture/SYSTEM.md
docs/decisions/0012-offline-video-audio-export.md
docs/decisions/README.md
docs/implementation/MILESTONE_4_BEFORE.json
docs/implementation/MILESTONE_4_CODECS.json
docs/implementation/MILESTONE_4_MEDIA.md
docs/implementation/MILESTONE_4_PERFORMANCE.json
docs/implementation/MILESTONE_4_PR.md
docs/implementation/MILESTONE_4_STATUS.md
docs/implementation/ROADMAP.md
docs/implementation/STATUS.md
docs/implementation/TESTING.md
packages/media-engine/src/decoder.ts
packages/media-engine/src/export-encoding.ts
packages/media-engine/src/index.ts
packages/rendering/src/evaluator.ts
packages/rendering/src/export.test.ts
packages/rendering/src/export.ts
packages/rendering/src/index.ts
scripts/qualify-export-codecs.mjs
scripts/qualify-export.mjs
tests/e2e/export.spec.ts
tests/e2e/timeline.spec.ts
```
