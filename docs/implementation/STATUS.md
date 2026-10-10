# Development status — Milestone 3

Date: 2026-10-10 (Asia/Kolkata). Owner-authorized M3 branches from approved M2 commit c0d12106592922b88f4df5b1b028aa8d7f799fec. Branch: feature/milestone-3-media-preview. No push, merge, public PR or deployment. M4 is not authorized or started. [M2 historical delivery](MILESTONE_2_STATUS.md).

## Delivered functionality

Imported real video/audio now previews from an immutable project snapshot. Play/pause/resume/stop/seek/step and elapsed timecode cover trims, movement, gaps, adjacent cuts and exclusive end. Playback changes only transient state, leaving document/revision unchanged. Two visible video layers compose bottom-to-top with position, independent scale, rotation, crop, contain/cover and opacity. Output aspect/dimensions are undoable and saved; preview resizing retains sequence geometry and letterboxing.

Four audio sources mix once through audio clips, including linked embedded audio. Shared absolute-sample evaluation handles mono duplication, 44.1→48 kHz linear resampling, dB gain, linear fades and clip/track mute. Sum then hard-limit ±1; clipping is visible. AudioContext is the sole master clock, unlocked by Play. Pause/seek/edit/switch stops/disconnects sources. Hidden tabs, suspended contexts, underruns, missing media and decoder failures are visible recoverable states. Excess sources fail explicitly and can recover after reducing concurrency.

## Architecture changes

Version-1 manifests and rational timing/link/overlap rules remain intact. Pure validated commands add visual/audio properties, audio-only enabling and sequence size through ordinary history. Native resources never enter JSON. [ADR 0008](../decisions/0008-synchronized-preview.md).

media-engine owns actual Mediabunny/WebCodecs decoding, six pooled Inputs, a 64 MiB/12-image video LRU and an 8 MiB/12-window PCM LRU. One-second audio windows include bounded 200 ms preroll, ≤2 MiB/window/request. Source packet lookup preserves the rational boundary until conversion to library seconds; premature microsecond rounding was caught by frame markers. Import byte/duration/dimension checks precede smoke decode. The app owns one serial worker/generation, ≤8 pending requests and 15-second deadlines. Transfers copy cache data; cancellation terminates workers and rejects pending work. [Media contract](../architecture/MEDIA_ENGINE.md).

rendering owns ordered plans, shared Canvas geometry and versioned absolute-time PCM evaluation. PlaybackController runs outside React, prepares four future compositions and presents only the audio clock's current identity. Queue: at most five images plus one in flight. It owns canvas, one reused AudioContext, bounded nodes and rAF. Source/composed bitmaps close on presentation, supersession, error, cancellation and disposal. Document-only panels ignore clock ticks. [Rendering contract](../architecture/RENDERING.md).

## Real-media qualification

Before full preview implementation, Linux Chrome 154.0.8037.97 actually decoded VP8/WebM with stereo Opus at 24 FPS, H.264/MP4 at 30 FPS, mono 44.1 kHz/stereo 48 kHz signed 16-bit PCM WAV and 160×90 VFR samples. The original 160×90 10 FPS VP8 fixture remains enabled. Qualified resolutions include 160×90 and 320×180. Reverse/forward seeks, actual pixels, timestamps, PCM and closure were measured. VFR MP4 has explicit terminal duration and passes identity checks; VFR WebM without reliable final duration rejects rather than guessing. [Raw qualification](MILESTONE_3_QUALIFICATION.json), [recipes/provenance](../../tests/fixtures/README.md).

Enabled inputs are VP8/H.264 and Opus/signed 16-bit PCM WAV, mono/stereo at 44.1/48 kHz, subject to actual decoder initialization. AAC/MP3/VP9, HDR/wide gamut, other browsers/sample rates/pixel aspects and unusual camera B-frame/edit-list/offset behavior remain restricted or unqualified. AAC encoding is unavailable here. Unknown color tags are assumed SDR; incompatible tags reject. No silent audio stripping or approximate HTML-media fallback.

## Quality evidence

M3 meets the explicit video/audio preview definition of done in the recorded local environment. All final gates pass; no critical blocker remains within the enabled scope. Owner review is next.

