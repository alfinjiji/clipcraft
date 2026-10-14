# M6 WebGL2 feasibility — software-GPU throughput failure

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Status: **full M6 implementation remains stopped at its mandatory feasibility gate**. The owner approved the revised WebGL2 architecture, conditional on correctness, resources and performance. The isolated prototype works through shared preview/encoder paths but cannot meet throughput on this executor's software GPU. Native and Docker evidence are recorded below; the owner subsequently authorized committing/pushing the isolated prototype/evidence and creating a **draft qualification PR** while hardware measurements are pending. This does not authorize full implementation or merge-ready publication. Branch remains `feature/milestone-6-effects-transitions`, verified base `81fd34049fda6970ca49cdac505785ab4ff30388`; [PR scope](MILESTONE_6_PR.md).

The previous complete main baseline and [CPU failure evidence](MILESTONE_6_FEASIBILITY.json) are preserved. CPU evidence SHA-256 remains `129bdd0f2695779f8affaac7842aeb9c8c6f40b6a27522be08529a0537e28acd`. [CPU-stage status](MILESTONE_6_STATUS.md) retains its original figures. This report supersedes its next-action gate, not its measurements.

Subsequent owner desktop evidence: [Ubuntu Intel UHD 630 study](MILESTONE_6_LOCAL_GPU_STATUS.md) also fails throughput in all four profiles, despite actual hardware acceleration and passed correctness/export/resource/cleanup checks. NVIDIA GTX 1050 3 GB Max-Q is present but was not used by Chrome or the workers. That GPU's driver/offload investigation remains optional. The owner later accepted [adaptive software preview and full-quality export](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md); [cloud results](MILESTONE_6_ADAPTIVE_STATUS.md) pass native but fail Docker changing-media capacity. Full implementation stays stopped; review the proposed bounded decode/render overlap before another amendment. Hardware evidence is not a prerequisite for the accepted software study.

## Isolated implementation and capability evidence

`apps/web/qualification/m6-webgl-renderer.ts` defines **one CanonicalWebGL implementation** used for both actual owned preview bitmaps and direct encoder ingestion of its WebGL OffscreenCanvas. No CSS filter, alternate export algorithm, downsampled effects grid, smaller radius or changed FPS is used. No new dependency or service is added. Production editor/package code, schema v2, M4/M5 export/audio, persistence/history and original tests are unchanged.

Five shader programs perform encoded-sRGB brightness/contrast/saturation, four FP32 box passes with explicit halos for the exact separable tent, endpoint quantization, premultiplied opacity/source-over, linear crossfade and smooth dissolve. Radius 24 stays 24 sequence pixels. Two FP32 ping-pong targets are reused across layers; one RGBA8 saved endpoint and the default framebuffer avoid a separate full scene texture. Existing shared geometry and verified StaticVisuals rasterize original video/image/title/caption content. This is pixel-backend qualification only: schema v3, timeline semantics/commands, clip fades, fade-to-black, presets and the editing UI are not implemented.

The worker requires actual WebGL2, OffscreenCanvas and `EXT_color_buffer_float`, verifies shader compile/link and all framebuffer completeness, checks GL errors, fences actual completion and supports owned bitmap creation. It probes the active unmasked worker renderer and browser driver metadata separately; API existence alone is not success.

Active native renderer: **ANGLE, Vulkan 1.3.0, SwiftShader Device (Subzero), SwANGLE driver 5.0.0**, Google vendor/device IDs 65535. Worker reports WebGL 2.0/OpenGL ES 3.0 and maximum texture size 8192. This is **software acceleration**, not a physical GPU. CDP flags also report software/disabled hardware features despite the successfully exercised worker API. `/dev/dri` and NVIDIA device nodes are absent. Native CPU is AMD EPYC 9V74, five visible logical CPUs/four-CPU cgroup quota; headless Chromium **156.0.8078.4**, Playwright **1.64.0**, Node **24.13.1**, npm **11.8.0**. Native FFmpeg **7.1.5** independently decodes exports.

## Correctness and actual export checks

