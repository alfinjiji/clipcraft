# M6 rendering feasibility and local GPU qualification — draft PR

The canonical CPU and WebGL2 software-GPU prototypes cannot meet M6's 30 FPS capacity requirement on the measured executor. This draft preserves the measurements and provides a desktop-Chrome qualification path so hardware feasibility can be established before implementing effects in the editor. The owner explicitly authorized committing, pushing and opening this qualification-only PR while hardware results are pending.

**M6 is incomplete and this PR is not merge-ready.** Target: `main`; branch: `feature/milestone-6-effects-transitions`; verified base: `81fd34049fda6970ca49cdac505785ab4ff30388`. Title: `chore: M6 rendering feasibility and local GPU qualification`. Keep the PR draft. Never merge automatically or begin M7.

## Implementation and architecture

- Isolated CPU worker prototype with reusable premultiplied buffers, exact tent-blur references, deterministic digests and bounded ownership.
- One canonical WebGL2 renderer for actual preview bitmap transfer and direct WebCodecs/Mediabunny encoder ingestion. It probes worker OffscreenCanvas, WebGL2, `EXT_color_buffer_float`, shader/FBO validity, alpha/color behavior and disposal/context loss.
- Encoded-sRGB brightness/contrast/saturation, radius-24 tent blur, crossfade/smooth-dissolve pair processing and layered video/image/title/caption diagnostics. These are lab operations, not delivered editor controls or project effects.
- Default qualification uses installed headed desktop Chrome and the user's system GPU when no cloud GPU host is provided. Actual renderer/driver metadata is recorded; GPU selection remains the browser's responsibility. Explicit `native`/`docker` retains pinned headless Chromium. No forced GPU flags, CSS filters, alternate export renderer, new dependency or cloud service.

Production editor/package code, schema v2, persistence/history, audio, Makefile/Dockerfile/manifests/lockfile/CI and original assertions are unchanged. Existing import-boundary checks exclude lab modules from the editor. Schema v3/migration, clip fades, fade-to-black, presets, timeline/inspector controls and full M6 editing/export remain pending.

## Files and purpose

New files:

- `apps/web/qualification/m6-cpu.ts`, `m6-cpu.test.ts`: CPU pixel prototype and nine independent convolution/analytical/resource tests.
- `apps/web/qualification/m6-feasibility.ts`, `m6-feasibility.worker.ts`, `scripts/qualify-m6-feasibility.mjs`: CPU worker orchestration, original/static geometry and raw measurements.
- `apps/web/qualification/m6-webgl-renderer.ts`, `m6-webgl-reference.ts`, `m6-webgl.test.ts`: shared GPU prototype, independent oracle and seven resource/reference tests.
- `apps/web/qualification/m6-webgl.ts`, `m6-webgl.worker.ts`, `scripts/qualify-m6-webgl.mjs`: worker/bitmap/encoder flow and native/Docker/user-system runner with independent FFmpeg checks.
- `docs/implementation/MILESTONE_6_PLAN.md`, `MILESTONE_6_REVISED_ARCHITECTURE.md`: approved effects/schema/timeline design and revised backend.
- `docs/implementation/MILESTONE_6_STATUS.md`, `MILESTONE_6_WEBGL_STATUS.md`, `MILESTONE_6_PR.md`: findings and draft scope.
- `docs/implementation/MILESTONE_6_FEASIBILITY.json`, `MILESTONE_6_WEBGL_NATIVE.json`, `MILESTONE_6_WEBGL_DOCKER.json`: intentional raw timings/capabilities/correctness/ownership evidence. CPU evidence remains byte-identical.
- `docs/development/M6_LOCAL_GPU_QUALIFICATION.md`: prerequisites, owned fixture recipes, Chrome invocation and gates.

Modified files: `AGENTS.md`/`docs/implementation/AI_HANDOFF.md` record the next authorized action; `docs/architecture/RENDERING.md` documents the isolated backend; `docs/implementation/TESTING.md` records qualification; `docs/roadmap/CREATOR_FIRST.md` records the dependency. Generated builds/media/logs, external source ZIP, proxy helpers and credentials are excluded.

