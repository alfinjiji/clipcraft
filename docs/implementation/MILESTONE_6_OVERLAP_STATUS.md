# M6 bounded decode/render overlap — repeated cloud qualification

**Full M6 remains stopped.** Three complete matrices pass, but native run 1 fails changing-media 1080p landscape layered capacity. Retaining that failure means the required repeated qualification has not passed overall. No threshold, preview tier, layer count, effect math, export resolution, bitrate or assertion was weakened. See [approved experiment](MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) and [proposed source-raster refinement](MILESTONE_6_SOURCE_RASTER_PROPOSAL.md).

Branch remains `feature/milestone-6-effects-transitions`; latest remote main is still M5 merge `81fd34049fda6970ca49cdac505785ab4ff30388`. Published HEAD remains `578ee5cb137e343cc78471e077d003af917f9fd6`, [draft PR #11](https://github.com/alfinjiji/clipcraft/pull/11). Adaptive and overlap changes/evidence are local and uncommitted. There is no new push, PR or CI result. Production editor/packages, schema v2, audio, persistence/history, dependency declarations/lockfile, Make/Docker/CI and original assertions are unchanged. M6 schema/transitions/fades/presets/inspector/timeline features are not delivered.

## Implemented isolated experiment

- Two preview source workers reuse the actual MediaDecoder, original files/native codecs and exact rational frame requests. The existing decoder already resumes native cursors; this experiment adds overlap between delivery of the next source frame and current CPU effects. Full export retains original decoding and the same CPU renderer.
- FrameLane enforces one ready and one in-flight request per source, one active consumer, explicit ownership/leases, backpressure, generation invalidation, stale rejection, source-frame identity and bounded reservations. Native requests may finish before cancellation cleanup; their late bitmaps are closed, never presented as replacement frames.
- Source-worker-only diagnostic wrappers measure actual Mediabunny packet lookup, iterator wait, sample draw/resize and bitmap cloning. They never patch the production editor's decoder/worker runtime. Parent receipt measures message-delivery delay separately; wall time is not isolated CPU/driver time.
- The shared AdaptiveCpu adds an explicitly selected responsive scheduling option: readback/color/pair operations work in 32-row slices, reuse the same effect functions/lookup and exact tent workspace, and yield through its existing MessageChannel. Preview and full export select this same option. The earlier prototype's default operation remains available; original raw reports are historical measurements of that earlier source, with their hashes preserved.
- Rendering and native decodes remain off the UI thread. No new dependency, proxy encoding, CSS renderer, GPU requirement, paid service or upload is introduced.

Seven new queue/ownership/cancellation tests supplement the preserved 98 tests. Actual worker lifecycle checks compare five changing/seek frames `[0,1,14,2,29]` against the exact serial renderer using the same native source selection, cancel preview while a request is active, cancel full-grid encoding after operation progress starts, dispose and reprepare the same compositor worker. All sixteen lifecycle cohorts pass, and all eighty serial/parallel pixel comparisons have maximum difference **0**. Preview cancellation acknowledgement is **0.2–1.4 ms**, export acknowledgement **0.2–9.5 ms**, export cancellation completion **3.4–16.4 ms**. These are isolated laboratory lifecycles, not full application's repeated open/play/audio/seek/export qualification.

## Environment and repeat policy

Same software cloud host: AMD EPYC 9V74, five exposed logical CPUs, parent four-core quota, Chromium 156.0.8078.4 /Playwright 1.64.0, Node 24.13.1/npm 11.8.0. CDP reports ANGLE Vulkan/SwiftShader Device (Subzero), SwANGLE 5.0.0, software decode/encode/rasterization; no physical GPU is attached. Docker child quota reports `max` but remains subject to its ancestor; browser container has 4 GiB RAM and 1 GiB shared memory. Native/Docker FFmpeg 7.1.5/5.1.9.

Two native matrices then two Docker matrices run serially, without concurrent builds/tests/performance jobs. Each finishes twenty cases: twelve frozen tier candidates, four changing-media cases and four full-grid exports; it also finishes four lifecycle cohorts. Preserve all outcomes; a later/faster pass does not replace a failed run. Candidate tiers remain 540/360/240 short edge; 540/360 frozen capacity fails. All reported changing cases use **427×240 /240×427** approximate preview, unchanged project radius/values and derived spatial preview radius. This is not full-canonical realtime capacity or universal device support.

| Project | Native 1 pair / layered FPS | Native 2 pair / layered FPS | Docker 1 pair / layered FPS | Docker 2 pair / layered FPS |
| --- | ---: | ---: | ---: | ---: |
| 1280×720 | 36.18 /29.96 | 41.96 /41.40 | 46.25 /45.19 | 44.48 /45.96 |
| 720×1280 | 43.32 /43.23 | 43.74 /42.72 | 40.91 /43.62 | 46.00 /45.91 |
| 1920×1080 | 32.51 /**21.55** | 41.89 /40.74 | 38.32 /36.78 | 44.51 /40.24 |
| 1080×1920 | 45.24 /44.39 | 42.00 /42.25 | 40.43 /38.30 | 34.22 /33.80 |

Unchanged necessary capacity: **>28.5 FPS**. Native 1 layered landscape 1080p P95 is **83.4 ms**; native 2 is **36.7 ms**. Native 1 layered landscape 720p is also close to the boundary, P95 **50.4 ms**. Native 2 and both Docker matrices pass their initial gates, but native 1 exits 1 with `FAIL_OVERLAP_INITIAL_GATE`. Full M6 cannot be declared feasible from three passing repetitions while preserving this required miss.

## Measured remaining bottleneck

Native 1's failed 1080p layered scene has mean **17.83 ms** waiting for decoded inputs, **23.32 ms** effects, **4.16 ms** composition and **46.40 ms** total roundtrip. In native 2 the same scene has **0.17 /20.94 /2.45 /24.54 ms** respectively. Overlap can hide delivery cost, but did not do so consistently in the slower run.

Source-worker profiles across that changing case, including warmups and both modes:

| Native run / source | Packet lookup ms | Iterator wait ms | Sample draw/resize ms | Bitmap clone ms | Delivery delay ms | Decoder call ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 / A | 0.04 | 0.58 | **17.95** | 0.27 | 3.55 | 21.18 |
| 1 / B | 0.03 | 2.18 | **21.15** | 0.07 | 4.38 | 25.45 |
| 2 / A | 0.07 | 0.72 | **9.58** | 0.32 | 4.64 | 12.66 |
| 2 / B | 0.04 | 2.77 | **10.14** | 0.05 | 4.49 | 15.15 |

Sample draw includes actual native image materialization/color conversion, scaling and any synchronous wait inside the browser. Measurements locate the costly boundary; they do not prove a particular CPU, GPU, driver, garbage collector or container defect. No trace establishes the cause of run-to-run variability. The decoder currently creates **960×540 /540×960** preview bitmaps before the compositor reduces them to the selected 427×240 /240×427 grid. A source-adapter refinement could avoid intermediate oversizing/double resampling, but is not implemented or promised to pass.

## Correctness, encoder ingestion and resources

- Independent small/full-grid analytical and CPU references retain maximum error **<=1/255**, unequal alpha/opacities and exact curve/radius boundaries. Repeated frozen-frame digests match in every case. Same-grid serial/parallel changing frames match exactly.
- Sixteen actual nine-frame/0.3-second VP9 video-only exports pass metadata and independent FFmpeg frames 0/4/8. They preserve original 720p/1080p dimensions, radius 24, 30 FPS and 5/8 Mbps, with changing pair progress and frozen source positions. Maximum mean decoded error **1.538995/255**, below unchanged <=8. Changing-media/audio/PCM exports remain pending.
- Preview renderer scratch including static cache and one bounded row readback is **6.48 MiB** maximum, below 48. Full landscape 1080p is **95.9182 MiB**, portrait **95.7900 MiB**, below 96 with little spare capacity. Nominal raster/readback/buffer accounting is not total native/browser RAM.
- Conservative extra source-transfer reservation counts active/ready/in-flight RGBA ownership: **11.87 MiB**, below 16. Combined prepared inputs/reservation **16.71 MiB**, below 128. Full-grid original input clones **31.75 MiB**. Combined native decoded-video cache peak accounting is **51.42 MiB** for changing preview, below the preserved 64 MiB limit; other original static/PCM/native allocations are separate.
- Source worker produced bitmaps equal transferred +producer-closed; transferred counts equal receiver-owned lane openings; all lane openings close. Ready/flight/active/owned-byte counters return to zero, peak queue counts remain one/one, and decoder samples/caches/cursors/inputs dispose with matching counts. Renderer/cache/ports and static/font counters close. This is tracked ownership, not whole-browser leak proof.
- Changing worker ping P95 is **8.4–11.4 ms**. Full-grid pre-encode P95 is **6.1–27.2 ms**; during actual encoding **6.4–9.5 ms**, below unchanged 50 ms. The prior adaptive 62.7 ms diagnostic miss stays preserved; sliced/yielding operations improve this measured boundary without changing pixels.
- Aggregate diagnostic Chrome RSS peaks: native 1/2 **2466.68 /2349.73 MiB**, Docker 1/2 **2436.41 /2396.70 MiB**. These include independent oracles/readbacks/base64, a second serial compositor in lifecycle comparisons, native codecs/worker/font resources and shared-page double counting. No low-phone-memory guarantee or leak-free plateau is established; production memory/long-session qualification remains required.

## Commands, provenance and validation

Native: run an isolated `make dev DEV_ARGS='--port 5273 --strictPort'`, then `CLIPCRAFT_M6_OVERLAP_ENVIRONMENT=native-cloud CLIPCRAFT_M6_OVERLAP_REPORT=/tmp/clipcraft-m6-overlap-native-1.json CLIPCRAFT_M6_OVERLAP_OUTPUT=/tmp/clipcraft-m6-overlap-native-exports-1 node scripts/qualify-m6-overlap.mjs`. Repeat once with separate `-2` report/output paths, preserving exit statuses. Fixtures are the unchanged four owned H.264 sources plus `tests/fixtures/overlay-alpha.png`; media and encoded outputs stay outside Git.

Docker runs the same source through the existing browser-tests service with read-only fixture and qualification-source/script mounts, writable reports and its own isolated loopback Vite service. The retained browser image supplies pinned dependencies/Chromium; current source mounts explicitly override its earlier lab snapshot. No application or Docker configuration change is hidden. Browser image `83217b68680b` and production validation image `12a03e5bcd407daf422040a7f7f95febdbbf647882d06adbb45acab060828ccf`; full image/source/evidence hashes belong in [provenance](MILESTONE_6_OVERLAP_PROVENANCE.json). Proxy/CA/container helpers are outside Git. Verified task-owned unused images/old cache were cleaned to keep the vfs cloud disk usable; user volumes, daemon configuration and TLS verification were preserved.

Native final `make format-check test-tooling typecheck lint test build` and Docker `make docker-build-production DOCKER=/workspace/clipcraft-m6-docker` pass **6 tooling tests and 105 unit/integration tests in 20 files**, formatting/typecheck/lint/import boundaries/build. The 105 are original 69 +CPU 9 +GPU 7 +adaptive 13 +lane 7. No original assertion was changed or skipped. The previously verified M5 baseline retains native/Docker 84 development +84 production browser passes and audio/PCM export coverage; those full application suites were not rerun for isolated lab additions or claimed as effect-bearing M6 validation.

Raw repeated matrices: [native 1](MILESTONE_6_OVERLAP_NATIVE_1.json), [native 2](MILESTONE_6_OVERLAP_NATIVE_2.json), [Docker 1](MILESTONE_6_OVERLAP_DOCKER_1.json), [Docker 2](MILESTONE_6_OVERLAP_DOCKER_2.json). All preceding CPU/GPU/owner/adaptive raw reports remain byte-identical.

## Decision and next gate

Stop full implementation at the preserved native repeat failure. [Selected-grid source-raster proposal](MILESTONE_6_SOURCE_RASTER_PROPOSAL.md) needs review before the next amendment. It retains browser-first/shared CPU effects and full original export, proposes avoiding an oversized intermediate source raster, and introduces no cloud rendering service/proxy encoding/quality reduction. Native materialization might still dominate; another pass is not guaranteed.

After initial qualification truly passes, complete original M6 schema/editing/UI/history/persistence scope, sixty-second changing-media/audio playback, strict <40 ms A/V freshness/<5% drops, audio/PCM export, concurrent preview/export, repeated full application lifecycles, native/Docker/browser gates and representative physical devices. Optional cloud export is a future direction requiring a concrete approved service design; it is not implemented here. Never automatically merge or begin M7.