Each profile exercises **20 independent small-grid references** (neutral/manual/extreme color, blur radii 1/2/3/12/23/24, crossfade/dissolve at progress 0/.25/.5/.75/1 with unequal endpoint opacity), actual Canvas alpha upload, exact bitmap transfer, and three full canonical-grid neutral/color/max-blur comparisons against independent CPU/analytical references. The CPU tent oracle previously passed direct two-dimensional convolution references. Maximum observed uncompressed channel difference is **1/255**; bitmap transfer is byte-exact. New maximum-error checks are 1; the original decoded-output mean <=8/255 threshold is unchanged.

The same renderer instance feeds preview and the actual Mediabunny/WebCodecs VP9 encoder through its WebGL OffscreenCanvas. Each geometry emits **nine real video-only frames at 30 FPS (0.3 seconds)**, varying the blend progress while original source positions remain fixed. Existing `validateExport` checks actual tracks/timestamps/duration/first/last decode; independent FFmpeg/ffprobe checks dimensions/count and frames 0/4/8. This is encoder-ingestion/color qualification, not the full effect-bearing editing/audio/export qualification.

Native maximum decoded mean-channel error is **1.79165/255**, below <=8. All four native files have the requested original 720p/1080p landscape/portrait dimensions and nine actual VP9 frames. No source conversion, image replacement or codec fallback is used. Audio is intentionally absent in this isolated checkpoint; no M6 PCM/synchronization claim is made.

## Native throughput and latency

[Native raw timings, capability, reference, export and cleanup evidence](MILESTONE_6_WEBGL_NATIVE.json). Five warmups then **20 measured serial frames per mode**, seven modes, four canonical profiles: **560 measured frames**, plus warmups/determinism/export/reference work. All input videos are original-resolution owned FFmpeg testsrc2 H.264; PNG/title/caption content is real shared static rendering. Two cached source times give the backend a favorable initial capacity test. The timed loop excludes repeated source decoding, audio and concurrent export.

| Native canonical profile | Color median / FPS | Maximum-blur video median / FPS | Blurred pair median / FPS | Blurred pair P95 |
| --- | --- | --- | --- | --- |
| 1280×720 | 108.9 ms / 8.98 | 596.7 ms / 1.63 | 1011.8 ms / 1.00 | 1074.4 ms |
| 720×1280 | 117.2 ms / 8.38 | 568.8 ms / 1.76 | 1055.2 ms / 0.93 | 1184.7 ms |
| 1920×1080 | 293.4 ms / 3.39 | 1370.9 ms / 0.72 | 2662.5 ms / 0.37 | 3027.3 ms |
| 1080×1920 | 282.2 ms / 3.51 | 1413.4 ms / 0.69 | 2515.0 ms / 0.40 | 2815.9 ms |

Crossfade/dissolve without blur sustain **6.62–8.94 FPS at 720p** and **3.32–3.86 FPS at 1080p**. All-layer max-blur diagnostics sustain **0.33 FPS at 720p / 0.14–0.15 FPS at 1080p**. Static layers are recomputed in that diagnostic; a bounded static-effect cache could improve it but does not remove the separately measured changing-video pair cost. The other modes include the four neutral static overlays and both video contributions. The neutral GPU diagnostic also processes canonical layers; existing no-effect projects continue on the unchanged Canvas path and are not forced through this slow GPU path.

At landscape 1080p, blurred-pair submission median is **51.1 ms** while completed GPU work is **2647.2 ms**. Waiting for software GPU execution dominates; worker isolation and additional lookahead cannot repair this service-rate deficit. Worker ping P95 is **6.1–9.3 ms** across native profiles; UI heartbeat and raw timings are recorded separately. Ping/heartbeat are responsiveness diagnostics, not real editor interaction P95 or software A/V presentation offsets.

**Native outcome: FAIL_INITIAL_GATE (exit 1), throughput fails all four profiles.** The threshold remains >28.5 FPS for a necessary <5% sustained-drop capacity budget at 30 FPS. These service rates are not actual playback-drop counts. The strict existing <40 ms presentation check is unchanged; stale frames must not be presented or audio slowed to disguise a failure.

## Resource accounting and cleanup

Nominal scratch is **40.15 MiB at 720p / 89.23 MiB at 1080p**, including both padded RGBA32F textures, saved endpoint, default framebuffer and shared canonical geometry Canvas; target remains <=96 MiB. Combined owned source clones plus the canonical upload texture are **17.69/39.66 MiB**, below <=128 MiB. Final preview bitmap axis remains <=960 and is produced after the full canonical effects scene. Explicit GPU targets/source copies are counted; driver backing stores/implicit copies and encoder queues remain additional.