## Validation and measured limits

The fresh main baseline passed **before** prototypes: native `make setup format-check check`; Docker build/start/health/HMR/secure-context/OPFS/unit/production-validation/browser/shutdown. Each environment passed 6 tooling tests, original 69 unit/integration tests, 84 development +84 production browser tests, static checks/build and independent real-media pixel/PCM checks.

Prototype validation: native `make format-check test-tooling typecheck lint test build` and Docker `make docker-build-production` pass **6 tooling tests and 85 unit/integration tests in 18 files**, formatting/typecheck/lint/import boundaries/build. The 85 comprise 69 original +9 CPU +7 GPU tests. Native prototype checks are rerun for publication; CI runs the unchanged full native/Docker suites. Report CI outcomes separately after push.

WebGL command: `CLIPCRAFT_M6_GPU_ENVIRONMENT=native node scripts/qualify-m6-webgl.mjs`; Docker runs the same source with `CLIPCRAFT_M6_GPU_ENVIRONMENT=docker`. Both exit 1 with **FAIL_INITIAL_GATE**, solely throughput at all four canonical geometries; 560 measured frames per environment. Blurred pairs sustain **0.92–1.00 FPS at 720p** and **0.37–0.42 FPS at 1080p**, below unchanged >28.5 FPS. Actual renderer: ANGLE Vulkan/SwiftShader Device (Subzero), SwANGLE 5.0.0, software with no physical GPU nodes. Chromium 156.0.8078.4, Playwright 1.64.0, Node 24.13.1/npm 11.8.0; native/Docker FFmpeg 7.1.5/5.1.9.

Independent uncompressed references pass with maximum channel error <=1/255, exact bitmap transfer and correct alpha. Eight real nine-frame VP9 video-only exports pass metadata/encoder/FFmpeg checks; maximum decoded mean-channel error **1.79165/255** versus unchanged <=8. This establishes isolated preview/encoder pixel transport, not full M6 timeline parity or audio synchronization. Each profile closes 177 output bitmaps, six source clones and all tracked GL/decoder/static resources. Injected context loss rejects rendering and releases resources; repeat digests match.

Maximum nominal scratch **89.23 MiB**, owned input **39.66 MiB**, below 96/128 MiB. Worker ping P95 <=9.6 ms. Sampled Chrome aggregate RSS peaks at **1089.39 MiB native /1053.89 MiB Docker**, including oracle/readback/encoder instrumentation and shared-page double counting; it is not production/native/GPU attribution or leak proof. Non-Linux RSS needs native instrumentation. Software GPU completion dominates latency; quality and thresholds are unchanged.

## Manual hardware QA and remaining Definition of Done

Check out this branch on the GPU-equipped desktop and follow `docs/development/M6_LOCAL_GPU_QUALIFICATION.md`. Generate the four original H.264 fixtures, run `make dev DEV_ARGS='--port 5273 --strictPort'`, then `node scripts/qualify-m6-webgl.mjs` in another terminal. Preserve the report, browser/GPU/driver and exit status. Installed Chrome, normal hardware graphics settings, display and GPU access are prerequisites. Default Chrome launch in this cloud executor fails before any frames run. No hardware browser/GPU, other browser, physical audio or universal codec support is claimed.

- [x] Preserved verified baseline and CPU/software-GPU failure evidence.
- [x] Shared isolated renderer, independent references, real encoder ingestion, resource ledger and tracked cleanup.
- [x] Local Chrome path and prototype checks without weakened assertions.
- [ ] Hardware GPU initial feasibility passes all four profiles.
- [ ] Full schema v3/transitions/fades/filters/presets/timeline/inspector/history/persistence implementation.
- [ ] Changing-media, audio/PCM/synchronization, frame boundaries and complete preview/export parity.
- [ ] Sixty-second transport, portrait/landscape performance, cancellation, concurrent export and repeated lifecycle/resource qualification.
- [ ] Complete M6 native/Docker/browser/real-media gates, final documentation and merge-readiness review.

Green CI validates existing behavior and prototype tests; it does not override the feasibility failure. Update this same draft branch/PR for subsequent authorized work rather than creating a duplicate.
