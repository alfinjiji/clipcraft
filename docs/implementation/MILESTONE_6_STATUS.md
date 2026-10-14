# M6 — full implementation in qualification

## Current application gate (2026-10-14)

The owner-approved source-raster refinement passes all four initial native/Docker
matrices. Full M6 is now implemented locally on `feature/milestone-6-effects-transitions`:
schema 3/migrations, transitions/fades, adjustments/blur/presets, inspector/timeline,
history/persistence and shared adaptive preview/original-grid export. Latest main is
`81fd340`; implementation `3594d08` is pushed and PR11 is updated for full M6; latest CI/owner review
remain the publication/merge gate.

[Application evidence](MILESTONE_6_APPLICATION_STATUS.md) records current native
143-unit qualification, real four-geometry effect exports and a completed native
sixty-second/concurrent/two-full-export/ten-lifecycle study. Both long qualification studies complete. Current native and Docker final regressions pass:
6 tooling,143 units in28 files and99 development +99 production browser tests per
environment; type/lint/format/import boundaries/build and tracked-resource audits pass. No new CI, completion,
merge readiness, mobile support, automatic merge or M7 is claimed.

## Historical CPU gate and subsequent amendments

All measurements below retain their original source/environment/scope. The first
CPU/WebGL/adaptive/overlap failures are preserved; their historical stop statements
are superseded only by the explicitly approved later amendments and passed initial
source-raster gate.


Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Latest gate: the owner subsequently accepted adaptive preview/full-quality export. [The isolated cloud software study](MILESTONE_6_ADAPTIVE_STATUS.md) passes native but fails Docker changing-media capacity; full implementation remains stopped. This document preserves the original canonical CPU failure, not current adaptive measurements.

## Current local implementation and mandatory qualification

The approved source-raster refinement passed two native and two Docker initial matrices, plus mixed-aspect correctness supplements. The owner’s conditional full-M6 authorization is now active. Local application changes implement schema v3/strict old-version migration, exact cut-centered crossfade/smooth dissolve/fade-to-black, clip fades with phase-preserving edits, brightness/contrast/saturation/blur/four presets, undoable commands, accessible inspector/library/timeline controls, explicit approximate playback/full-quality still inspection, and a shared CPU compositor used by preview and original-quality export. No new dependency, cloud service/upload, paid component or GPU requirement is introduced.

Source ownership stays bounded through one ready/one-flight lane per source; stale replies close. Existing M4/M5 no-effect paths and audio evaluation remain. Optional decoder cache budgets preserve default callers and support bounded effect contexts. Old documents validate before migration; opening does not write, and saving/editing version 3 carries an older-app compatibility warning. Full-feature source remains local/uncommitted; published HEAD is still 578ee5c and PR #11 is the existing qualification draft.

Current evidence: native typecheck, lint/format/import boundaries, **138 unit/integration tests in 26 files**; four new real editor browser workflows pass for filters/presets, history/save/reopen, exact fades/split phase, transitions/black cut/unchanged intervals, and explicit missing-handle rejection. Full native Make validation is running. Full effect-bearing changing-media/audio export parity, long playback/drop/A/V/concurrent-export/resource qualification and current-source Docker validation remain pending. Do not claim M6 complete, merge-ready, universally supported or validated by new GitHub CI. No new commit/push/PR update is justified until mandatory gates pass.

The remaining work is implementation validation and review, not another approval request for the already approved architecture. Preserve every prior raw failure and every existing correctness/timing/resource assertion. A mandatory failure that cannot be repaired within approved architecture/quality requires measured evidence and an amended proposal. Never merge automatically or start M7.

## Historical initial CPU evidence

Status: **historical CPU feasibility failure preserved; current WebGL2 study also fails software-GPU throughput**. The owner approved the WebGL2 amendment after this CPU stage; see [current GPU measurements and next gate](MILESTONE_6_WEBGL_STATUS.md). The owner approved [M6 plan](MILESTONE_6_PLAN.md) subject to its gates and explicitly required stopping if feasibility failed. Branch `feature/milestone-6-effects-transitions` exists locally at verified main **`81fd34049fda6970ca49cdac505785ab4ff30388`**. No full M6 feature implementation exists. The owner subsequently authorized committing/pushing the qualification prototypes and creating a draft PR; see [current publication scope](MILESTONE_6_PR.md). No automatic merge or M7.

## Reverified main and mandatory baseline

Fetched `refs/heads/main:refs/remotes/origin/main` explicitly: this cloud clone originally tracked only remote HEAD and had a stale origin/main. Live remote main, fetched main and checkout agree at 81fd340. GitHub confirms M5 PR #10 merged, corrected head ad11bf6 is incorporated, and main's `checks`/`developer-tooling` CI jobs succeed. The explicit ref fetch corrected local bookkeeping; main did not regress to the initial commit. Rechecked live main after measurements; it remains 81fd340.

All mandatory baseline gates ran afresh **before adding the prototype**:

