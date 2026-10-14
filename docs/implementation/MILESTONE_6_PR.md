# feat: M6 transitions, filters and effects

This description updates existing PR11 from qualification evidence to the approved
full M6 implementation. Mandatory native/Docker gates pass. GitHub CI is checked after
publication; owner review and explicit merge approval remain required.

## Summary and objective

Creators can add polish to real clips without changing original media or shifting the
timeline: exact adjacent-cut transitions, visual fades, manual color/blur and presets
apply through the same composition rules in preview and export. The original CPU/GPU
studies could not sustain canonical real-time playback; the approved adaptive/source-
raster refinements keep explicitly approximate playback and original-grid final output.

## Implemented features

- Crossfade, smooth dissolve and fade-to-black, with exact durations, source handles,
  enabled state, removal and ordered compositing at the existing cut.
- Clip fade-in/out with retained ramp phase after split/trim and explicit edge reanchor.
- Brightness/contrast −100…100, saturation 0…200, tent blur 0…24 sequence pixels; Warm,
  Cool, Mono and Vivid presets with 0…100 intensity. Individual resets/toggles and reset
  to original preserve trims/transforms/text/audio/original files.
- Real inspector/library/timeline controls, active/disabled badges, transition selection,
  undo/redo, save/reopen and validated backward compatibility.
- Explicit Auto/Quality/Performance grids and original-quality paused inspection; shared
  original-grid export, bounded workers/queues/cache/scratch and visible capability errors.
- Live range intent changes real pixels without autosave/history; cancellation restores
  the authoritative document and confirmation commits once.

## Architecture changes

Schema/core remain pure; media-engine owns decoding/storage/native lifetimes; rendering
owns the one CPU preset/manual-color/tent/alpha/pair implementation; the app owns workers
and UI transport. Preview source workers overlap native delivery with composition under
one-ready/one-flight/one-consumer leases. Immutable contexts bind originals once; stale
generations close outputs. No CSS filters, separate export algorithm, dependency, cloud
upload/backend/service or mandatory GPU was introduced. No-effect/disabled/neutral
projects retain the existing M4/M5 rendering path. Independent audio behavior is unchanged.

The current decision is [ADR0015](../decisions/0015-adaptive-visual-effects.md).
All original CPU/WebGL/owner/adaptive/overlap failures and measured source hashes remain
preserved. Passed initial raster matrices activate the owner's full implementation
approval; a prototype capacity pass alone is not application completion.

## Modified files and purpose

See the complete [file inventory](MILESTONE_6_FILES.md), with every modified/new path and
its purpose. Modified groups include current schema validation/model/public exports,
pure timeline edits, decoder raster/cache interfaces, migration warnings, composition/
audio-clock/export integration, preview/export workers, workspace state, inspector/
timeline/preview/media UI, styles, existing schema/store/static tests and current docs.
Existing Makefile, Dockerfile, CI, dependencies and lockfile are unchanged.

## New files and purpose

The inventory separates new schema descriptors/preserved v2 validation; core/schema/
rendering/resource/source-lane tests; shared CPU/color/tent renderer and visual plan;
geometry source sizing; production effect composition/source workers/ports; inspector/
library/transition controls; real UI/export tests; qualification/reference runners;
raw results/provenance; ADR/editing/status docs. Historical isolated lab helpers remain
outside editor imports. Generated encoded media, build/log outputs, external archives,
local proxy helpers and credentials are excluded.

## Timeline and rendering logic

A durationD window is `[cut−floor(D/2),cut+ceil(D/2))`, D≥2 and ≤two timeline seconds.
Endpoints remain adjacent on one visual track; no ripple or implicit clip/sequence shift.
Crossfade uses linear progress; dissolve uses `3p²−2p³`. Both require actual video
leading/trailing handles. Fade-to-black samples only the ordinary spans and is exactly
opaque black at the cut. Gaps/ordinary same-track overlaps do not synthesize transitions.
Tracks above a pair stay above it. Hidden tracks/disabled endpoints make retained edges
inactive; invalid adjacency/handles/window/fade/layer combinations reject atomically.
A pair consumes two video contributions; the existing two-video/four-static limit applies.

Evaluation order is canonical geometry→preset/intensity→brightness/contrast/saturation→
exact premultiplied tent blur with transparent-zero extension→opacity/clip fade→paired
composite at trackz→scene→presentation/output conversion. Filter values use versioned
encoded SDR math with documented half-up quantization. No effect leaks through Canvas
state. Scratch is reused; only four byte-bounded static processed frames may be cached
in approximate preview, and original-grid processed caches are disabled. Equivalent
alpha-support work retains the full raster planes, kernel/radius and allocation ledger.

