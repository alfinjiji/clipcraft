# M5 architecture and implementation plan — Text, Images & Captions

Status: **approved by the owner on 2026-10-11; implementation authorized**. Planning authorization was separate from implementation approval. The owner subsequently replied “yes go on”; implementation and the conditional commit/push/PR/CI workflow below are now authorized. No merge or M6 authorization.

## Verified foundation

Remote main contains merged M4.1 PR #9 at `316d3efda3543012847e1d0bb830b5e187b4d51f` (merge recorded 2026-10-11). GitHub native `checks` and `developer-tooling` jobs passed on both push/PR runs. This is remote CI evidence, not a new local M5 baseline. Planning uses a detached isolated checkout; preserve original main and historical worktrees.

Read AGENTS, README, PRODUCT, SYSTEM, historical ROADMAP, Creator-First roadmap, TESTING, AI_HANDOFF and relevant ADRs 0003/0004/0012. Current code inspection:

- `project-schema/src/model.ts` and `validation.ts`: strict version-1 manifests, images already represented with no streams; clips require media asset references. Text/font/caption descriptors do not exist.
- `editor-core/src/timeline.ts`: immutable commands and document-patch inverses; static-image trim/split handling already differs from temporal media. New clip kinds must extend that explicit distinction, not acquire fabricated video source bounds.
- `rendering/src/evaluator.ts`: rational active-frame selection and sequence-space Canvas geometry; visual planning rejects images and limits two concurrent video layers. `rendering/src/export.ts` explicitly rejects image/text export and resolves only media assets.
- `media-engine/src/preview-port.ts`: video/audio requests only. Repository owns durable snapshots and asset bindings; workers own decode/export resources. App services/store provide adapters, not a second project model.
- M4 export is immutable/offline, uses shared composition/audio, real OPFS stages and independent output validation. Existing strict timing, pixel and PCM assertions remain mandatory.

## Objective and approved-scope proposal

Finish the original PRODUCT image/static-title acceptance scenario, plus manually timed captions. Keep basic editing local, browser-only, original and non-destructive. Deliver the complete bounded scope below; sequential implementation slices do not authorize omitting features from M5 completion.

1. Still-image PNG/JPEG import, validation, durable byte storage, place at playhead, numeric/pointer move and trim, split/duplicate/delete, track visibility/order, crop/fit/position/scale/rotation/opacity, save/reopen/backup/restore and verified relink. Transparent PNG is supported only after alpha parity qualification. JPEG orientation must be applied exactly once.
2. Static plain-text titles: create/edit content, explicit line breaks and deterministic wrapping, font selection from a small bundled licensed set, size, regular/bold where a bundled face exists, fill, optional bounded outline/background, alignment, sequence-space text box, placement/rotation/opacity, timing and existing timeline/history actions. Start empty; text is entered by the user.
3. Manual captions: add/edit/delete timed segments, edit timing on integer-frame boundaries, split/duplicate/move and undo/redo, shared caption style, import/export validated plain SRT and plain WebVTT, show/hide a caption track, and burn visible captions into preview/export. Provide explicit sidecar export separately; it does not replace burn-in.
4. Accessible controls and actionable missing-image/font/layout errors. Every supported edit survives save/reload and appears in actual downloaded output.

No ASR/AI, karaoke/word animation, transitions/effects/keyframes, arbitrary SVG/HTML, animated images, GIF/APNG, HEIC/RAW, remote fonts/media, rich subtitle markup, custom font upload, server or paid dependency. No timeline-ruler redesign, new codecs/FPS/profile promises, or M6 work.

## Architecture and proposed schema v2

Keep the existing five packages. Add ADR 0014 during approved implementation to record schema, font/layout, cue-rounding and compositor decisions without erasing earlier ADR rationale.

`project-schema` owns a discriminated clip union: common identity/track/start/duration/enabled/transform; video/audio retain real asset/stream/source-time/rate/link fields; image retains an image asset and static semantics; text/caption variants contain plain text and typed style/font references with no fake asset/stream/source timeline. Caption segments are ordinary timed caption clips on visual tracks with a stable caption-group ID and sequence-owned shared style. Title and caption layouts use bounded, explicit sequence-coordinate boxes. Normal-rate media source mapping stays unchanged.

Project v2 adds only validated serializable caption styles/font descriptors required by content. A bundled font descriptor records stable ID, face/version and content hash; native FontFace, Blob, ImageBitmap, Canvas, handles and URLs never enter JSON. Media-engine resolves actual font bytes from locally bundled distribution assets; fonts are not fake video assets. No changes to IndexedDB database version merely because the JSON document version changes.