| Command/gate | Result |
| --- | --- |
| `make setup format-check check` | Frozen npm installation, formatting, tooling **6**, strict typecheck, lint/boundaries, **69 unit/integration**, build, **84 dev (3.7 min)** and **84 production (2.1 min)** browser tests pass |
| `make docker-build docker-up` | Pinned build and actual container HTTP health pass |
| `CLIPCRAFT_BASE_URL=http://127.0.0.1:5175 node scripts/smoke-dev.mjs` | Healthy editor, actual HMR, secure context, OPFS pass |
| `make docker-test docker-build-production` | **69** unit/integration; validation image runs static checks, tooling **6**, units **69** and build successfully |
| `make docker-test-e2e` | **84 dev (3.7 min)** and **84 production (2.0 min)** pass, including independent real-media FFmpeg pixel/PCM checks |
| `make docker-down` | Only task containers stopped/removed; volumes retained |

No test was skipped, retried, weakened or deleted. Node **24.13.1**, npm **11.8.0**, Playwright **1.64.0**, Chromium **156.0.8078.4**, native FFmpeg **7.1.5**, Docker FFmpeg **5.1.9**, Docker daemon **28.4.0**. Native commands use a writable npm cache and the pinned browser install. Docker's supported `DOCKER` override supplies the cloud proxy CA via external build secrets/read-only mounts; TLS verification, tracked Dockerfile, Makefile, manifests and lockfile stay unchanged. Compose project/port are task-isolated. The first smoke invocation used the wrong environment variable and defaulted to an unused port; correcting it to the script's documented `CLIPCRAFT_BASE_URL` produced the passing run. No application baseline gate failed.

Baseline logs stay under `/tmp/clipcraft-m6-approved-baseline/`; initial smoke setup output was observed before its corrected log. Dependency layers may be reused; validation and runtime checks executed.

## What was built for the gate

Only isolated qualification code:

- `m6-cpu.ts`: reusable premultiplied Float32 scratch, contiguous sliding-window box passes with halo retention, exact tent support, representative encoded-sRGB brightness/contrast/saturation and endpoint blending.
- `m6-cpu.test.ts`: **nine** independent direct-convolution/analytical tests, including all blur radii used in the reference cohort, transparency/borders, zero identity, invalid resource/radius bounds, adjustment values and opaque/translucent blend references.
- `m6-feasibility.worker.ts`: original MediaDecoder inputs and canonical StaticVisuals/font rendering; shared existing geometry/neutral compose; serial canonical CPU work and completed-scene-only downsampling. The retained source clones are released explicitly.
- `m6-feasibility.ts` and `scripts/qualify-m6-feasibility.mjs`: one request at a time, actual worker bitmap transfer/presentation/closure, deterministic completed-frame digests, resource teardown, stage timing, event-loop heartbeat, sampled RSS and nonzero failed-gate exit.

These files are never imported by the production editor. `git diff HEAD -- apps/web/src packages Makefile Dockerfile package.json package-lock.json .github` is empty. Project schema remains v2; M4/M5 preview/export/audio, editing, undo/redo and persistence are unchanged. This is a backend feasibility prototype, not a partial delivery of M6 features.

## Measured initial gate

[Full raw timing/evidence JSON](MILESTONE_6_FEASIBILITY.json). Environment: headless pinned Chromium on Linux, AMD EPYC 9V74, five visible logical CPUs with a **four-CPU cgroup quota**, 33.29 GiB reported host RAM/32 GiB cgroup memory ceiling. ANGLE reports a SwiftShader software GPU. No parallel baseline/performance workload ran during measurement. This does not qualify an owner's laptop, mobile, physical display/speakers, camera footage or a hardware GPU.

Each geometry uses two actual original-resolution H.264 frames (different source positions), two PNG overlays, a verified Noto Sans title and caption. Five warmups then **40 serial measured frames per mode**, across four geometries: **800 measured frames**, plus warmup/determinism frames. Inputs are decoded once and intentionally retained at fixed timestamps. Video decoding, repeated source transfers, audio and encoders are absent from the timed loop, giving the pixel producer a favorable capacity test. Pair weight is the analytical midpoint. All blur-bearing modes include the representative adjustment stack before radius-24 blur; static layers are processed each time in the all-layer diagnostic. A bounded derived-static cache could improve that diagnostic, but cannot remove the separately measured per-video blur/pair cost on changing video.

| Canonical geometry | Color only median / FPS | One blurred video median / FPS | Blurred pair median / FPS | Pair + four blurred static layers median / FPS |
| --- | --- | --- | --- | --- |
| 1280×720 | 26.4 ms / 37.37 | 82.3 ms / 11.80 | 158.4 ms / 6.15 | 428.2 ms / 2.31 |
| 720×1280 | 25.5 ms / 37.70 | 79.5 ms / 12.50 | 156.6 ms / 6.37 | 426.7 ms / 2.33 |
| 1920×1080 | 54.0 ms / 17.57 | 175.0 ms / 5.68 | 356.0 ms / 2.79 | 957.1 ms / 1.05 |
| 1080×1920 | 56.1 ms / 15.52 | 171.2 ms / 5.79 | 355.5 ms / 2.75 | 947.2 ms / 1.05 |