Each native profile closes **177/177 presentation bitmaps**, **6/6 source clones**, **4/4 textures**, **3/3 framebuffers**, **5/5 programs**, **6/6 shaders** and **189/189 completion syncs**. Decoder inputs/samples/cache bitmaps/cursors and static caches/font faces return to zero. Deliberate context loss is detected, subsequent rendering is rejected visibly, and resources are disposed rather than emitting substituted pixels. Independent probe contexts also release all tracked objects. Pair-scene repeat digests match within each profile.

Native sampled aggregate Chrome RSS peaks at **1089.39 MiB**, including CPU oracle/readback/encoder qualification instrumentation and shared-page double counting. Sampling interval is 250 ms; this is not a continuous peak, private/native/GPU attribution, production RAM promise or native/GPU leak proof. Node and FFmpeg memory are excluded. Qualification oracle/readback allocations are separate from the production renderer's nominal scratch ledger and explicitly disclosed. Ten full open/play/seek/export/cancel/switch cycles and concurrent preview/export memory qualification remain blocked by the failed initial gate.

## Docker and validation

Docker runs the same source/worker/class in the pinned browser target, with owned sources mounted read-only and report/encoded-output storage in a separate task directory. It uses the existing proxy CA build-secret mechanism with TLS verification intact; tracked Dockerfile/Makefile/Compose/dependency files remain unchanged. Profiles are measured after native completion, not concurrently.

The first Docker startup failed because the executor's 32 GiB writable overlay was full. No Docker shader gate ran in that attempt. Six unused, untagged M6 image IDs were verified against the prior build logs and removed; unused build cache older than two hours was pruned. Tagged current/PR10 images, project files, original media, browser storage, Docker volumes and CPU evidence were preserved. This recovered about 12 GiB. The first cache-prune command also needed the existing writable Buildx selector; the supported external wrapper supplied it. Startup failure and cleanup logs remain outside Git. This is an environment prerequisite correction, not a skipped media gate.

[Docker raw timings, capability, reference, export and cleanup evidence](MILESTONE_6_WEBGL_DOCKER.json). The same headless Chromium/SwiftShader renderer runs with a four-GiB browser-container memory limit and FFmpeg 5.1.9. Five warmups and twenty measured frames per mode/profile give another 560 measured frames. All four profiles fail the throughput gate; the runner exits 1 with **FAIL_INITIAL_GATE**. No other initial-gate failure is recorded.

| Docker canonical profile | Color median / FPS | Maximum-blur video median / FPS | Blurred pair median / FPS | Blurred pair P95 |
| --- | --- | --- | --- | --- |
| 1280×720 | 111.3 ms / 8.07 | 663.7 ms / 1.52 | 1113.0 ms / 0.92 | 1181.2 ms |
| 720×1280 | 110.7 ms / 8.94 | 597.6 ms / 1.65 | 1045.5 ms / 0.96 | 1100.7 ms |
| 1920×1080 | 269.7 ms / 3.67 | 1349.1 ms / 0.74 | 2493.9 ms / 0.40 | 2668.1 ms |
| 1080×1920 | 248.4 ms / 4.01 | 1295.0 ms / 0.78 | 2393.1 ms / 0.42 | 2742.1 ms |

Docker passes all independent pixel/alpha/transfer/full-grid references, repeat digests, tracked disposal and injected context-loss checks. Each profile closes the same 177/177 output bitmaps, 6/6 source clones and GL object counts reported above. Scratch/input ledgers are identical to native. Worker ping P95 is **5.9–9.6 ms**; sampled aggregate Chrome RSS peaks at **1053.89 MiB**, with the same attribution limitations. Four actual nine-frame VP9 exports pass independent decoding; errors match native, maximum **1.79165/255**. Across both environments this study records 1120 measured frames, eight real exports (72 encoded frames) and 24 independently decoded reference frames. It does not qualify audio, changing-source playback or full editing lifecycle.

