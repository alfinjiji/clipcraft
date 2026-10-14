# Testing and qualification strategy

M1 supplies Vitest/RTL, Playwright, strict type checking, ESLint, Prettier, boundary checks and CI. M2 executes schema/core/autosave and real browser persistence suites; M3 executes actual decode, composition, PCM and synchronized-preview suites. M4 executes real export validation; M5 adds images, titles, caption interchange and burn-in parity. The broader fixture strategy below remains a continuing qualification target. Each milestone's executed evidence belongs in STATUS.

## Layers and tools

- Unit, Vitest: rational arithmetic, schema/reference validation, interval queries, commands/inverses, snapping, render plans and gain envelopes. Prefer plain domain tests over UI mocks.
- Component, React Testing Library: keyboard/focus, empty states, command dispatch, supported/disabled controls and actionable errors.
- Integration: command → document → persistence → reload; import → metadata → decode; revision → composed frame/audio → encoder/muxer. Exercise real browser APIs when required.
- E2E, Playwright: user-owned fixture import, timeline edits, keyboard alternatives, save/reload/relink, preview/seek, export/download/cancel and failure recovery. Pure headless Chromium results do not prove hardware codec support; record real headed-browser qualification separately.
- Rendering, FFmpeg/ffprobe plus image/PCM analysis: independently parse/decode exports and inspect frames/audio rather than validating output using only the producing library.
- Performance: repeatable import, seek, preview, long timeline and export workloads with actual hardware/browser details; collect dropped frames, long tasks, queue/cache sizes and throughput.

## Deterministic fixture suite

M3 generates small original assets using pinned Mediabunny and actual browser encoders; native FFmpeg is unavailable in this environment. Recipes, content hashes, browser versions and CC0 provenance are committed. Native FFmpeg/ffprobe remains required for independent M4 export verification. No copyrighted reference-product media or private footage. Keep routine binaries small; large benchmarks can be generated locally.

Include a numbered/color-coded CFR clip at 30 FPS; rational 30000/1001 FPS; known VFR timestamps; nonzero source offset and A/V stream offset; B-frames/keyframe seeking; rotated portrait footage; alpha PNG and checkerboard image; stereo pulses at known sample positions; mono and 44.1 kHz audio; AAC priming; overlapping audio/clipping; truncated/unsupported files and missing assets. Use synthetic pulse audio for sync and a tiny licensed font for text metrics. Fixtures must have expected metadata/sample times stored independently of editor output.

## Required assertions

Timeline: exact interval boundaries, no out-of-source reads, no same-track collisions, linked A/V consistency, no drift after repeated splits, undo/redo document equivalence, and transactional rollback of invalid commands. Property tests generate valid operations and assert invariants after every step.

Persistence: failed/interrupt saves keep prior snapshot, staged bytes recover, manifests survive round trips, unknown versions do not mutate, relink verifies hashes, quota errors preserve dirty state, and multi-tab writes detect revision conflicts.

Preview: latest seek wins, decoded identity matches exact source mapping, orientation/crop/layers/text are correct, muted/hidden state matches output, suspensions/underruns pause clearly and cleanup closes resources.

Export: playable MP4/WebM when qualified; codec/container/config, dimensions and expected frame count N; timestamps monotonically presented with correct mux decode order; duration within one output frame plus documented audio padding; correct first/cut/last frame identities. Sample representative transforms/gaps/text against uncompressed composition references. Initial lossy visual target is mean absolute channel error <=8/255 for flat-color regions, calibrated by profile and recorded rather than universally asserted. Text/geometry pixel checks use the uncompressed compositor; lossy edges use tolerances.

Audio: exact planned sample positions before encoding, gains/fades within numeric tolerance, independently decoded pulse alignment within one output frame and no growing drift. Require no unexpected duplicated embedded audio or abrupt chunk-boundary discontinuities. Cancellation must leave no success download, active job, orphan frame or partial durable output.