FPS is measured aggregate service rate, not reciprocal median. Neutral canonical existing composition sustains 145.8–234.7 FPS in this frozen-input exercise. 1080p landscape blurred-pair P95 is **380.0 ms**; portrait **401.5 ms**. Pixel work alone dominates the pair: landscape 1080p pixel median is recorded in the JSON, excluding original decode. UI heartbeat excess-delay P95 is ~**0.1 ms**, demonstrating worker isolation, not a real editor interaction-latency qualification.

**Gate result: FAIL_INITIAL_GATE (exit 1).** A 30 FPS producer needs service capacity above 28.5 FPS to support a sustained <5% drop budget with bounded lookahead. One maximum-blur video already fails at both resolutions/orientations; even color alone fails at 1080p. The reported 60.7%/79.5% 720p blur/pair deficit is an optimistic analytical capacity deficit, **not an observed playback drop count**. Fixed pre-roll cannot repair sustained production deficits. The unchanged <40 ms freshness assertion would require dropping stale output rather than slowing audio or accepting wrong frames.

Nominal owned scratch ledger: **42.70/42.68 MiB** at 720p and **95.68/95.66 MiB** at 1080p, below the 96 MiB target. Input bitmap clones: **14.17/31.86 MiB**, below 128 MiB. Final presentation bitmap axis is <=960 and belongs to existing lookahead ownership. This ledger is not full memory qualification: GC/Canvas/native backing stores and concurrent media/encoder costs remain additional. Sampled aggregate Chrome RSS peak is **1944.63 MiB**, including literal-array fixture automation/setup overhead and shared-page double counting; it is not private/native/GPU attribution, a continuous peak or the completed editor's RAM requirement. Node automation memory is excluded.

Both completed pair-frame SHA-256 values match per geometry. **227/227 presentation bitmaps close per profile**; each worker releases **6/6 retained source clones**, **2/2 decoder inputs/samples/cache bitmaps/cursors**, and **3/3 static cache bitmaps**; final caches/font faces/active operations are zero. These are four successful teardown checks, not the planned ten reopen/play/export/cancel/switch cycles or proof of native/GPU leak absence.

## Validation of the isolated prototype

`make format-check test-tooling typecheck lint test build` passes: tooling **6**, **78 unit/integration in 17 files** (existing 69 plus 9 prototype tests), formatting/boundaries/typecheck/build. Docker production validation also executes tooling **6**, strict typecheck/lint/format, **78 unit/integration in 17 files** and build successfully on the prototype source. The unchanged application browser suites passed in the fresh baseline above; this new diagnostic is development-served and does not enter the production editor bundle.

Full sixty-second changing-media playback, software A/V offsets/underruns/drop counts, warm seek, real interaction P95, effect-bearing exports/PCM/parity, concurrent export, cancellation and ten lifecycle cycles were **not qualified**. The earlier necessary throughput gate failed, so proceeding to the full feature implementation/qualification would violate the owner's explicit stop. Existing real-media export evidence in the fresh M4/M5 baseline is not M6 effects export evidence.

## Reproduction and remaining gate

Generate each owned test source outside Git using FFmpeg; source hashes/byte counts are in the JSON:

```sh
mkdir -p /tmp/clipcraft-m6-media
ffmpeg -y -v error -f lavfi -i testsrc2=size=1280x720:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-720.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=720x1280:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-720-portrait.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=1920x1080:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-1080.mp4
ffmpeg -y -v error -f lavfi -i testsrc2=size=1080x1920:rate=30:duration=3 -c:v libx264 -preset ultrafast -crf 18 -pix_fmt yuv420p -threads 2 /tmp/clipcraft-m6-media/owned-1080-portrait.mp4
make dev DEV_ARGS='--port 5273 --strictPort'
# Separate terminal; report is written before the expected failed-gate exit.
CLIPCRAFT_BASE_URL=http://127.0.0.1:5273 node scripts/qualify-m6-feasibility.mjs
```

The benchmark is synthetic/local; no private media/credentials or generated video/log/build artifact is added to Git. Evidence JSON is intentional documentation. At the CPU-stage stop, conditional commit/push/PR/CI authorization was blocked and HEAD was the main base. The owner subsequently authorized publishing the preserved CPU/GPU study as a qualification-only draft, without claiming the gate passed or M6 is complete. [PR publication status](MILESTONE_6_PR.md).

Historical next action was owner review of the [shared canonical WebGL2 amendment](MILESTONE_6_REVISED_ARCHITECTURE.md). That amendment was approved; the isolated software-GPU study now has its own [measured status and current host-access gate](MILESTONE_6_WEBGL_STATUS.md). Full scope and thresholds remain unchanged. M6 is **not merge-ready**. Do not create the backend, merge or start M7 without the relevant approval.
