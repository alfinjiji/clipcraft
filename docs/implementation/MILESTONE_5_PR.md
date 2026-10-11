# feat: M5 text, image overlays and captions

## Objective and resulting behavior

Creators can import still images, add styled static titles, manually author/import caption cues, and export the same visible composition. New projects remain empty; media and processing stay local. This completes the bounded M5 scope approved after M4.1, without introducing speech recognition, effects, services or M6.

## Implemented features

- PNG/JPEG import, metadata/dimension checks, original-byte storage, five-second placement, transforms/crop/fit/alpha, track visibility/order, timeline move/trim/split/duplicate/delete, undo/redo, save/reopen/manifest backup/restore and verified relink.
- Plain-text titles with explicit newlines and wrapping, bundled verified Noto Sans regular/bold, font size, text box, alignment, fill, outline/background, timing/position/rotation/opacity and existing history/persistence operations.
- Manual captions and shared group styles; bounded plain UTF-8 SRT/WebVTT import, exact frame quantization preview/confirmation, atomic insertion, frame-based editing, visible enabled burn-in and actual SRT/VTT downloads. Unsupported settings/markup/overlaps reject with an explanation.
- Strict schema v2 and validated v1 migration. Old snapshots open in memory without automatic persistence; explicit save or a content edit writes v2 through existing CAS/prior-snapshot protection. Identifiers, exact source/timeline mapping and original asset bytes remain intact. Older app versions cannot read newly saved v2 manifests.
- Responsive property access, labeled controls, text-input shortcut isolation and explicit missing image/font/glyph/layout failures. No silent omission, glyph fallback or fabricated export success.

## Architecture and preview/export integration

Schema owns discriminated media/title/caption descriptors, font IDs/hashes, caption groups and rational interchange. Text/caption variants have null asset/source fields rather than invented media references. Pure core owns new content/group-style commands and static trim/split/history. Existing Zustand adapters present the one project model.

Media-engine inspects bounded raster inputs and owns font byte/hash/glyph qualification. An app-owned static worker prepares images/fonts/layouts and returns owned bitmap clones through bounded requests; React does not decode or render output text. Rendering owns shared sequence-space text layout/composition and visibility. Preview rasterizes text at its presentation axis; export uses output-sized text and original images, with the same crop/transform/order contracts. The isolated qualification worker remains outside editor imports.

Static LRU is 48 MiB, for 120 MiB total video/PCM/static cached bytes; transient/native/GPU memory is separate. Oversized permitted images are uncached and caller-owned. Eviction, stale generations, project switches and export `finally` release resources. AudioContext remains master and the existing final-draw freshness requirement stays strictly below 40 ms.

[ADR 0014](../decisions/0014-static-visuals-and-caption-documents.md), [approved plan](MILESTONE_5_PLAN.md), [font provenance and OFL](../../apps/web/src/assets/fonts/README.md).

## Validation and real-media evidence

Final local validation **passed**, without skips/retries:

- Native Node 24.13.1/npm 11.8.0, Chrome 154.0.8037.97/FFmpeg 6.1.1: tooling 6, strict typecheck, lint/import boundaries/format, production build, **69 unit/integration**, **84 development (9.9 min)** and **84 production (4.7 min)** browser tests.
- Docker pinned Node/npm, Chrome for Testing 156.0.8078.4/FFmpeg 5.1.9: development build, units 69, production validation (static/tooling/units/build), **84 development (8.9 min)** and **84 production (4.3 min)** browser tests. Container evidence is separate from host performance. Docker launch/health and native-Chrome HMR/secure-context/OPFS smoke also pass; only task containers are stopped, retaining volumes.
- Mixed two-video/four-audio/image/title/two-caption export: eight decoded frame comparisons maximum **1.6534/255 native**, **1.7514/255 Docker** (≤8 required); PCM **0.00273055** (<0.01 required). Actual portrait/square VP9 and landscape video-only H.264 static output pass independent decoding/parity.
- Sixty-second, 142-clip headed native benchmark: actual presentation/audio maximum **25.33 ms** (<40 required), P95 **20 ms**, **0.22%** drops, zero underruns/natural end. Native warm-seek P95 **209.7 ms** misses proposed 200 ms target; automation-inclusive P95 **415.85 ms** is separately recorded. Ten cleanup cycles pass; cancellation **166.04 ms**.
- Actual sixty-second VP9/Opus: 720p **26.89 s**, aggregate Chrome peak RSS **1.72 GB**; 1080p **47.02 s**, **1.80 GB**. Exactly 1800 frames per output; independent probe/decode and resource closure pass. Tiny owned sources are reused; no universal 500-clip/4K/camera throughput claim.