## Proposed performance budgets

Qualification workload is defined in PRODUCT: 60 s, 1080p30, two visual sources plus text, four audio sources, 500 clips, 8 GB desktop. Start targets: p95 gesture-to-state update <=50 ms, p95 warm seek <=200 ms, preview at project FPS with <5% dropped frames, steady A/V skew <=one frame, and no monotonic retained-memory growth across ten open/seek/export/cancel cycles. Cold decode seek and import have separate measured metrics. The 128 MiB decoded-cache target excludes browser/GPU internal memory and is not a total process-memory promise.

Report CPU/RAM/GPU, OS, browser version, codec profile, source bytes, viewport/preview size, repeats, medians and p95; retain baseline artifacts. Do not gate CI on wall-clock timing from unstable shared runners. Establish thresholds after M3 measurements and owner review; optimization cannot weaken fidelity checks. Export has no initial faster-than-real-time guarantee.

## Workflow and CI gates

M1 adds pinned tools, root scripts and a CI workflow for clean install, typecheck, lint, unit/component tests and build. M2 adds core/persistence integration; M3 adds fixture/decode/preview suites; M4 adds real export verification and cancellation; M5 adds image/title/caption parity; effects require a later authorized milestone. Run appropriate checks before commits/PRs and include commands/results or precise environment blockers.

Cross-browser qualification tests actual API configurations rather than inferring from user-agent. Skip only with an explicit reason and mark profile unqualified. Maintain tests for unsupported states in browsers without codecs. E2E flakiness is investigated; retries do not turn an unobserved failure into proof of correctness. CI logs and artifacts omit private media/paths.

## Documentation-only validation

For M0, check all required documents and ADRs exist, Markdown relative links resolve, Git whitespace checks pass, paths and status distinguish plans from implementations, and no app/framework/dependency files were introduced. Review contracts for contradictions between product scope, time mapping, persistence and export. Application tests are not applicable until a runtime is created.

## M3 executed coverage

Unit tests evaluate exact source mapping, boundaries, layers/geometry, PCM resampling/gain/fades/mute/clipping, clock conversion and generation ownership. The unit fake media port exercises only asynchronous ownership, not decoder fidelity. `tests/integration/rendering.test.ts` crosses real editor commands/history, serialized version-1 documents and render/audio plans; it runs with the ordinary Vitest gate.

Real Chrome tests use checked-in VP8/Opus, H.264 CFR/VFR and WAV originals. They verify decoded frame markers/colors, trim/move/gap/split/end selection, layering/transforms/crop/letterboxing, persisted output dimensions, latest-seek cancellation, missing-byte relink, editing during playback, pause/resume/stop/step, actual context suspension, resize, source-limit errors and retry. The isolated lab compares real decoded PCM, differing chunk sizes, mono/stereo/gain/mute/clipping and native OfflineAudioContext output; it instruments actual native decoder closes. Explicit stalled/failing test workers cover recovery only; normal playback uses the real application worker. Tests assert no authoritative document change during playback and no retained sources after project switching.

`scripts/benchmark-preview.mjs` measures normal UI import/seek/three repeated playback cycles with two real video/four audio sources, native cleanup and main-renderer GC heap samples. It records software presentation offset, held-frame excess and actual color-cut lag independently. `scripts/qualify-preview.mjs` reproduces the earlier isolated feasibility exercise and fixture recipe. Run no concurrent workloads during performance sampling; dev and built-artifact browser suites remain separate gates. Exact results and limits are in [STATUS](STATUS.md) and [media qualification](MILESTONE_3_MEDIA.md).

## Implemented M1 suites