## Schema and migration behavior

Version3 adds fixed nullable versioned effect slots to visual clips (audio uses null) and
sequence transition descriptors. Unknown fields/versions, invalid disabled values,
references, ranges and overlapping windows remain errors. Validate the complete v1/v2
document before adding neutral effects/empty edges in memory. Opening does not write;
explicit save/edit writes 3 through existing CAS/prior snapshots, with an older-app warning.
No storage-store upgrade, original-media rewrite, silent downgrade or corrupt-file repair.
Undo/redo and restored copies use the same validated document contract.

## Preview/export parity verification

One production renderer is imported by preview composition and export workers. Adaptive
playback is labelled approximate at 540/360/240 short edge, with geometry-derived source
sizes and visible detail caps; original stills/export use original sources and the full
sequence grid. Smaller output profiles resize the completed scene rather than changing
sequence blur/filter math. Equal-grid parity is the contract, not equality between an
approximate thumbnail and final pixels.

Four real-media cases each compare12 full-grid actual preview hashes with original-grid
witnesses, then independently FFmpeg-decode sampled exported pixels within≤8/255 mean
error and stereo PCM withinRMSE<0.025. Shared witnesses establish parity; independent
scalar/color/alpha/tent convolution and existing media/font references establish the
separate algorithm/source correctness. All frame boundaries and all three transition
kinds are represented. The measured short-case PCM RMSE is 0.00275722.

## Test commands and results

Fresh merged-main baseline was verified before integration. On the current source,
Docker development/build/HMR/secure-context/OPFS/unit/production-validation gates pass:
6 tooling, 143 unit/integration tests in 28 files, typecheck, lint, format/import boundaries
and build. Full Docker browser recovery passes **99 development +99 production** tests
(6.3/4.0 minutes). Development service shuts down with persistent volumes retained.
The first vfs ENOSPC attempts and their nonzero statuses remain recorded; only verified
unused task-owned images/cache were removed, without changing assertions.

Current complete native recovery `make format-check check` passes **6 tooling, 143
unit/integration tests in 28 files, 99 development +99 production browser tests**
(6.1/4.0 minutes), typecheck, lint, format/import boundaries and build. Storage-invalidated
attempts remain recorded; all gates are rerun successfully without skips/retries or
weakened assertions. Existing native/Docker Make and CI contracts are retained.

Application benchmarks use `scripts/qualify-m6-application.mjs` with explicit server,
geometry, owned sources and unique report path. Completed reports are audited using
`scripts/verify-m6-application-report.mjs`; preview-only and lifecycle-only supplements
are explicitly scoped and cannot certify full outputs. Source hashes and stage limits
are in `MILESTONE_6_APPLICATION_LONG_PROVENANCE.json` and
`MILESTONE_6_APPLICATION_FINAL_PROVENANCE.json`.

## Real-media validation

Short outputs use real H.264/AAC and VP8/Opus sources, PNG/title/caption layers, maximum
blur, all presets/manual adjustments, fades, opacity and15-frame edges at720p/1080p
portrait/landscape. Actual export codecs/dimensions/frame counts/audio channels/rate are
verified independently. Audio clip documents are unchanged. The completed native HD
sixty-second study contains two 1800-frame VP9/Opus outputs with 2880000 audio samples;
FFmpeg parses/decodes them. No partial staged file is reported as completed output.
The separate completed Docker long study also has two independently decoded 1800-frame
outputs. Final native and Docker real-media suites pass.

## Performance and resource findings

Current native sixty-second HD landscape preview drops 0.2778%; concurrent full effects
export/playback drops 4.7778%, with zero underruns, <40 ms maximum software offset and
17.1 ms worker pingP95. Revisited warm seekP95 is 74.8 ms; sampled presentation offsetP95
is 12 ms. Each sixty-second720p/1080p output takes about1305 seconds/21.8 minutes (0.046×
realtime): both evaluate the Full-HD sequence grid first. This is a substantial software
export-speed limitation. Native cancellation acknowledgment is67.1 ms, stage cleanup
7.0/118.4 ms and sampled aggregate Chrome peak 2151.3 MiB.

