# M6 adaptive software rendering — cloud findings

Latest approved follow-up: [bounded decode/render overlap](MILESTONE_6_OVERLAP_STATUS.md) finishes two native/two Docker matrices. Three pass, but one mandatory native capacity failure remains preserved; full M6 stays stopped. [Selected-grid source-raster refinement](MILESTONE_6_SOURCE_RASTER_PROPOSAL.md) is proposed for review, not implemented. This document's earlier measurements/contracts remain historical evidence.

**Initial gate fails overall. Full M6 remains stopped; PR #11 remains draft and not merge-ready.** The accepted adaptive-preview contract removes a mandatory hardware-GPU dependency for this isolated software study. Native qualification passes, but Docker fails two changing-media profiles. Neither result establishes universal device support. See [accepted contract](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md) and [proposed next amendment](MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md).

## Scope and environment

Work continues on `feature/milestone-6-effects-transitions`, from verified M5 main `81fd34049fda6970ca49cdac505785ab4ff30388`; published qualification commit remains `578ee5cb137e343cc78471e077d003af917f9fd6`, [draft PR #11](https://github.com/alfinjiji/clipcraft/pull/11). This adaptive study and owner hardware evidence are local, uncommitted changes. Production editor/packages, schema v2, audio, history/persistence, dependencies, Makefile, Dockerfile, CI and all existing assertions remain unchanged. No timeline/inspector effects are delivered.

Cloud CPU: AMD EPYC 9V74, five exposed logical CPUs, parent CPU quota `400000 100000` (four cores); Docker reports `max 100000` inside its child cgroup, which does not remove the ancestor quota. Host-reported RAM 33.29 GiB is not an application memory budget. Browser container is limited to 4 GiB with 1 GiB shared memory. Node 24.13.1/npm 11.8.0, Playwright 1.64.0, Chromium 156.0.8078.4, native/Docker FFmpeg 7.1.5/5.1.9. No physical GPU nodes; CDP reports ANGLE Vulkan/SwiftShader Device (Subzero), SwANGLE 5.0.0, software video decode/encode and rasterization. This renderer uses TypeScript CPU plus worker Canvas2D, with no WebGL requirement.

## Shared implementation and preserved attempts

`m6-adaptive-renderer.ts` is the single renderer for this study's preview bitmap presentation and full-grid direct encoder ingestion. It reuses canonical geometry, original effect order, premultiplied tent blur, frame/rational source mapping, existing MediaDecoder/StaticVisuals and actual WebCodecs/Mediabunny encoding. No CSS effect implementation, WASM, dependency, server or upload is introduced.

Preview candidates are explicitly approximate 540/360/240 short-edge grids. Project values never change; derived preview blur is nearest integer of radius × raster scale. Full exports always use original files, 720p/1080p dimensions, maximum radius 24, 30 FPS and 5/8 Mbps. At equal full-quality dimensions the same implementation is used; reduced-grid spatial pixels are not claimed to equal final export pixels. Same-grid analytical references validate the renderer, not complete application preview/export parity.

Four-entry byte-bounded processed static caches exclude videos; full export disables derived caches. Cooperative tent work yields through a disposable MessageChannel. A reusable 256-byte brightness/contrast lookup and opaque-alpha fast paths retain exact math, backed by independent adjustment references and bit-identical comparisons to the original independently tested tent implementation. Pair/scene blending uses one final alpha quantization: an early two-step blend produced maximum error 2, was corrected, and the <=1 assertion was retained. Tiny Canvas upload/readback probes compare against pixels after the actual Canvas alpha boundary, whose rounding is included in the transport tolerance.

Preserved studies, without relabeling failures:

1. [Original-size preview inputs](MILESTONE_6_ADAPTIVE_ORIGINAL_INPUTS.json): 240-tier frozen modes pass; changing 1080p fails at roughly 24–27 FPS. Full exports pass.
2. Existing bounded preview input adapters, before arithmetic fast paths: [native](MILESTONE_6_ADAPTIVE_SCALED_INPUTS_NATIVE.json), [Docker](MILESTONE_6_ADAPTIVE_SCALED_INPUTS_DOCKER.json). Changing 1080p profiles remain below capacity. [Stage profiling](MILESTONE_6_ADAPTIVE_STAGE_PROFILE.json) preserves diagnostic decode/effect timing.
3. Final optimized study: [native raw evidence](MILESTONE_6_ADAPTIVE_NATIVE.json), [Docker raw evidence](MILESTONE_6_ADAPTIVE_DOCKER.json). Both finish all twenty cases. Native exits 0; Docker exits 1. No passing rerun replaces a failed measurement. 540/360 fail frozen-mode capacity; only 240 passes all frozen modes.

Original CPU, SwiftShader WebGL2 and [owner Intel UHD 630](MILESTONE_6_LOCAL_GPU_STATUS.md) failures remain unchanged. The owner's NVIDIA device was present but was not the renderer used by Chrome; its driver/offload state is unknown. NVIDIA information is optional for that separate hardware investigation and does not block this accepted software study.

## Final changing-media measurements

Five warmups plus thirty measured frames **per mode**, with two actual changing video sources, two image layers, title and caption. Source frames 0–29 and 30–59 are selected at exact rational times from the four preserved H.264 fixtures. Static results may be cached; video results are not processed-frame caches. Sequential throughput includes decode, effects, bitmap transfer and presentation roundtrip. This is a one-second source segment, not a sixty-second playback/drop/audio qualification.

| Project grid | Native pair / layered FPS | Docker pair / layered FPS | Native P95 pair / layered ms | Docker P95 pair / layered ms |
| --- | ---: | ---: | ---: | ---: |
| 1280×720 | 33.31 / 34.26 | 33.84 / **18.77** | 36.1 / 34.3 | 36.3 / **85.4** |
| 720×1280 | 37.20 / 34.47 | 36.02 / 36.32 | 32.0 / 32.4 | 32.2 / 31.0 |
| 1920×1080 | 30.32 / 32.42 | 30.77 / 30.48 | 36.2 / 34.4 | 38.3 / 36.0 |
| 1080×1920 | 31.40 / 31.80 | **28.41 / 27.61** | 37.8 / 37.0 | 40.0 / 43.0 |

All these attempts use **427×240 / 240×427** approximate preview rasters. The unchanged capacity requirement is **>28.5 FPS**, so Docker Auto selects no qualified tier for 720p landscape or 1080p portrait. It selects 240 for the other two geometries. Native selects 240 for all four. A native pass cannot override Docker failures or promise steady real-time mobile playback.

Docker 720p layered mean decode stage is **33.91 ms**, effects **16.63 ms**, composition **1.87 ms**, roundtrip **53.28 ms**. Its pair cohort decode is 10.42 ms and effects 16.46 ms. This identifies a variable decode/request/bitmap stage, not proven codec-only time or a proven Docker defect. Docker 1080p portrait layered mean decode is **16.26 ms**, effects **17.32 ms**, composition **1.98 ms**, roundtrip **36.22 ms**; pair total is 35.20 ms. Serial decode plus effects has too little headroom. The 28.5 FPS capacity boundary is approximately 35.09 ms/frame. Native results near this boundary are encouraging, not a stability guarantee. No effects/resolution/radius/FPS/bitrate/threshold are reduced to pass.

## Correctness, export and resources

- Small worker probes cover ten adjustment/radius cases and ten crossfade/smooth-dissolve cases with unequal alpha/opacities; full-grid probes cover neutral/color/radius-24 blur. Independent CPU/analytical references retain maximum channel error **<=1/255**. Repeated frozen-frame digests match in every case.
- Eight actual VP9 video-only exports, four per environment, each contain nine frames/0.3 seconds at original dimensions and requested 30 FPS/5 or 8 Mbps. Both use all-layer blur and changing pair progress; source video positions are frozen. FFprobe metadata and independently FFmpeg-decoded frames 0/4/8 pass. Maximum decoded mean-channel error **1.538995/255**, versus unchanged <=8. This proves encoder ingestion/fidelity, not changing-media export, audio or full timeline parity.
- 240-tier renderer scratch including static cache is **6.42 MiB**, owned input clones **4.85 MiB**. Full 1080p scratch is **95.68 MiB**, owned inputs **31.75 MiB**, below 48/96/128 MiB gates. Full-grid scratch has limited headroom; native Canvas/decoder/static originals/encoder and diagnostic references are additional allocations.
- Every changing case closes 140/140 changing input clones, 72/72 output bitmaps, six/six prepared source clones, 122/122 decoder samples and two/two cooperative ports. Decoder cursors/inputs/caches, derived static caches and fonts return to zero on release. Other cases retain matching ownership counts. Pure kernel cancellation is tested; worker RPC cancellation, repeated application lifecycles and leak-free browser RSS are not yet qualified.
- Changing-preview worker ping P95: native **15.5–25.3 ms**, Docker **16.6–33.6 ms**, below unchanged 50 ms. Full-grid pre-encoding diagnostic ping reaches **62.7 ms** in Docker landscape 1080p, exceeding the original proposed 50 ms interaction budget. Full cases retain `responsivenessPass: null` because this cohort is not an export-interaction test; that does not mean the miss passes or the target is waived. Export responsiveness/cancellation during encoding still needs explicit qualification and cannot be claimed passed. This is an additional unresolved responsiveness warning at the failed overall gate.
- Sampled aggregate Chrome RSS peaks at **1556.51 MiB native /1578.13 MiB Docker**. These include references/readbacks/base64 instrumentation and shared-page double counting. The scratch ledger is not total browser RAM or a phone memory guarantee.

## Commands and validation

Use the pinned toolchain/browser environment documented in [local qualification](../development/M6_LOCAL_GPU_QUALIFICATION.md), generated owned media under `/tmp/clipcraft-m6-media`, and an isolated Vite server: `make dev DEV_ARGS='--port 5273 --strictPort'`.

Native: `CLIPCRAFT_M6_ADAPTIVE_ENVIRONMENT=native-cloud CLIPCRAFT_M6_ADAPTIVE_REPORT=/tmp/clipcraft-m6-adaptive-optimized-native.json node scripts/qualify-m6-adaptive.mjs`.

Docker: the same source in the pinned `browser-tests` target, fixtures mounted read-only, writable report/export directory, `CLIPCRAFT_M6_ADAPTIVE_ENVIRONMENT=docker-cloud`; the container starts its own loopback Vite service and preserves qualification exit 1. Exact inputs/browser/thresholds/raw timings/cleanup/encoder profiles are in the evidence JSON. Runtime proxy/CA helpers remain outside Git.

Native final `make format-check test-tooling typecheck lint test build` passes **6 tooling and 98 unit/integration tests in 19 files**, with no skips or weakened assertions. The 98 comprise original 69 +9 CPU +7 GPU +13 adaptive tests. Docker final `make docker-build-production DOCKER=/workspace/clipcraft-m6-docker` also passes **6 tooling and 98 unit/integration tests in 19 files**, typecheck/lint/import boundaries/build (validation image `21c8d219124e7608ecb579d369cfe0fc82f2f1b5e2af293345d26edc41baa811`). A browser-image tooling attempt failed because that target lacks Make; use the repository's production validation target, which installs Make, rather than weaken the tooling test. This does not affect rendering measurements.

Fresh M5 native/Docker baseline and published prototype CI retain original 84 development +84 production browser passes per environment and real-media audio/PCM coverage. Those suites were not rerun for these isolated lab-only additions, and do not qualify an effect-bearing production editor. Docker vfs initially exhausted the 32 GiB cloud disk before any qualification frames; removing only verified task-owned unused images/unused old build cache restored capacity. The final Docker matrix ran completely. No daemon configuration, user volumes, TLS verification or tests were changed.

[Source/image/report provenance](MILESTONE_6_ADAPTIVE_PROVENANCE.json) identifies the uncommitted measured source without claiming a new commit or CI result. Evidence SHA-256: native `a2bd686008fbf72cdd0e255c8f3e5bd425cdbce7b25f312fe7b78b3f180fe91d`; Docker `c06c319b532381b475d7762266a33799e07c2fa1182bbc899c1eef6ef5d3efaf`. Original CPU evidence remains `129bdd0f2695779f8affaac7842aeb9c8c6f40b6a27522be08529a0537e28acd`.

## Decision and remaining gates

Stop at the failed initial capacity gate. Review the [bounded decode/render overlap proposal](MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) before changing the worker architecture. No new rendering backend or lower preview tier is implemented after the failed gate.

Full schema v3/migrations, transitions/fades/presets, timeline/inspector/accessibility, undo/redo and save/reopen remain pending. After initial feasibility passes, complete sixty-second changing-media playback with audio and strict <40 ms synchronization/<5% drops, effect-bearing exports/PCM, concurrent preview/export, cancellation/cleanup/repeated lifecycle, complete mandatory native/Docker suites and representative physical Android/iPhone/laptop/desktop qualification. Cloud tests can verify software behavior; they cannot establish phone thermal/battery, touch interaction, physical audio/display timing, Safari/iOS codecs or universal GPU support. No automatic merge or M7.