`npm run test` covers state boundaries, normalization, actual empty workspace, all tool tabs, rename/escape, keyboard tab/resize behavior, preview settings, zoom and properties visibility. Playwright covers startup/no page errors, session reset on reload, pointer and keyboard resize, actual preview/zoom geometry, viewports 390/768/1024/1440, worker frame/pixel/cleanup validation, corrupt/oversized media, fixture generation/native playback, H.264 qualification and cancellation with real retry. The cancellation-only branch uses an explicitly stalled test worker; decode/encode/pixel suites use actual APIs. Run `npm run test:e2e:production` after build to exercise emitted worker/page assets, and `npm run test:e2e:headed` for visible-browser qualification. CI runs both dev and production suites.

M1 does not claim project persistence, timeline correctness, audio synchronization, full export validation, hardware acceleration or performance budgets are tested. Those suites await M2–M4 implementations.

## M2 executed coverage

Schema/time/core tests cover half-open intervals, source and trim bounds, mixed rational FPS, 119 repeated splits, atomic links, track flags/locks/removal, compatibility, overlap rollback, snap ties/zoom/validity, inverses, history caps, portable JSON and malicious/unknown manifests. A seeded LCG runs 12 × 80 randomized commands; successful transactions undergo undo/redo equivalence and failed transactions leave content/history unchanged. Autosave tests use delayed writes and failure injection to verify debounce, one-flight/newest-slot CAS chaining and explicit retry.

Real Chrome browser integration crosses imported VP8/WAV metadata, worker hashing, OPFS and actual IndexedDB transactions: editing, keyboard/numeric/pointer movement/trimming/cancel, cross-track drop, save/reload, project switching, manifest backup/restore, corrupt-current recovery, missing-media relink, Blob fallback, injected quota failure and two-tab conflict. Existing responsive and real codec-lab tests continue. Failure injection is labeled; ordinary media/storage journeys use real APIs. Run both dev and production suites. STATUS records results; remote CI is not claimed before publication.

## M3.1 import qualification

Run the complete suites on isolated ports when another checkout/session is active:

```sh
CLIPCRAFT_E2E_PORT=4373 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e -- --workers=2
npm run build
CLIPCRAFT_E2E_PORT=4374 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production -- --workers=2
```

`media-import.spec.ts` covers AAC/MP3 import/preview/seek/edit/reopen, exact AAC origin/frame markers, standalone/linked PCM onset, chunk/gain/mute/native cleanup, >10 MiB persistence/relink, explicit video-only, 4K/601-second seek, quota/partial-write/hash-failure cleanup, repeated cancel/interruption recovery, live-tab locks, no-OPFS fallback and legacy database migration. Incremental-hash integration compares against independent Node SHA-256 across chunk boundaries and rejects whole-file reads. Existing M2/M3 suites remain enabled.

Generate large owned fixtures using `scripts/generate-compatibility-fixtures.mjs`, then run `CLIPCRAFT_BASE_URL=http://127.0.0.1:4374 PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-large-import.mjs /tmp/clipcraft-large-fixtures/large-real.mp4 /tmp/clipcraft-large-fixtures/io-2gib.mp4`. This dedicated test needs adequate free disk/quota (~4 GiB transient reserve). It independently hashes the original with Node, audits worker reads with a hard one-MiB rejection threshold, verifies stored identities, reopens/seeks and samples Chrome aggregate RSS. It is deliberately separate from ordinary CI; the production browser suite still tests >10 MiB storage. Use `CLIPCRAFT_LARGE_REPORT` for another evidence path.

`CLIPCRAFT_BENCHMARK_COMPATIBILITY=1 CLIPCRAFT_HEADED=1 CLIPCRAFT_BASE_URL=http://127.0.0.1:4374 PLAYWRIGHT_CHANNEL=chrome node scripts/benchmark-preview.mjs` measures two video layers/four audio sources including AAC/MP3. It writes separate M3.1 screenshots/performance evidence, preserving M3 history. Native/physical device latency and universal camera/long-project/4K throughput remain unqualified.