Ten native real lifecycle cycles complete with balanced resource/lease/sample/cursor/
bitmap/cache/font/port ownership and no forced cleanup. Full scratch 95.92 MiB, selected
preview scratch 6.48 MiB, full input peak 31.70 MiB, extra transfer 2.35 MiB and full decoded
cache peak 31.64 MiB remain within approved96/48/128/16/64 MiB bounds. Post-GC JS heap
falls553836 bytes; aggregate RSS rises32.6 MiB. Keep RSS/native-memory limitations explicit.
Docker portrait ordinary/concurrent drops are 0.8333%/3.3333%, zero underruns and
16.2 ms ping P95. Its completed outputs take 1106.3/1098.2 seconds (about 18.4 minutes),
with 14.8/9.7 ms stage cleanup and 66.6 ms cancellation acknowledgment.

Final changing-transition sixty-second runs pass all four geometries in both environments:
0.2778–1.0% native /0.5556–1.1111% Docker drops, no underruns and <40 ms offset. At most
two active/idle source contexts are retained; both count toward cache/transfer diagnostics
and release on context disposal. Warm seeks stay below 200 ms. The original 13.33% Docker
transition miss is preserved; bounded context reuse removes repeated worker startup.
Final ten-cycle audits also release all idle/active resources without forced termination.
Main heap series contain warm-up steps then plateaus; retain first/last increases and
RSS observations in application status rather than claiming private/native leak freedom.

## Browser and codec limitations

Recorded environment: Node24.13.1/npm11.8.0, Playwright1.64.0/Chromium156.0.8078.4,
EPYC9V74 software cloud host; nativeFFmpeg7.1.5/Docker5.1.9. Docker browser tests use4GiB
memory/1GiB shm. Actual GL probe is ANGLE Vulkan/SwiftShader, with no physical GPU;
this identifies neither the CPU effects backend nor hardware codec acceleration.
Worker Canvas2D/MessageChannel/WebCodecs, OPFS/Web Locks and runtime codec probes apply.
Effects grids are bounded to 1920 axis/2073600 pixels. Qualified output is VP9/Opus;
audible MP4 lacks AAC encoding on this host and VP8 remains excluded by prior fidelity
failure. No silent codec/audio/quality substitute. Physical Android/iPhone/GPU/browser/
thermal/battery/display timing, HDR/arbitrary camera/4K/long-project performance remain
unqualified. The ten-minute/500-clip safety ceiling is not a speed guarantee.

## Known risks and regressions

GitHub CI must be verified after publication. Native/Docker regressions, changing-
transition repetitions and meaningful cleanup/capability/source-ID regressions pass. Preserve first native long-export timeout,
post-optimization5.5% concurrent miss and previous CPU/GPU/adaptive/overlap failures.
Auto's initial capacity study takes several seconds and does not replace actual long
playback. Cloud software performance does not establish phone support. Browser storage
is evictable; backups/relink remain necessary. No automatic merge or M7 is authorized.

## Manual QA instructions

1. Start the pinned app, import owned video/audio/image and add a title/manual captions.
   Confirm no upload/authentication requirement, real preview/audio and saved status.
2. Apply every adjustment/preset, toggle and reset; drag a value to preview, Escape to
   cancel, confirm once and Undo/Redo. Reopen and compare document/output behavior.
3. Place two adjacent visual clips with actual video handles. Add each transition,
   inspect start/cut/end, change duration/kind/enable, remove, undo/redo; verify no ripple.
   Test gap/insufficient handles/locked tracks and read the explicit rejection.
4. Add fades, split/trim, verify retained phase and deliberately reanchor. Add overlays
   above/below the pair and inspect opacity/transform/crop/order.
5. Compare Auto/Quality/Performance disclosure with full-quality paused inspection.
   Export portrait/landscape720p/1080p, download/play and check captions/image/audio.
   Cancel maximum effects, close/reopen Export and switch projects; verify cleanup/retry.
6. Open a v1/v2 backup without changing it; check migration warning and explicit v3 save.
   Keep the backup for older applications. Exercise keyboard controls/mobile-width UI.

## Definition of Done checklist

- [x] All four approved initial source-raster matrices pass; historical failures preserved.
- [x] Full local effects/transitions/schema/UI/history/persistence/shared renderer scope.
- [x] Independent references and real four-geometry native effect export/audio/parity cases.
- [x] Completed native long preview/concurrent/two-full-export/ten-cycle resource study.
- [x] Complete Docker long study/resource audit and final representative repetitions.
- [x] Final native/Docker checks and meaningful cleanup/capability/source-ID regressions.
- [x] Complete diff/credential/generated-artifact review and final documentation/provenance.
- [ ] Commit/push/update existingPR11, actual GitHub CI verification/fixes and readiness review.
- [ ] Owner review and explicit merge approval. Never automatically merge or startM7.