Provide a pure v1→v2 migration after validating the complete v1 input. Accept v1 restore/reopen, map existing media/image clips without altering identity, timing, transforms, links or revisions, and add empty new collections. V2 writes remain v2; older apps cannot open them. Preserve prior valid snapshots and require explicit save before persisting migration; migration alone must not replace backups or cause CAS conflicts. Reject unknown versions/keys, malicious nested content, dangling references and unsupported fonts. Exercise old current/prior snapshots, backup/restore, metadata/hash relink and conflicting tabs end-to-end. No lossy v2→v1 downgrade.

Core commands add/create/update text, caption style and atomic caption imports; inverse patches include any new sequence/project collections. Preserve locking, same-track no-overlap, grouped undo and cross-track type checks. Image/title/caption durations are sequence time; trimming or splitting does not consume a synthetic source. Duplicated text is independent; shared caption-style changes are a single undoable transaction. Splitting a caption produces two cues with the same text; merging cues is out of scope. Sequence-size changes retain sequence-space values unless the user edits them; no silent reflow model rewrite.

## Image and font ownership

`media-engine` implements bounded signature/metadata inspection and native raster decoding in app-owned workers, using existing hashing/quota/staging/relink paths for immutable original bytes. Sniff content, not filename alone. Reject animated or unsupported input explicitly. Validate dimensions before full allocation where the format permits; malformed/truncated/oversized images fail cleanly. Validate relink format, orientation, dimensions and hash. Cache identity includes asset hash, decode size and generation; preview may use scaled images while export uses originals.

Extend the media/render resource port with explicit image and font preparation APIs and lifetime contracts. Cached static resources are borrowed through leases or owned clones; callers never close a shared bitmap by accident. Cancellation, eviction, edits, project switching and worker crash release leases, bitmaps and FontFace references. Existing video/audio lifecycle and diagnostics remain intact.

Select a small redistributable font family after verifying its actual license, bytes, supported glyphs and worker behavior; preferred candidate is a SIL-OFL family with regular/bold faces. Approval of this plan authorizes a bounded open-source font adoption only after license review, not a new paid/font-service dependency. Include the license/attribution and deterministic owned fixture. No system-font dependency or silent glyph fallback. Missing/unsupported characters must produce a specific error. Initial qualified character repertoire may be restricted if shaping/coverage cannot be proved; record it before enabling the controls.

Font loading in every composing context is a feasibility gate. If worker font loading or glyph validation cannot be qualified, stop and report a blocker before changing the render architecture or claiming parity.

## Shared rendering and playback/export integration

`rendering` exposes typed visual plans for video, image, text and captions in one track order. Retain the two-concurrent-video and four-audio limits, and independently bound static overlays. No React/CSS text overlay is authoritative output.

Use one font/style resolution, wrapping/line-spacing/alignment/layout and Canvas drawing implementation in preview, offline export and the isolated reference path. Layout is computed in sequence coordinates before final output/letterbox scaling; image orientation/crop/alpha and text transforms use explicit shared contracts. Caption visibility uses half-open frame intervals and the same rational output-time sampling as M4. Caption appearance must never depend on wall-clock CSS or browser playback text tracks.

Prepare immutable static resources before playback/export. Reuse bounded layout/raster caches by text/style/font/sequence geometry and revision instead of shaping on every rAF. Edits invalidate only relevant entries and cancel stale generations. AudioContext remains master; preserve the final-draw freshness check and strict <40 ms software presentation/audio offset. Offline export retains awaited encoder backpressure, cancellation acknowledgement, OPFS cleanup and actual output checks.

Preflight the entire used snapshot: every visible image/font/glyph/style must resolve, active counts must fit, and layout must succeed before claiming success. Disabled/hidden content follows existing visibility semantics. No omitted overlay, substituted font, muted audio or automatic codec conversion. Missing-resource errors identify the affected content and recovery action.

## Caption interchange and exact timing

Implement a bounded pure SRT/WebVTT parser/serializer, separate from UI and media decoding. Support UTF-8 with optional BOM, LF/CRLF, timestamps and multiline plain-text cues. WebVTT optional cue identifiers are accepted; regions, STYLE blocks, cue settings, embedded markup and unsupported timing constructs are rejected with cue/line reasons rather than discarded. Literal plain text is never rendered as HTML.