Final prototype validation passes natively with `make format-check test-tooling typecheck lint test build`: **6 tooling tests and 85 unit/integration tests in 18 files**, plus formatting, strict typecheck, lint/import boundaries and production build. `COMPOSE_PROJECT_NAME=clipcraft-m6-webgl make docker-build-production DOCKER=/workspace/clipcraft-m6-docker` passes the same six tooling/85 unit tests, typecheck, lint/format/boundaries and build in Docker. The external wrapper preserves proxy CA trust; it is a current-host setup helper, not a tracked dependency. The 85 tests comprise the original 69, nine CPU and seven WebGL prototype tests. Original assertions are unchanged.

The previously completed fresh main baseline remains **84 development +84 production browser tests in each environment**, real-media/audio exports and Docker startup/health/HMR/OPFS/shutdown checks. Those full baseline suites preceded the prototypes; they are not new M6 effect-bearing application qualification. Logs and actual encoded media remain outside Git under `/tmp/clipcraft-m6-*`; the two documentation JSON files preserve complete measurements. No generated build/encoded artifacts are proposed for commit.

## Reproduction and next action

Use the owned source recipes in [CPU-stage status](MILESTONE_6_STATUS.md). With an isolated development server:

```sh
make dev DEV_ARGS='--port 5273 --strictPort'
# Separate terminal; expected nonzero exit on this measured software renderer.
CLIPCRAFT_M6_GPU_ENVIRONMENT=native CLIPCRAFT_BASE_URL=http://127.0.0.1:5273 node scripts/qualify-m6-webgl.mjs
```

Selectors: `CLIPCRAFT_M6_MEDIA`, `CLIPCRAFT_M6_GPU_REPORT`, `CLIPCRAFT_M6_GPU_OUTPUT`, `CLIPCRAFT_M6_GPU_SAMPLES` (bounded 10–120), `CLIPCRAFT_M6_GPU_ENVIRONMENT`, optional `PLAYWRIGHT_CHANNEL=chrome` / `CLIPCRAFT_HEADED=1` on a display-equipped host, and development-only FFmpeg/ffprobe selectors. Encoded files/video fixtures/logs stay outside Git; documentation JSON intentionally preserves raw measurements. The runner reports the actual active renderer/driver and does not force a software or alternative renderer to fabricate success.

The owner subsequently authorized **headed desktop Chrome using the user’s system GPU as the default when no GPU cloud host is provided**. The runner now defaults to `user-system`, installed Chrome and headed mode; explicit `native`/`docker` selects the existing pinned headless browser unless overridden. See [local qualification instructions](../development/M6_LOCAL_GPU_QUALIFICATION.md). No local desktop hardware result is recorded yet. Recommended next step: qualify the **same approved shared WebGL2 backend** on that user desktop or an accessible supplied GPU cloud host before implementing the full M6 feature set. Keep resolution/radius/effects, <=96/128 MiB targets, pixel/PCM thresholds and timing/drop limits unchanged. API support on SwiftShader does not qualify software GPU performance. No hardware acceleration, universal browser support or successful architecture feasibility is claimed.

On the owner's subsequent instruction to continue, the default `user-system` runner was attempted in this executor. It correctly selected `chrome`/headed and exited 1 at browser launch: installed Chrome was absent at `/opt/google/chrome/chrome`. `DISPLAY`/`WAYLAND_DISPLAY`, DRI/NVIDIA devices and an accessible desktop execution tool are also absent. No shader, encoder or performance test executed in that attempt; it does not replace the previous complete matrices. Installing Chrome or a virtual display here would not supply the user's physical GPU. The raw launch failure is retained at `/tmp/clipcraft-m6-local-chrome-attempt.log`.

A local source bundle outside the checkout contains the current working tree, qualification guide and a per-file SHA-256 manifest, excluding Git internals, credentials, installed dependencies, generated builds and private media. Its purpose is to carry the uncommitted prototype to the GPU-equipped desktop without pushing or creating a feature PR. Actual desktop execution or an accessible hardware host remains the next prerequisite. Preparing the bundle is not hardware qualification.

No alternative backend, WASM, WebGPU, reduced-resolution filter, relaxed test or service has been implemented. If hardware GPU qualification also fails, preserve that evidence and obtain approval for any further architecture change. Full changing-media/audio/sixty-second playback, effect-bearing export parity, UI/history/persistence/migration, cancellation/lifecycle and native/Docker full application validation remain required before M6 can be finished or published as a completed feature. The separately authorized qualification-only draft preserves this failed gate. No automatic merge or M7.