`CLIPCRAFT_HEADED=1 CLIPCRAFT_BASE_URL=http://127.0.0.1:4374 PLAYWRIGHT_CHANNEL=chrome node scripts/benchmark-import-preview.mjs tests/fixtures/red-4k.mp4 tests/fixtures/long-601s.mp4 /tmp/clipcraft-large-fixtures/large-real.mp4` records actual one-source presentation throughput, including slow/held frames. `scripts/diagnose-import.mjs` accepts fixture paths and `CLIPCRAFT_DIAGNOSIS_OUTPUT` to reproduce container/configuration/sample evidence; it is an isolated lab exercise, not the production large-file path.

## M3.1 forward-playback regressions

`preview.spec.ts` verifies every moving-marker frame in the owned AAC/H.264 fixture with one actual native VideoDecoder across 90 forward requests, plus backward/distant seeks, two interleaved positions with two decoders, a >500-ms same-GOP skip retaining one decoder and a farther jump choosing a nearer keyframe. Pixels, iterator/sample/cache disposal and native closes are checked independently. An explicitly injected 80-ms video-request delay keeps real decoded video/audio and proves presentation recovers instead of forever chasing expired frames, with clock identity, bounded compositions, no underrun and Stop cleanup, including viewport resize while Play is buffering. A separate 1.2-second FIFO stall delays video and following requests while retaining real PCM/native decoding; bounded audio headroom must survive it and end with no live worker/source.

For sustained one-source measurement, set `CLIPCRAFT_PLAYBACK_SECONDS=65` and `CLIPCRAFT_PLAYBACK_REPORT=/tmp/clipcraft-playback-report.json` when running `scripts/benchmark-import-preview.mjs` with locally owned paths. The default remains three seconds. The report distinguishes natural/target completion from changed revision, pause or failure, retains last active decoder statistics after worker teardown, and records actual presentations/drops/held-frame excess/underruns. Keep private paths/names/raw reports outside Git. Run without concurrent test workloads; headless and headed results are separate environments and do not qualify physical device latency.

Vitest runs at most two concurrent jsdom environments on the qualified eight-GiB laptop. A full-suite randomized-command test exceeded its existing five-second deadline under default concurrency; worker limiting avoids resource oversubscription while preserving every seed, assertion and deadline. Unit and browser/performance workloads remain separate.

Playback retains at most five scheduled mixed-audio buffer nodes (distinct from the four active input clips). Completed nodes retire by their scheduled end time as well as onended; cancellation stops/disconnects all retained nodes. The repeated-play regression checks the new two-second/five-node contract and zero nodes after Stop/project switch.

The transient-stall regression uses two consecutive copies of the owned three-second AAC/H.264 clip, requiring continued refill and recovery through six seconds and exclusive-end black and last-frame blue pixels. An initial three-second full parallel run reached natural end with zero underruns but presented only 11 frames (below the retained >15 assertion) under headless load; extending the actual sequence adds a post-stall playback/refill phase rather than weakening that assertion or its deadline.


## M3.2 timing qualification

Keep the original AAC/PCM transient-stall assertion strictly <40 ms. A new finite synchronous Canvas-acquisition fault verifies expiry at the final draw boundary, rejection/closure, continued audio, natural end and actual last-frame pixels. `scripts/qualify-playback-timing.mjs` captures per-frame rAF/draw/audio timestamps, native post-draw offsets, P95, FIFO stall duration, resource counts and environment load for dev/production cohorts. It records results before returning a failing status for unsupported acceptance. No retry conceals an outlier. Canvas/worker instrumentation is test-only; production retains only a scalar expiry counter. Run actual media/performance separately from suites. [M3.2 results](MILESTONE_3_2_STATUS.md).

## M4 export verification

