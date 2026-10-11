# M4 video/audio export qualification

## Scope and current gate

Owner-authorized continuation from merged M3.2 main `e5b60baf217827dd64a2c41ceb2061e5f64de5ea`, isolated branch `feature/milestone-4-export`. No historical branch or original editor worktree is modified. No automatic push, merge, or M5 implementation is authorized.

This implements the existing **video/audio** import → edit → preview → offline export → download → play workflow. It does **not** complete the broader image/static-title/font MVP scenario in PRODUCT. Those features remain unavailable and unsupported content blocks export. Owner review and the broader remaining MVP dependencies are explicit gates before release.

## Baseline and qualification environment

Before implementation: clean install, type checking, lint/boundaries/formatting, production build, **56 unit/integration tests**, **61 development browser tests**, and **61 production browser tests** passed. No skips or retries. The first sandbox server attempt lacked loopback permission; the authorized full rerun passed. M3.2's strict presentation/audio-clock requirement remains unchanged.

Linux, Chrome **154.0.8037.97**, Intel i5-9300H, eight logical CPUs, approximately 7.59 GiB RAM; pinned Node 24.13.1/npm 11.8.0/Mediabunny 1.61.3. Independent output checks use development-only FFmpeg/ffprobe 6.1.1. No binary is shipped to the browser and no new runtime dependency was added. Owned fixture provenance remains in `tests/fixtures/README.md`; private user media is not committed.

## Codec gate and fidelity

[Codec evidence](MILESTONE_4_CODECS.json) records actual encoder probes for H.264, VP8 and VP9, both resolutions and landscape/portrait/square shapes. **30 real outputs** finalized and fully decoded through independent FFmpeg with the expected 30 frames, dimensions and audio presence. AAC encoding is unavailable here; Opus encoding works. Availability/decode success alone does not qualify composition fidelity.

A subsequent mixed-color/layer test found **VP8 mean absolute RGB error 17.5027**, exceeding the unchanged limit **8**. Its full-range/BT.709 tags were interpreted differently by the independent default decoder; forcing that interpretation corrected colors diagnostically, but acceptance does not use such overrides. VP8 is therefore explicitly excluded, with no silent substitution. VP9 passes the same sample frames, worst measured mean absolute RGB error **1.20855**, and mixed-audio sample error is below **0.01**. MP4 is offered only when every required native encoder passes a real configuration probe; it is video-only on this machine because AAC is unavailable.

Runtime configuration probes encode, mux and decode actual selected-size samples. A completed job checks track codecs/dimensions, all frame identities/timestamps/count/duration, audio configuration/duration and decoded first/last video/audio samples before enabling download. Automated independent FFmpeg tests decode the complete files and compare sampled composition/PCM against the shared preview evaluator.

## Architecture and behavior

- Rendering clones and validates one immutable snapshot, evaluates exact rational source time at each output frame, and uses shared Canvas composition/audio mixing. Existing trims, splits, gaps, ordering, visibility/enabled state, crop/fit/position/scale/rotation/opacity, volume/mute/fades are preserved.
- Output is fixed 30 FPS at qualified 720p/1080p landscape, portrait or square sizes. Frame/sample timestamps derive independently from integer indices. Duration rounds up to a complete output frame; only the remainder is padded with silence. Domain boundaries remain integer frames and rational source times.
- Media-engine decodes original-resolution sources for export; default preview scaling is unchanged. Native samples close, caches/queues remain bounded, and encoding awaits source backpressure. Audio is mixed in at most half-second chunks rather than allocating project-duration PCM.
- App-owned worker jobs stream seekable output into UUID stages under `clipcraft-exports-v1`, in at most one-MiB writes. Web Locks protect active/download stages. Original assets, bindings, schema and project revisions are not overwritten.
- Progress distinguishes rendered from encoded frames, reports actual audio samples/written bytes/elapsed time, and reserves completion until finalization and checking succeed. Estimates are explicitly estimates. Download filenames/MIME types match actual codecs/containers.
- Cancellation waits for writer shutdown before deleting output. The initial terminate-first implementation failed with `NoModificationAllowedError`; the cooperative acknowledgement fix passed cancellation/retry tests. A worker crash or timeout is a visible failure; unlocked abandoned output is recovered on next Export open. Closing the panel releases its completed temporary output, so download first.

[ADR 0012](../decisions/0012-offline-video-audio-export.md) records alternatives and consequences. [Before evidence](MILESTONE_4_BEFORE.json) retains rejected codec results and corrected test-harness assumptions; thresholds were not relaxed.