```sh
npm ci
make test-tooling
npm run typecheck
npm run lint
make format-check
npm run test
npm run build
npm run test:e2e -- --workers=2
npm run test:e2e:production -- --workers=2
make docker-build
make docker-test
make docker-build-production
make docker-test-e2e
# Against an isolated local production server, with Chrome/FFmpeg configured:
CLIPCRAFT_BASE_URL=http://127.0.0.1:<port> PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-static.mjs
```

[Structured gates/parity](MILESTONE_5_QUALIFICATION.json), [performance/resources](MILESTONE_5_PERFORMANCE.json). GitHub CI cannot be inferred from local gates; inspect the published PR's current checks before merge.

Commands: pinned `npm ci`; `make test-tooling`; `npm run typecheck`; `npm run lint`; `make format-check`; `npm run test`; `npm run build`; isolated-port Chrome `npm run test:e2e -- --workers=2` and `npm run test:e2e:production -- --workers=2`; isolated Compose project `make docker-build docker-test docker-build-production docker-test-e2e`. Independent FFmpeg/ffprobe is development-only. `node scripts/qualify-static.mjs` records the owned sixty-second two-video/four-audio/image/title/changing-caption workload and ten resource cycles.

New real browser cases cover alpha, orientation, relink/history/reopen, cue boundaries/sidecars, schema migration without an auto-write, font corruption with no replacement/download, independent known glyph layout, keyboard/narrow-layout access and actual downloaded VP9/Opus/H.264 burn-in output. Existing playback, stalls, AAC/MP3, four-source audio, two-video composition, CAS/quota/staging/recovery, export failure/cancellation and independent PCM/pixel assertions remain active. Pixel mean-channel ≤8/255 and PCM <0.01 are unchanged. The separate uncompressed font reference uses its own known coordinates and font loading at the transparent-bitmap boundary, with nonempty coverage difference <5% and bounds within three pixels.

Evidence uses only original owned fixtures and licensed fonts. No private test media is committed. See [M5 status](MILESTONE_5_STATUS.md) for exact environments, timings, initial failures/corrections and limitations.

## Browser/codec limitations, known issues and risks

PNG/JPEG only: ≤32 MiB, 8192 pixels/axis, 16 megapixels; eight-bit SDR grayscale/RGB/alpha. Animated images, SVG, embedded profiles and non-sRGB gamma remain unqualified. Text ≤2000 code points/16 lines, only bundled regular/bold Latin/Latin-1/common punctuation; complex scripts, emoji and custom fonts fail explicitly. Box overflow blocks rendering rather than truncating text.

Plain SRT/VTT ≤1 MiB/500 cues, ≤16 caption groups; no rich settings/styles/regions/ASR. Import floors starts/ceils ends with confirmation; export rounds to nearest millisecond (ties upward) and rejects collapse/overlap or output beyond the byte limit. Sidecar timing is normalized, not byte-identical to input.

Two simultaneous videos/four audio sources plus four static overlays. Existing export ceilings are ten minutes/500 clips/one-GiB output. These are safety bounds, not universal throughput guarantees. OPFS/Web Locks and runtime codec probes are required. Qualified VP9/Opus and video-only H.264 remain explicit; unavailable AAC encoding prevents audible MP4, and VP8 export remains blocked for color fidelity. Browser storage may be evicted; manifest backups and original-file relink remain necessary. Other browsers, arbitrary camera/HDR/4K/long projects and physical device timing remain unqualified.

Warm-seek P95 exceeds its proposed target. One earlier cleanup-seek timeout did not reproduce in the subsequent full benchmark/ten-cycle diagnosis; its scheduling cause is unconfirmed. Native/GPU memory attribution and cross-browser text pixels remain unqualified. Project-code licensing remains an owner decision before public release; bundled fonts retain their OFL license.

Schema v2 is a compatibility change. Retained v1 validators and prior snapshots protect reading/recovery; newly saved v2 content requires this or a later version. Font licensing/provenance is recorded; no new npm/runtime/model/server dependency was adopted.

## Regression assessment

All existing mandatory assertions remain active and pass in native/container development/production. Static preflight overlaps bounded serial video retrieval and is memoized per project/revision/size/generation; failures still prevent presentation, future cues are checked and cancellation closes acquired resources. AudioContext remains master and <40 ms freshness is unchanged.

Initial test/setup failures were corrected without tolerance changes: stale revision sampling, font-fetch interception, transparent reference antialiasing, reload-before-save fixture loss, asynchronous staging release and narrow-layout save/property access. One earlier five-second cleanup seek timed out; the later instrumented full benchmark and separate ten-cycle reproduction passed with the same deadline. Its scheduling cause remains unconfirmed, so intermittent-load risk is disclosed. Browser rasterization varies by version; parity is verified within each qualified browser. No unresolved data-loss/correctness/security failure is observed in the final gates.

## Manual QA