Install development-only FFmpeg/ffprobe and use pinned Node/npm. `export.spec.ts` performs actual import/export/download/playback for H.264/AAC, VP8/Opus, MP3, WAV, generated portrait and an actual encoded >10 MiB source. It checks 720p/1080p, trims/splits/gaps/geometry, video-only MP4, native quota failure, cancellation/retry and worker-crash recovery. The isolated reference worker composes representative frames and mixes PCM at different chunk boundaries from the exporter; independent FFmpeg decodes the downloaded output. Retain mean channel error ≤8/255, PCM mean absolute error <0.01 and duration/alignment within one frame. VP8's failing comparison is recorded, never bypassed with forced color overrides; the selected VP9 profile passes.

Run all dev/production suites without skips/retries. CI installs FFmpeg in addition to Playwright prerequisites. `CLIPCRAFT_FFMPEG`/`CLIPCRAFT_FFPROBE` support explicit development tools. Run performance separately: `CLIPCRAFT_BASE_URL=http://127.0.0.1:4574 CLIPCRAFT_HEADED=1 PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-export.mjs`. This owned sixty-second, two-video/four-audio workload measures each resolution, independent decoding, real worker/decoder/cache/writer counts, sampled process-tree RSS and acknowledged cancellation. Use `CLIPCRAFT_EXPORT_REPORT` for another evidence path.

Before implementation, reproduce real worker encoder configurations using the isolated dev page: `CLIPCRAFT_BASE_URL=http://127.0.0.1:4573 CLIPCRAFT_HEADED=1 node scripts/qualify-export-codecs.mjs`. Output directory/report paths are configurable; candidate availability/full decode is distinct from mixed-color and PCM parity. [Current results](MILESTONE_4_STATUS.md).

## M4.1 developer tooling gates

`make test-tooling` runs six Node tests for actual-script Make mappings, nonzero command failures, workspace/lock cache invalidation and failed-install markers, conservative cleanup/symlinks, real process-group signal forwarding and Docker/native version agreement. Run this signal test where its own child processes can be signaled; a process-restricted sandbox failure must be recorded and the unchanged assertion validated natively/in Docker. `make format-check` includes Compose YAML. CI retains complete native media suites and adds isolated Docker build/start/health/HMR/unit/production-validation/browser/shutdown checks.

`CLIPCRAFT_BASE_URL=<running-local-dev-url> node scripts/smoke-dev.mjs` opens a fresh owned browser context, verifies the empty editor, writes/imports/updates its own exclusive UUID-named temporary module, checks actual HMR and secure-context OPFS and removes only that module in finally. It never edits an existing app source file or imports private media.

`make docker-test-e2e` runs both full existing suites in the pinned Playwright Chromium/FFmpeg target, without retries/skips or modified media tolerances. Record exact browser/FFmpeg/OS and capability differences; container results do not qualify host GPU/physical audio. [M4.1 evidence](MILESTONE_4_1_STATUS.md), [native/Docker instructions](../development/SETUP.md).

## M5 static-content qualification

`tests/e2e/static-content.spec.ts` imports original owned PNG/JPEG bytes, verifies alpha and EXIF orientation, history/reopen/relink, title/caption edits and exact cue boundaries, explicit v1 migration saving and missing-font failure. Actual VP9/Opus landscape/portrait/square and qualified video-only H.264 outputs are independently decoded with FFmpeg. Keep mean-channel error ≤8/255. The separate loaded-font reference hardcodes known sequence-space text geometry and draws through a transparent bitmap boundary; direct opaque Canvas text has different native antialiasing. Nonempty glyph coverage must differ by <5%, with bounds within three pixels. No production layout import feeds that reference. Measurements wait for both actual frame and document revision.

Pure/integration tests cover v1 strict migration, text references/fonts/bounds, rational caption parsing/serialization, malformed input/overlap/atomic rollback, seeded reversible title/caption edits, group style history/locks and independent static/video layer limits. Existing CAS/quota/history/audio/codec/stall/cancellation tests remain active.