Parse timestamps to canonical rationals. For cue interval [start,end), choose sequence-frame start `floor(start × fps)` and end `ceil(end × fps)`, preserving coverage; show a quantization summary before committing import. Zero/negative/reversed times, excessive counts/size and overlaps after quantization fail atomically. Offer no silent cue merge/truncation. Import creates one separate caption track/group; within-track overlap is unsupported, consistent with existing core rules. Negative sequence time is rejected.

Export sidecars from exact frame times, rounded to the nearest millisecond with a documented tie rule. Reject any rounding that collapses a cue or creates overlap; report required timing edits. Preserve Unicode/newlines and make timing normalization explicit; imported files are not promised byte-identical round trips. Sequence endpoints and mixed rational FPS need dedicated tests.

## Proposed resource envelope

These are conservative implementation bounds to qualify, not measured performance claims. Change them only with documented evidence and owner review if materially expanding scope.

- PNG/JPEG ≤32 MiB each, ≤8192 pixels per axis and ≤16 megapixels; no expansion of existing 2 GiB video import policy. Original bytes remain intact.
- Two simultaneous video layers plus at most four static visual overlays total (images/titles/captions); four audio sources unchanged. Hidden/disabled items do not count. Keep export ≤10 minutes/500 total clips/one-GiB output.
- SRT/VTT ≤1 MiB; ≤500 imported cues and global export clip bound still applies. Titles/cues ≤2000 Unicode code points each; ≤16 lines and ≤16 caption styles per sequence; only bundled approved font faces. Text box/size/stroke ranges are validated and exported exactly.
- Static bitmap/layout cache budget ≤64 MiB within an explicitly accounted combined application decoded-cache target of 128 MiB; native/GPU/browser memory remains separately measured. Downscale preview resources on demand rather than retaining every original bitmap.
- Re-run the owned sixty-second 1080p30 two-video/four-audio workload with an image, title and changing captions; report warm-seek and presentation P95/drops, export duration and process RSS. Proposed TESTING targets stay targets until measured; ten-minute/4K/universal browser performance is not implied.

## Implementation sequence after approval

1. Fetch main again and inspect worktrees/dirty state. Create `feature/milestone-5-text-images-captions` from that latest verified main in an isolated worktree. Carry this approved plan into the branch. Run locked native install and the complete baseline, including real M4 export and dev/production browser tests; any failure blocks implementation.
2. Record ADR 0014, font/license and worker capability qualification. Implement v2 schema/migration and pure command/history tests before enabling controls.
3. Deliver image import/storage/relink and shared composition as a complete preview/export slice, including alpha/orientation/failure cleanup.
4. Deliver bundled font loading, static text commands/layout/property UI and parity tests. No font fallback acceptance.
5. Deliver caption commands, styles, editor, bounded parser/serializer, import-confirmation quantization and real burn-in/sidecar validation.
6. Exercise the original PRODUCT scenario, extended caption scenario, accessibility and resource/performance qualification. Fix all regressions without weakening assertions. Update docs/status/handoff and inspect the complete diff.
7. Commit and push only after mandatory validation passes. Create/update the single PR specified below, inspect CI, fix failures on the same branch, and report actual available results. Never merge automatically or start M6.

## Expected files and boundaries

Existing modifications: schema model/validation/index/tests for v2; core timeline/history/query tests for clip variants and undo; media import/repository/decoder/port tests for raster bindings and resource lifetimes; rendering evaluator/playback/export and tests for shared static plans; app worker/services/store/media/properties/timeline/navigation for explicit operations; isolated export reference worker to cover new composition; existing suites to extend, never bypass, regression assertions.

New focused modules: schema migration and text/caption types; pure caption interchange; image inspection/decode and bundled-font adapter in media-engine; shared text layout in rendering; app text/caption panels and worker resource adapters where required; owned raster/font/caption fixtures with licenses/provenance; cross-package and real browser tests. Use existing packages and public entry points, not a generic shared package. Final file names follow existing conventions; this list is an architectural allocation, not scaffolding permission for later milestones.

Documentation: ADR 0014 and index, README, PRODUCT, SYSTEM, TESTING, dependencies/license inventory, current STATUS and roadmap/handoff gates; `MILESTONE_5_STATUS.md` and `MILESTONE_5_PR.md` with exact evidence, limitations and full changed-file inventory. Update historical statements through current banners, preserving recorded rationale.