1. Start the editor locally. Import the owned alpha PNG and oriented JPEG; place them and verify expected transparency/orientation. Change crop/fit/position/opacity and compare undo/redo.
2. Open Text, enter a multiline Latin title, add at the playhead and edit font/box/colors/outline/background. Seek before/inside/after the clip and split/trim/duplicate it.
3. Open Captions, add a manual cue or import the owned SRT. Read cue-count/rounding confirmation, cancel once, then confirm. Edit a group's style and verify all its cues. Download SRT/WebVTT and check timings.
4. Save/reload, download/restore a manifest and remove only a test asset binding in an owned test profile; relink the original and compare the composition. Never clear real owner storage.
5. Export qualified WebM with audible media and video-only MP4 with static-only content, including portrait/square. Play downloaded output independently and compare cue boundaries/visual transforms. Cancel an export and verify no success download or leftover job.
6. In an owned profile open a saved v1 project: loading alone must not overwrite it. Explicitly save; inspect schema v2 and preserved original content/revision progression.
7. Try unsupported glyphs, malformed subtitles, missing/corrupt font bytes and oversized/profile-tagged images. The app must explain the failure and avoid successful output with omitted content.
8. Use keyboard navigation and a narrow window to access text/caption properties. Typing Space/Delete/undo inside text fields must not trigger timeline actions. Confirm reduced motion and visible focus.

## Screenshots

![Owned ten-clip mixed-media workspace](screenshots/m5-static-workspace.png)

Actual native test scene: two videos/four audio sources plus a transformed alpha image, title and two caption cues. Only original owned fixtures are shown.

## M5 Definition of Done

- [x] All approved image/title/manual-caption features work through commands/history/persistence.
- [x] Strict v1/v2 migration preserves data and never writes solely on open.
- [x] Owned original PRODUCT composition and caption extension export faithfully.
- [x] Independent font, alpha/orientation, caption boundary, pixel/PCM and timing checks pass.
- [x] Sixty-second workload and ten cleanup cycles have recorded evidence and limits (warm-seek target miss and intermittent-load risk disclosed).
- [x] Complete native/container mandatory gates pass without skipped/retried assertions.
- [x] Licenses, schema/contracts, roadmap/status/handoff and complete file inventory updated.
- [ ] Diff contains no unrelated/sensitive files; conditional commit/push completed.
- [ ] Available GitHub CI status inspected and reported accurately.

No automatic merge. M6 requires M5 owner review/merge and separate implementation authorization.


## Existing files modified