`CLIPCRAFT_BASE_URL=http://127.0.0.1:<isolated-port> PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-static.mjs` runs the real UI/worker pipeline with owned two-video/four-audio inputs, one image, title and twenty changing captions over sixty seconds. Set `CLIPCRAFT_FFMPEG`/`CLIPCRAFT_FFPROBE` if development tools are outside PATH. It records full preview timing/underruns/drops, warm seeks, actual 720p/1080p exports, independent output decode, sampled process RSS and ten reopen/seek/export/cancel/project-switch cycles with post-GC heap and native ownership diagnostics. Report native/container evidence separately; do not infer arbitrary-camera/4K/physical-display timing from this workload.

## M6 initial feasibility gate (failed)

[Status](MILESTONE_6_STATUS.md) records a fresh complete mandatory native/Docker baseline and the failed initial canonical CPU/worker throughput matrix. `apps/web/qualification/m6-cpu.test.ts` adds nine independent tests of the actual prototype: direct tent convolution including alpha/borders, identity/radius/geometry/resource rejection, analytical adjustment values and premultiplied blending. The isolated worker resolves original source pixels with MediaDecoder and canonical StaticVisuals, reuses scratch buffers and returns <=960-axis completed scenes. No production editor import uses it.

With an isolated native development server on 5273 and generated owned source videos outside Git, run `node scripts/qualify-m6-feasibility.mjs`. `CLIPCRAFT_BASE_URL`, `CLIPCRAFT_M6_MEDIA`, `CLIPCRAFT_M6_REPORT` and `CLIPCRAFT_M6_SAMPLES` select the server, source directory, output report and bounded sample count. The script preserves its report and exits nonzero on a failed gate; it never skips a failure. See status for the exact FFmpeg recipes/source hashes and commands.

Five warmups plus forty serial measurements per workload/profile measure the existing geometry with color, maximum tent blur, paired endpoints and four static overlays. Sources are decoded once and timestamps are fixed deliberately to isolate pixel capacity; repeated source transfer/decode, audio, encoder and playback costs are absent. The service-rate/drop-deficit calculation is analytical, not an observed playback drop rate. The heartbeat is event-loop delay, not a real editor interaction latency test. Deterministic frame digests and ownership/cache teardown are checked; whole-project frame timing, preview/export parity, full memory qualification, cancellation and ten lifecycle cycles remain blocked by the earlier throughput failure.

Only after an approved amendment passes its initial gate may the full original M6 native/Docker/browser/export/sixty-second performance and cleanup qualification proceed. Keep all original thresholds, deadlines, tests and source quality.

## M6 isolated WebGL2 qualification

The approved amendment is tested by `scripts/qualify-m6-webgl.mjs` and the isolated `m6-webgl-*` modules. One renderer feeds actual preview bitmap and VP9 encoder ingestion; shader/FBO/float-target support, independent <=1-channel CPU/analytical references, actual Canvas alpha upload, exact bitmap transfer, full canonical grids, crossfade/dissolve curves, radius-24 blur, repeated digests, context loss and owned resource release are exercised. Real files are independently decoded by FFmpeg at frames 0/4/8 with the unchanged <=8/255 mean-channel limit. See [current GPU status](MILESTONE_6_WEBGL_STATUS.md), native raw evidence and the Docker record.

Seven pure tests add geometry/allocation rejection and analytical reference checks without replacing any of the nine CPU or sixty-nine original tests. Hardware classification must be supported by actual renderer/driver metadata; unrecognized renderers remain unknown. The current SwiftShader study fails throughput, so full feature work and changing-media/audio/lifecycle qualification remain stopped. Keep CPU failure JSON unchanged. When no GPU cloud host is provided, default qualification uses installed headed desktop Chrome on the user’s system GPU. Explicit `CLIPCRAFT_M6_GPU_ENVIRONMENT=native` or `docker` preserves pinned headless Chromium for cloud/CI reproduction; browser/headed overrides remain available. Follow [local qualification](../development/M6_LOCAL_GPU_QUALIFICATION.md) and retain actual renderer/driver/results. User-system GPU qualification is pending and cannot be inferred from cloud results. Use the same source/quality/thresholds; a different backend needs approval.