- Clean npm ci passed with Node 24.13.1/npm 11.8.0 and no engine/peer bypass; audit reported zero known vulnerabilities at execution.
- Type checking, ESLint, package/qualification boundaries, Prettier and production build passed after final source review.
- All 48 Vitest unit/component/integration tests across nine files passed. Integration crosses real commands/history, serialized documents and shared visual/audio plans. Fake media tests asynchronous ownership only; actual native APIs validate fidelity.
- Final development and built-artifact Chrome suites each passed all 41 tests with zero skips/retries. All 14 preview tests also passed in visible Chrome. The added malformed-container regression proves dimension rejection occurs before any native decoder opens. No test was disabled or skipped to obtain these results.
- Executed browser commands: PLAYWRIGHT_CHANNEL=chrome npm run test:e2e -- --workers=2; PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production -- --workers=2; PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:headed -- tests/e2e/preview.spec.ts --workers=1. Headed production benchmark: CLIPCRAFT_BASE_URL=http://127.0.0.1:4174 CLIPCRAFT_HEADED=1 PLAYWRIGHT_CHANNEL=chrome node scripts/benchmark-preview.mjs.
- Browser coverage includes frame markers/colors, trims/moves/gaps/adjacent splits/end, layers/transforms/persistence, PCM/native Web Audio, latest seeks, relink, edits during play, repeated playback/switching, suspension/resize, decoder faults and concurrency retry. Stalled/failing test workers are labeled recovery injections.
- No new dependencies, paid APIs, upstream modifications or license inventory changes. Mediabunny stays pinned at 1.61.3. Remote CI has not run; publication is not authorized.

## Measured performance and cleanup

Built editor in visible Chrome 154.0.8037.97, Linux x64, Intel Core i5-9300H @ 2.40 GHz, eight logical CPUs/7.59 GiB RAM, 1440×900 viewport. Three-second project: two 320×180 video layers, four audio sources, six clips. Twelve seeks reset workers, so these are cold generations. [Raw performance](MILESTONE_3_PERFORMANCE.json).

- Initial placed preview: 274.6 ms. Cold seek median: 118.4 ms; p95: 129.9 ms.
- Three playback cycles: 30 fps each, zero dropped sequence frames, zero audio underruns.
- Maximum presented identity versus AudioContext timestamp offset: 29.33 ms, within one 30 FPS frame. Maximum hold beyond a frame interval: 28 ms. Actual one-second color-cut lag: 6.67 ms each cycle. Physical speaker/display latency is not calibrated.
- Known PCM tone onset: one 48 kHz sample (0.02083 ms) after the exact one-second zero crossing for all three audio fixtures. Chunk-size parity and native OfflineAudioContext comparison errors: zero. This is decoded/mixed PCM evidence, not physical loopback.
- Main-renderer heap after GC: 4,931,688 → 4,976,752 → 5,083,760 bytes, versus 4,702,816 before the first play. The small upward trend includes warming; three cycles do not establish a leak-free plateau. Worker/native/GPU memory is excluded. Sampled peaks: 2,764,800 video-cache bytes, 2,902,896 PCM-cache bytes, two source bitmaps, five composed images and three scheduled source nodes.
- Worker audit: 35 created/35 terminated/zero live after empty-project switch; one AudioContext suspended for reuse. Direct native audit: five VideoDecoders/five closes, two AudioDecoders/two closes, 76 samples/76 closes, one Input disposed, 15 cached bitmaps/15 closes and zero retained cache bytes. Sink teardown can finish asynchronously; the audit waits for balance.

Desktop and full-page narrow screenshots from the real production import/playback workload were visually reviewed: [desktop](screenshots/m3-workspace-desktop.png), [narrow](screenshots/m3-workspace-narrow.png). Fixture hashes/sizes match qualification; Markdown relative links and Git whitespace checks pass. These screenshots are test evidence, not default project content.

Optimization followed observed failures. Per-sample rational envelope work caused a four-source underrun; constants moved outside the hot loop. Decoder restarts and decode-completion presentation then produced 109–156 ms lag and 25–27 fps; bounded source caching and clocked composition lookahead address those bottlenecks. [Earlier dev/headless baseline](MILESTONE_3_PERFORMANCE_BASELINE.json). Its environment/build mode differs from final headed production, so no controlled speedup ratio is claimed.

## Limits and next gate

Input remains ≤10 MiB/1080p/ten minutes. Preview allows two video/four audio sources, ≤64 audio spans/half-second and ≤960 pixels per axis. Linear resampling is deterministic, not band-limited high-quality conversion. Cache limits exclude native/browser/GPU allocations. Tiny samples do not establish the proposed 60-second 1080p/500-clip envelope, 24-hour playback, long-run drift or mobile/cross-browser performance. Cold seeks reset decoders. Large-file streaming, safe original-byte GC, virtualization and soak/camera qualification remain open.

The explicit M3 task covers video/audio preview. Images/text/fonts, thumbnails/waveforms and full-MVP parity remain unimplemented; export stays unavailable. Storage eviction and conservative staged-byte retention remain M2 risks. Application licensing remains an owner decision before distribution.

Next: owner review of the [local M3 PR draft/file inventory](MILESTONE_3_PR.md). M4 needs explicit authorization, shared evaluator reuse, independent encoder/mux/destination validation and remaining supported-feature parity. Do not start M4 from this report.