- `AGENTS.md` — Record current owner-approved M5 and conditional publication gate.
- `README.md` — Describe implemented static editing, commands, schema compatibility and limits.
- `apps/web/qualification/export-reference.worker.ts` — Extend the isolated uncompressed reference to static images/fonts/layout.
- `apps/web/src/features/media/MediaPanel.tsx` — Enable bounded image selection/cards and original static tool panels.
- `apps/web/src/features/properties/PropertiesPanel.tsx` — Handle static variants without fabricated source-time controls.
- `apps/web/src/features/timeline/TimelinePanel.tsx` — Display static clip names and apply existing timeline/history interactions.
- `apps/web/src/services/export.worker.ts` — Preflight static resources in the export worker and dispose them in every outcome.
- `apps/web/src/services/preview-media.ts` — Compose the static adapter with existing bounded native media decoding.
- `apps/web/src/state/workspace-store.ts` — Adapt atomic title/caption/import/download commands and explicit v1 migration saves.
- `apps/web/src/styles.css` — Style static controls and retain property/save access at narrow widths.
- `docs/PRODUCT.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/architecture/PROJECT_FORMAT.md` — Document strict schema v2, nullable static sources, caption groups and explicit validated migration.
- `docs/architecture/RENDERING.md` — Document shared static preflight/layout/composition, verified fonts and resource ownership.
- `docs/architecture/SYSTEM.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/decisions/README.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/AI_HANDOFF.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/DEPENDENCIES.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/ROADMAP.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/STATUS.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/TESTING.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/roadmap/CREATOR_FIRST.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `packages/editor-core/src/timeline.test.ts` — Narrow the original media fixture type without changing assertions.
- `packages/editor-core/src/timeline.ts` — Implement content/group-style commands and correct static history/trim/split/cleanup.
- `packages/media-engine/src/index.ts` — Expose focused public APIs while retaining package boundaries.
- `packages/media-engine/src/inspect.ts` — Route bounded PNG/JPEG inspection through media-engine.
- `packages/media-engine/src/preview-port.ts` — Add optional static preparation/raster requests and resource diagnostics.
- `packages/media-engine/src/repository.ts` — Expose migration state without modifying stored snapshots on load.
- `packages/project-schema/src/index.ts` — Expose focused public APIs while retaining package boundaries.
- `packages/project-schema/src/model.ts` — Define schema v2 title/caption variants, group styles and verified font identities.
- `packages/project-schema/src/validation.ts` — Strictly validate v2 and migrate validated v1; bound text/styles/references.
- `packages/rendering/src/evaluator.test.ts` — Verify decoded-frame cleanup when static preflight fails, including inactive future text.
- `packages/rendering/src/evaluator.ts` — Plan static layers independently and share exact composition geometry.
- `packages/rendering/src/export.test.ts` — Narrow video-only assertions for the new discriminated visual-layer union.
- `packages/rendering/src/export.ts` — Preflight/render supported static content in the existing immutable export pipeline.
- `packages/rendering/src/index.ts` — Expose focused public APIs while retaining package boundaries.
- `packages/rendering/src/playback.ts` — Prepare static resources before playback with presentation-sized text rasters.
- `scripts/qualify-export.mjs` — Keep the M4 default benchmark and add the optional real M5 mixed workload/resource cycles.
- `tests/fixtures/README.md` — Record reproducible owned fixture provenance.

## New files added

- `apps/web/src/assets/fonts/NotoSans-Bold.ttf` — Bundle unmodified OFL font bytes, complete license or immutable provenance/qualification notes.
- `apps/web/src/assets/fonts/NotoSans-Regular.ttf` — Bundle unmodified OFL font bytes, complete license or immutable provenance/qualification notes.
- `apps/web/src/assets/fonts/OFL.txt` — Bundle unmodified OFL font bytes, complete license or immutable provenance/qualification notes.
- `apps/web/src/assets/fonts/README.md` — Bundle unmodified OFL font bytes, complete license or immutable provenance/qualification notes.
- `apps/web/src/features/properties/TextProperties.tsx` — Expose verified font/content/group style and box controls.
- `apps/web/src/features/text/TextPanel.tsx` — Expose title/manual-caption creation and confirmed caption interchange.
- `apps/web/src/services/font-assets.ts` — Resolve only locally bundled verified font URLs.
- `apps/web/src/services/static-media.ts` — Adapt owned static-worker replies, cancellation, deadlines and diagnostics.
- `apps/web/src/services/static.worker.ts` — Own static preview resources and bounded serial requests off the UI thread.
- `docs/decisions/0014-static-visuals-and-caption-documents.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/MILESTONE_5_PERFORMANCE.json` — Record sanitized real preview/export timings, resource counters, cleanup cycles and target limitations.
- `docs/implementation/MILESTONE_5_PLAN.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/MILESTONE_5_PR.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/MILESTONE_5_QUALIFICATION.json` — Record exact native/container gate counts and independent pixel/PCM/glyph evidence.
- `docs/implementation/MILESTONE_5_STATUS.md` — Record M5 approved scope, contracts, licenses, current gates, exact qualification evidence or review instructions.
- `docs/implementation/screenshots/m5-static-workspace.png` — Show the actual owned ten-clip mixed-media workspace from a passing browser test.
- `packages/media-engine/src/fonts.ts` — Verify bundled font hashes/glyphs and own native font lifetime.
- `packages/media-engine/src/images.ts` — Inspect/decode bounded eight-bit static images with native orientation and alpha.
- `packages/media-engine/src/static.test.ts` — Test hostile raster bounds and qualified glyph policy.
- `packages/project-schema/src/captions.ts` — Parse/serialize bounded plain SRT/VTT with rational quantization and actionable errors.
- `packages/project-schema/src/legacy-model.ts` — Preserve the exact v1 model for compatibility validation.
- `packages/project-schema/src/legacy-validation.ts` — Preserve strict v1 validation before migration.
- `packages/project-schema/src/m5.test.ts` — Test migration, strict static descriptors and exact/bounded caption interchange.
- `packages/rendering/src/static-visuals.ts` — Preflight static content and own the bounded bitmap/font cache and clones.
- `packages/rendering/src/text.test.ts` — Test wrapping/box overflow and unsupported character handling.
- `packages/rendering/src/text.ts` — Share sequence-space wrapping, box validation and Canvas title/caption drawing.
- `scripts/generate-static-fixtures.mjs` — Generate original owned alpha/orientation/caption fixtures with reproducible recipes.
- `scripts/qualify-static.mjs` — Run the M5 sixty-second mixed-media qualification and ten cleanup cycles.
- `tests/e2e/static-content.spec.ts` — Validate actual static import/edit/persistence/preview/download and independent output/font references.
- `tests/fixtures/manual-captions.srt` — Provide a small original owned alpha/orientation/plain-caption fixture.
- `tests/fixtures/oriented.jpg` — Provide a small original owned alpha/orientation/plain-caption fixture.
- `tests/fixtures/overlay-alpha.png` — Provide a small original owned alpha/orientation/plain-caption fixture.
- `tests/integration/static-editing.test.ts` — Test cross-package static history, locks, atomic rollback and layer limits.