## M6 accepted adaptive software qualification

The later owner-approved [adaptive contract](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md) explicitly permits approximate 540/360/240 short-edge preview grids while preserving original-resolution radius-24/30 FPS/5 or 8 Mbps export. `node scripts/qualify-m6-adaptive.mjs` runs one shared CPU/worker Canvas2D renderer in native or the existing Docker browser target; `CLIPCRAFT_M6_ADAPTIVE_ENVIRONMENT`, `CLIPCRAFT_M6_ADAPTIVE_REPORT` and `CLIPCRAFT_M6_ADAPTIVE_OUTPUT` select environment/report/output paths. It reuses `CLIPCRAFT_M6_MEDIA` and `CLIPCRAFT_BASE_URL` from earlier studies. Native cloud defaults to pinned headless Chromium; `user-system` explicitly selects headed installed Chrome. Keep media/output files outside Git and run performance without concurrent builds/tests.

Thirteen adaptive tests retain independent adjustment/premultiplied pair/scene references, exact original tent equivalence including opaque fast paths, geometry/range bounds and cooperative cancellation/port cleanup. Total is 98 in 19 files (original 69 +CPU 9 +GPU 7 +adaptive 13); tooling remains 6. Frozen candidates use five warmups/twenty samples in seven modes. Tier selection requires actual changing-media pair/all-layer cohorts, five warmups/thirty samples per mode, with no processed video cache. Full-grid encoder ingestion generates nine real VP9 frames per geometry and independent FFmpeg errors, with no realtime-export throughput claim. Preserve all candidate failures, no-skips exits, unchanged >28.5 FPS/<=50 ms preview ping, <=1 uncompressed/<=8 decoded errors and 48/96/128 MiB allocation limits.

[Current cloud results](MILESTONE_6_ADAPTIVE_STATUS.md) pass native but fail Docker changing-media capacity. Full feature/audio/sixty-second/lifecycle/device qualification remains pending; a [decode/render overlap amendment](MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) needs approval. Hardware-GPU diagnostics are a separate optional path and do not block this accepted software study. Earlier CPU/WebGL/owner hardware failures remain immutable evidence.


## M6 approved bounded overlap qualification

`node scripts/qualify-m6-overlap.mjs` uses the same owned fixtures and explicitly approximate preview grids with two bounded source workers and one shared CPU compositor/full export renderer. Set `CLIPCRAFT_M6_OVERLAP_ENVIRONMENT`, `CLIPCRAFT_M6_OVERLAP_REPORT`, `CLIPCRAFT_M6_OVERLAP_OUTPUT`; repeat twice natively and in Docker with separate report/output paths. Preserve every run/exit and candidate failure. Full-grid cases now enforce the unchanged <=50 ms target before and during real encoding; no realtime export FPS is asserted. Queue/cursor/bitmap/cache ownership is verified in each case, with <=16 MiB transfer/<=128 MiB combined inputs/<=64 MiB aggregate decoded-video cache in addition to 48/96 MiB renderer scratch.

Seven new FrameLane tests retain backpressure, exact requested frame, active-lease/stale/late/cancel/disposal ownership, allocation rejection and long forward queue bounds. Total: 105 in 20 files plus 6 tooling. Four actual lifecycle cohorts per matrix compare five changing/seek frames against serial native selection, cancel preview/full encoding and reprepare. Two native/two Docker matrices finish, but native 1 layered landscape 1080p fails >28.5 FPS; [results](MILESTONE_6_OVERLAP_STATUS.md) preserve that failure and the next proposed refinement. No original assertions are weakened or replaced. Full audio/sixty-second/drop/concurrent/application/device gates are still pending.