## Mandatory validation and acceptance

Run pinned `npm ci`, `make test-tooling`, `npm run typecheck`, `npm run lint`, `make format-check`, `npm run test`, `npm run build`, full `npm run test:e2e -- --workers=2` and `npm run test:e2e:production -- --workers=2`. Use separate ports/owned profiles. Run relevant Docker build/unit/production-validation and both full browser suites through M4.1 Make targets; distinguish native/container font and codec results. No skips/retries or relaxed assertions to conceal defects.

Required added evidence:

- Strict v1/v2 migration round trips, invalid/malicious schemas, old snapshots, CAS conflict, denied/quota saves and relink failures without data loss.
- Command inverses and seeded edit sequences for all new kinds, static split/trim boundaries, locks, same-track overlaps, rational FPS, shared-style edits and atomic cue import rollback.
- Owned transparent/checkerboard/oriented images; licensed deterministic font and multiline title; corrupted raster/font/caption inputs, missing bytes/fonts/glyphs and all stated bounds.
- Actual preview pixels versus composition references at cue start/end and gaps; independently decode exported VP9/Opus and qualified video-only MP4 with FFmpeg. Retain existing mean-channel ≤8/255 and PCM <0.01 criteria; text geometry additionally checked on uncompressed references with explicit edge tolerances established before acceptance. Include an independent known glyph/line-position reference so shared-layout bugs are not self-confirming.
- Landscape/portrait/square 720p/1080p output, image alpha/orientation/crop/rotation/opacity, image/title/caption order over two videos, fonts ready on cold reopen, manual cue changes, trims/splits and save/backup/restore/relink equivalence.
- Real A/V continuity and unchanged strict <40 ms timing; seeking, pause/resume, natural end, repeated playback, transient stalls, edits during playback, four audio sources and two videos. Cancellation/crash/missing resources never produce a success download.
- Ten repeated open/seek/export/cancel/project-switch cycles: resource ownership counters return to baseline, no monotonic retained-memory growth; record hardware/browser/native and container separately.
- Keyboard/focus/shortcuts, labeled controls, text input selection/composition, contrast, narrow-layout property access and reduced motion. Screenshots/short owned-media video where practical; no private media in commits/artifacts.

Definition of Done: every proposed feature works through pure commands, undo/redo, save/load and actual shared preview/export; original PRODUCT scenario and caption extension pass; licenses and compatibility are recorded; full mandatory gates pass, CI is verified or accurately pending, and no unresolved data-loss/correctness/security blocker remains. Failure to qualify fonts/alpha/performance is a blocker, not a partial-M5 success.

## Publication workflow already authorized conditionally

After plan approval, complete implementation and mandatory validation. Review all changed files for unrelated/sensitive content, then descriptive conventional commit and normal push to `feature/milestone-5-text-images-captions`. No push when a mandatory gate fails.

Repository `alfinjiji/clipcraft`, base `main`, title **`feat: M5 text, image overlays and captions`**. Check for an existing open head-branch PR and update it instead of creating a duplicate. PR body must include objective, complete features, schema/architecture changes, all modified/new files and reasons, preview/export integration, commands/results, real-media evidence, browser/codec/font limits, issues/risks, regression assessment, manual QA, practical screenshots/video and DoD checklist.

Verify available GitHub CI; investigate failures, push normal fixes to the same branch and recheck. Never disable required checks, force-push main, bypass protection or merge without explicit owner approval. Final report includes branch/hash/PR URL/files/features/tests/CI/limitations/risks and merge readiness. Stop there. No additional publication approval is required once the plan is approved and these user-authorized conditions pass.

## Risks, decisions and approval requested

Highest risks are font/glyph/layout parity across contexts, image alpha/color/orientation, durable v1 migration and caption quantization/overlap. Qualification spikes precede UI enablement. Existing AAC encoder absence, VP8 output color failure, OPFS/Web Locks requirements and long/4K/device limitations remain unchanged.

Estimated effort: the roadmap's provisional **3–5 single-engineer weeks including QA**, revised after font/schema qualification; no delivery-date promise. Full M5 is larger than a cosmetic text panel.

Owner approval requested for this bounded complete M5 scope, v2 migration, bundled licensed fonts, PNG/JPEG-only image support, plain SRT/VTT rules and proposed resource limits. Implementation approval is recorded above; material changes to this approved scope require an amended plan. If a prerequisite requires materially different scope or architecture, return with evidence and an amended plan.