## Regression gates

Final qualification passes: **type checking**, **ESLint/package boundaries/Prettier**, **58 unit/integration tests in 12 files**, **production build**, **73 development browser tests (7.9 minutes)**, and **73 production browser tests (3.2 minutes)**. Browser suites ran sequentially with two workers, zero skips and zero retries. All twelve export scenarios passed in both environments. The original M3.2 strict transient-stall timing and late-frame tests passed unchanged.

The first complete M4 development run recorded 72 passes and one failure because a historical populated-project test still expected Export to be disabled. Updating that availability assertion to the intentional M4 behavior resolved it in the complete rerun. No synchronization, frame/pixel, audio or resource-cleanup threshold was relaxed.

New real-media checks include H.264/AAC, VP8/Opus, MP3 and PCM sources; video-only H.264 output; actual portrait sources; 1080p portrait transforms/trim/split/gap/gain/fades; two visual layers/four audio tracks with mute; an actual encoded source above ten MiB; full independent decode; download playback; immutable saved edits; cancellation/retry; writer quota failure; worker crash and stage recovery. Existing seeking/pause/resume/full-duration playback/resource cleanup and strict transient-stall regression tests run unchanged.

## Measured performance and cleanup

[Performance evidence](MILESTONE_4_PERFORMANCE.json) records a headed-browser sixty-second, 120-clip owned-source workload, two simultaneous video layers and four unmuted audio sources. Both VP9/Opus exports independently decode all **1,800 frames**, with video/audio duration **60.000 s**:

- 720p: **24.66 s**, 2.43× realtime, 2,316,539 output bytes, peak browser-tree RSS approximately **1.44 GiB**.
- 1080p: **43.87 s**, 1.37× realtime, 3,565,973 output bytes, peak browser-tree RSS approximately **1.68 GiB**.
- Encoder peak pending frames: **9**; maximum writer chunk: **1,048,576 bytes**.
- Each job: 4 Inputs opened/disposed; 14,227 native samples opened/closed; 3,240 cached bitmaps opened/closed; 40 iterators started/closed. Decoder inputs/cached bytes/cursors/operations returned to zero after completion.
- Peak image cache 2,764,800 bytes, PCM cache 4,069,232 bytes, PCM request window 204,800 bytes. Close removed stages and worker counts balanced.
- A live-render cancellation acknowledged and cleaned output in **233 ms**.

These inputs are small owned sources repeated across the timeline. Results do not qualify arbitrary 4K/camera/long projects. Browser-tree RSS includes shared/native/browser memory and sampled peaks; it is not a private-memory/GPU guarantee. Absolute integer-index timestamps and measured equal stream duration establish this workload's timing behavior, not arbitrary long-duration physical-device drift.

## Limits and remaining risks

Safety bounds are ten minutes, 500 clips, two concurrent video layers, four concurrent audio sources and one-GiB output. The ceiling is **not** a performance guarantee. OPFS/Web Locks and supported native codecs are required. Storage can be evicted or fill after preflight. Native encoder/browser/GPU memory exceeds application cache counters; crash cleanup can require reopening Export. Other browsers, unusual camera timing/color/HDR, broad codec compatibility and long-project performance remain unqualified. AAC MP4 audio and VP8 export are unavailable in this qualification environment. Image/title/font workflows still block full MVP completion.

## Reproduction

Use the pinned Node/npm toolchain and `npm ci`. Provide FFmpeg/ffprobe on PATH or set `CLIPCRAFT_FFMPEG` and `CLIPCRAFT_FFPROBE` to installed development tools. Then run:

```sh
npm run typecheck
npm run lint
npm run test
npm run build
PLAYWRIGHT_CHANNEL=chrome npm run test:e2e -- --workers=2
PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production -- --workers=2
```

Use `CLIPCRAFT_E2E_PORT` for an isolated server. Against a running development server, set `CLIPCRAFT_BASE_URL` and run `node scripts/qualify-export-codecs.mjs` or `node scripts/qualify-export.mjs` for repeatable codec/performance artifacts. Run benchmarks separately from regression suites to avoid cross-load. CI installs development-only FFmpeg and runs both browser suites.

Manual review: import an owned file, place it, make timeline/visual/audio edits, choose Export, check available configurations and truthful unavailable reasons, start, cancel/retry, download, play in an independent player, close and reopen the original project. Confirm saved edits and originals remain unchanged. No publication or merge occurs without owner authorization.