## Latest M6 source-raster gate

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Two native/two Docker initial matrices pass unchanged quality/frame/radius/resource/interaction thresholds; previous raw failures remain preserved. Current regression: 6 tooling, 111 unit/integration tests in 22 files, 84 development +84 production browser tests natively and in Docker. Full original M6 scope and subsequent changing-media/audio/long-session/application/performance validation remain required. Never automatically merge or begin M7.

## Current M6 application qualification

Full local implementation uses schema3 and one shared CPU renderer; historical
prototype counts/source hashes above retain their original scope. Latest native
units pass143 tests in28 files. Final full `make format-check check` and all Docker
Make targets remain required after the latest source changes; record actual counts.
The feature adds real editor workflows for migration, persistence/history, live
intent, transitions/handles, calibration cancellation, capability errors, resource
release and maximum-blur export cancellation. Four real-media export cases cover
720p/1080p portrait/landscape, full-grid preview parity, all transition kinds,
images/titles/captions, color/blur/fades, exact metadata and independent FFmpeg PCM.
Shared hash witnesses prove parity; separate scalar/analytical/convolution/media
references prove correctness. Do not call the shared witness an independent oracle.

Run `scripts/qualify-m6-application.mjs` against an owned dev server with
`CLIPCRAFT_BASE_URL`, `CLIPCRAFT_M6_WIDTH/HEIGHT` (1280×720,720×1280,1920×1080,1080×1920),
`CLIPCRAFT_M6_SOURCE_A/B` (owned distinct three-second HD originals) and a unique
`CLIPCRAFT_M6_APPLICATION_REPORT` outsideGit. Default runs actual sixty-second preview,
concurrent export/playback, two1800-frame full exports, ten open/play/seek/cancel/switch
cycles and independent FFmpeg output verification. Heavy software exports can take
more than twenty minutes per profile; retain the existing thirty-minute study deadline
and strict output/drop/freshness/responsiveness/cleanup assertions.
`CLIPCRAFT_M6_PREVIEW_ONLY=1` is explicitly a preliminary preview-only cohort.
`CLIPCRAFT_M6_TRANSITION_COHORT=1` replaces ordinary two-video layers with forty
45-frame alternating real-source clips and39 cut transitions with real handles;
image/title/changing captions and four original audio sources remain active.
It is a separate representative workload, not a substitute for full export/lifecycle.

Audit a completed full report with `node scripts/verify-m6-application-report.mjs PATH`.
It requires actual successful full outputs/cycles and checks resource/producer/consumer/
cache/port/decoder balances against the approved byte limits. It cannot validate an
incomplete/preliminary report. Record post-GC heap and aggregate RSS changes separately;
RSS includes shared pages and browser backing stores, not private native-memory proof.
Do not run unrelated builds/tests during measured performance cohorts. Keep native,
Docker, development/production and physical-device qualification distinct. Preserve all
previous raw misses. No physical phone/GPU/thermal/battery/universal support claim follows
from cloud software measurements. Current evidence: MILESTONE_6_APPLICATION_STATUS.md.

Later scoped resource reproduction uses `CLIPCRAFT_M6_LIFECYCLE_ONLY=1` without
`PREVIEW_ONLY`: ten actual cycles run, while long exports/concurrent preview remain
explicitly unrun. Audit it with `verify-m6-application-report.mjs PATH --lifecycle-only`;
that scope cannot satisfy the full application audit. Optional `CLIPCRAFT_M6_HEAP_SNAPSHOTS=1`
writes main-heap snapshots for cycles0/5/9 outsideGit after pause/GC. Their instrumentation
is diagnostic, not a throughput cohort or private/native/GPU measurement. The existing
landscape720p effect export now also checks pixel invariance under valid opaque IDs that
collided in delimiter-concatenated native cache keys; owned verified bindings are aliased
only in the fixture, original bindings/bytes and all output assertions remain intact.
