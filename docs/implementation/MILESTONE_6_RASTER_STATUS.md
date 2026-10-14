# M6 selected-grid source raster — repeated initial qualification

**Initial feasibility passes all four repetitions. Full M6 implementation may now continue under the owner's existing conditional approval.** This is measured software-cloud feasibility for the approved adaptive CPU architecture, not completion of M6 or a claim of universal browser/mobile support. All earlier CPU, WebGL, owner-device, adaptive and overlap failures remain preserved byte-for-byte.

Branch `feature/milestone-6-effects-transitions`, published HEAD `578ee5cb137e343cc78471e077d003af917f9fd6`, verified main `81fd34049fda6970ca49cdac505785ab4ff30388`. [PR #11](https://github.com/alfinjiji/clipcraft/pull/11) remains the existing qualification-only draft. Raster changes and evidence are local/uncommitted; no new push or CI result is claimed. Full-feature publication remains conditional on complete mandatory implementation/validation. Never merge automatically or start M7.

## Implemented approved refinement

[Approved proposal](MILESTONE_6_SOURCE_RASTER_PROPOSAL.md) adds a validated immutable optional preview axis to MediaDecoder. Existing callers retain 960; original purpose ignores preview sizing and preserves native pixels. Cache/cursor identity includes source, purpose and effective bound. Invalid bounds/dimensions fail before native allocation. This optional decoder API is the only production change during the isolated study; schema v2, editor effects UI and existing audio/history/persistence behavior remain intact.

The lab uses the same two bounded source workers, FrameLane ownership/generations/backpressure, shared CPU effect renderer and original-file/native decoding. Geometry computes source detail from crop/fit/scale at the disclosed preview grid. Rotation retains sampling density; capped detail is explicit. Matching-aspect selected preview sources are 427×240 /240×427, rather than oversized 960×540 intermediates. Zoom/crop select 854-axis detail; native smaller sources are never enlarged. Project grids, frame selection/PTS, transform opacity, effect values, blur derivation, export pixels/bitrate/FPS and resource thresholds are unchanged. No proxy video encoding, CSS filters, new dependency, mandatory GPU, service or upload.

## Repeat results and environment

Two native then two Docker matrices ran serially, without concurrent build/test/performance jobs. Each finishes twenty cases, four actual lifecycle cohorts and four source-reference cohorts. Each tests the retained 540/360/240 candidates and selects 240 short-edge only after both frozen and changing-media capacity qualify. Failed higher-tier candidates remain in raw reports. Five warmups, twenty frozen samples/mode and thirty changing samples/mode; seven frozen modes and changing blurred-pair/layered modes.

| Project | Native 1 pair / layered FPS | Native 2 pair / layered FPS | Docker 1 pair / layered FPS | Docker 2 pair / layered FPS |
| --- | ---: | ---: | ---: | ---: |
| 1280×720 | 51.74 /45.80 | 46.87 /47.58 | 42.95 /43.72 | 46.87 /49.12 |
| 720×1280 | 48.05 /46.89 | 46.68 /46.64 | 45.08 /48.39 | 51.91 /44.93 |
| 1920×1080 | 43.02 /41.77 | 49.18 /45.59 | 44.94 /44.77 | 47.17 /37.32 |
| 1080×1920 | 31.63 /36.80 | 42.82 /45.26 | 46.47 /46.31 | 50.62 /48.66 |

Unchanged necessary capacity is **>28.5 FPS**. All four matrices exit 0 with `PASS_RASTER_INITIAL_GATE`. Lowest cohort is native 1 portrait 1080p pair, 31.63 FPS /P95 47.1 ms: limited headroom, not a promise of strict audio-clock presentation or <5% actual playback drops.

AMD EPYC 9V74, five exposed logical CPUs, parent four-core quota; Chromium 156.0.8078.4 /Playwright 1.64.0, Node 24.13.1/npm 11.8.0. CDP reports ANGLE Vulkan/SwiftShader Device (Subzero), SwANGLE 5.0.0, software canvas/video decode/encode; no physical GPU. Docker browser limit 4 GiB RAM /1 GiB shm; its `max` child CPU quota remains subject to the ancestor. Native/Docker FFmpeg 7.1.5/5.1.9. No hardware/driver/browser support beyond these measurements is inferred.

## Independent references and sampling-order correction

Original MediaDecoder versus original with bound 427, and default preview versus explicit 960, have maximum pixel difference **0**. Independent native `VideoSampleSink` selects the same rational source frame as MediaDecoder, draws the native frame directly at the target size with independent orientation transforms, and retains **<=1 maximum-channel error**, exact alpha, cache-repeat and PTS assertions. Four source transforms per geometry (contain, rotation/cover, zoom, crop/cover) match this native-frame reference exactly. Same-grid serial/parallel comparisons cover five seek/changing frames plus three actual transformed layered compositions per lifecycle; every comparison has maximum difference **0**.

The first added diagnostic instead resized an already converted original RGB bitmap. It measured mean 1.072087/255 and maximum 148 at hard edges for the 427×240 sample. [Initial raw diagnostic](MILESTONE_6_RASTER_RGB_REFERENCE_INITIAL.json) is retained. Investigation identified different sampling operators: native YUV/frame sampling then RGB conversion differs from resizing after RGB conversion/clamping. The corrected independent oracle uses the actual native-frame operation order without calling MediaDecoder's resizing/cache implementation. No decoder sampling setting, effect tolerance, original export assertion or output quality was changed to resolve this diagnostic. All matrices retain RGB-after-conversion comparisons (mean 0–1.072087, maximum 0–148), so those spatial differences are disclosed rather than claimed identical. [Isolated corrected source reference](MILESTONE_6_RASTER_SOURCE_REFERENCE_NATIVE.json).

Full-grid analytical/CPU effect references retain maximum **<=1/255**, including unequal alpha/opacities, extreme color settings, tent radii and pair progress. Sixteen actual nine-frame/0.3-second VP9 video-only exports preserve original 720p/1080p portrait/landscape, maximum radius 24, 30 FPS, 5/8 Mbps and changing transition progress with frozen source positions. FFmpeg verifies dimensions/count/codec and frames 0/4/8; maximum mean decoded error **1.538995/255**, below unchanged <=8. Full changing-media/audio/PCM effects exports remain mandatory later.

## Resources and responsiveness

Qualified 240-tier scratch including static cache/row readback is 6.45–6.48 MiB (<=48); full-grid scratch peaks 95.9182 MiB (<=96) with little spare capacity. Additional source transfer reservation counts active/ready/in-flight ownership: **2.3456 MiB** (<=16), versus previous overlap 11.87. Combined prepared inputs/reservation **4.0192 MiB** (<=128), versus previous 16.71. Full original input clones peak 31.7505 MiB. Aggregate decoded-video cache peak for changing preview is **10.1642 MiB** (<=64), versus previous 51.42. These are explicit owned allocations, not whole-browser RAM.

Changing worker ping P95 is **8.0–10.3 ms**, full-grid pre-encode **6.6–24.6 ms**, during actual encoding **6.3–9.1 ms**, below unchanged 50. Preview cancellation acknowledges in 0.2–1.6 ms; full encoding cancellation 0.2–5.7 ms, completion 3.2–11.7 ms. Actual cancellation/reprepare, seeks, transformed sources and tracked ownership pass. Independently inspected all 64 release snapshots per matrix: source clones, serial clones, receiver lanes, producer transfers, decoder inputs/samples/cursors/cache bitmaps, renderer cache/ports and static/font counters release with matching counts and zero retained ownership. Queue peaks remain one ready/one flight. This does not establish a whole-browser long-session leak plateau.

Aggregate diagnostic Chrome RSS peaks **2716.03 /2738.44 MiB native**, **2660.71 /2706.25 MiB Docker**. References, base64/readbacks, multiple native decoders and serial comparison workers are included. No phone-memory/battery/thermal guarantee follows. Native materialization still costs several milliseconds and varies; smaller rasters do not claim lower-resolution codec decoding.

## Validation and reproduction

Before edits, full native and Docker browser regressions passed. After the optional production decoder change, `make format-check check` passes tooling **6**, unit/integration **111 in 22 files**, formatting/typecheck/lint/import boundaries/build, **84 development +84 production** browser tests. Docker `make docker-build-production DOCKER=/workspace/clipcraft-m6-docker` passes the same static/build/tooling/unit checks; current-source browser container passes **84 development +84 production** tests. Existing assertions/skips/retry policy are preserved. Added six source policy/geometry tests supplement prior 105 tests. Existing real-media/audio/PCM regressions are M4/M5 evidence, not effect-bearing M6 qualification.

Native: isolated Vite on 5273, then `CLIPCRAFT_M6_RASTER_ENVIRONMENT=native-cloud CLIPCRAFT_M6_RASTER_REPORT=/tmp/clipcraft-m6-raster-native-1.json CLIPCRAFT_M6_RASTER_OUTPUT=/tmp/clipcraft-m6-raster-native-exports-1 node scripts/qualify-m6-raster.mjs`; repeat with distinct `-2` outputs, preserving exit statuses. Retained `/tmp/clipcraft-m6-media` contains unchanged owned H.264 sources; PNG fixture is `tests/fixtures/overlay-alpha.png`.

Docker reuses pinned browser image `83217b68680b`, mounts current `packages/media-engine/src`, `apps/web/qualification` and raster runner read-only, owned media read-only and reports writable; starts its own loopback Vite. Source overrides are explicit, not an image-only qualification claim. Validation image `b7ddde3b0f4ab55c05516f07a1ef70d11e77d3cc629b51032f66a138e9421061` builds current source. Proxy/CA helpers stay outside Git; TLS, daemon/storage configuration and user volumes remain intact. [Full source/evidence/image provenance](MILESTONE_6_RASTER_PROVENANCE.json).

Raw matrices: [native 1](MILESTONE_6_RASTER_NATIVE_1.json), [native 2](MILESTONE_6_RASTER_NATIVE_2.json), [Docker 1](MILESTONE_6_RASTER_DOCKER_1.json), [Docker 2](MILESTONE_6_RASTER_DOCKER_2.json). Raw evidence JSON is intentional documentation; generated media/logs/build artifacts stay outside Git.

## Decision and remaining mandatory gates

The approved adaptive shared CPU/source-worker architecture is feasible for this initial measured software-cloud cohort. Proceed with complete original M6 schema v3, strict v1/v2 migration, exact transitions/fades, adjustments/four presets, accessible timeline/inspector, history/save/reopen and shared rendering integration. Preserve no-effect M4/M5 paths and audio.

Before completion or merge-ready publication, finish sixty-second changing-media/audio playback, strict <40 ms software A/V freshness/<5% actual drops/underruns, effect-bearing changing-media exports and independent PCM/parity, repeated application lifecycles/concurrent export, cancellation, performance/memory and all native/Docker/browser gates. Representative physical Android/iPhone/laptop/desktop qualification is required before support claims for those environments. Optional cloud export remains future scope requiring its own concrete design; no service/upload is authorized. A mandatory subsequent failure requires preserved evidence and an approved amendment before architecture/quality/scope changes. Never merge automatically or begin M7.


### Mixed source/project aspect supplement

After the timed matrices, native and Docker also pass original landscape 1080p video in a portrait 1080p project, and portrait source in a landscape project. Each exercises independent native source references, five seek/changing frame comparisons, zoom/crop-cover/rotation-opacity compositions, cancellation and reprepare. Inspected release counters match; comparisons retain <=1 limits. Capped crop detail is recorded rather than claimed full-quality preview. [Native raw supplement](MILESTONE_6_RASTER_MIXED_NATIVE.json) /[Docker raw supplement](MILESTONE_6_RASTER_MIXED_DOCKER.json). This correctness supplement is not a timed mixed-aspect playback capacity qualification. Reproduce by importing m6-raster-reference.ts /m6-raster-lifecycle.ts on the qualification page with the opposite-orientation owned fixture and output geometry; source/helper hashes are in provenance.
