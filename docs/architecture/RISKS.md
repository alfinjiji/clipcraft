# Architectural risk register

Status: open risks as of 2026-10-10. M3.1 adds native AAC/MP3, streamed large-file I/O and recovery evidence to M3 preview. Real-time 4K/high-bitrate throughput is limited on the qualification laptop; larger projects and other environments remain unqualified. Milestone gates require evidence.

## R1 Codec and browser variability — high

MP4 parsing does not imply H.264 decoding, and H.264 video encoding does not imply AAC encoding. Resource availability can invalidate a successful probe. Mitigation: exact-config probes, actual smoke encode/decode, user-selected qualified profiles and explicit errors. Owner: media-engine. Resolve initial path in M1 research/qualification, expand in M3/M4. If the primary local environment lacks a suitable full profile, revise the supported profile plan before building export; do not mandate a server silently.

## R2 Frame identity and A/V timing — high

VFR, B-frame ordering, edit lists, stream offsets, priming and rational FPS can break naive seeking. Mitigation: exact domain arithmetic, normalized presentation timestamps, independent numbered-frame/pulse fixtures and shared audio evaluation. Owner: editor-core/media-engine/rendering. Gate M2 semantics, M3 preview and M4 exported output independently.

## R3 Memory and throughput — high

Multiple decoders, PCM, full-file buffers and muxer staging can exhaust browser memory. Mitigation: lazy I/O, byte-bounded caches/queues, frame disposal, chunked mixing and streamed output. The initial envelope is intentionally modest. Owner: media-engine/rendering. M3/M4 measure on an 8 GB desktop; long-form/4K remain unqualified until tested.

## R4 Local data loss and multi-tab writes — high

Browser storage may be evicted/cleared; OPFS/IndexedDB commits are not jointly atomic. Mitigation: staged writes, transactional revision pointers, previous valid snapshots, manifest/original-media backup guidance, hash-based relink and revision conflict detection. Owner: media-engine. Gate in M2 persistence and M3 asset integration.

## R5 Preview/export divergence — high

Separate compositor or audio logic can render different results; fonts, color conversion and fallback APIs introduce variation. Mitigation: one evaluator, shared geometry/gain rules, fixed font/color policies and decoded output comparisons. Owner: rendering. M4 blocks release for unsupported edits; M5 qualifies each effect through both paths.

## R6 Dependency, codec and model licenses — medium/high

Mediabunny uses MPL-2.0; modified covered files need compliance review. FFmpeg build obligations depend on enabled libraries; model weights can be more restrictive than wrapper code. Mitigation: pin versions, record direct/transitive notices, avoid unreviewed extensions/default models, and obtain owner choice of project license before distribution. Owner: maintainer. M1 dependency inventory, M6 model inventory, M7 distribution gate. This is a project policy risk requiring verification, not a legal conclusion about a particular deployment.

## R7 Scope exceeds solo development capacity — high

CapCut's public feature breadth is a long-term reference, not an MVP estimate. Mitigation: dependency-ordered milestones, vertical slices, explicit unsupported controls and no premature services. Owner: maintainer. Owner review required before every milestone; M0 approval does not authorize M1.

## R8 Untrusted inputs and optional local services — medium/high

Large/corrupt files, malicious projects and later local HTTP services can exhaust resources or expose data. Mitigation: parser/resource budgets, validated references, no executable project payload, worker cancellation; loopback/origin restrictions and explicit upload consent for future services. Owner: all modules. Tests begin M2/M3; service threat review precedes enabling services.

## Decisions still requiring later evidence

Project license and future processing dependency choices; qualified browser/OS/codec matrix; maximum tested project/export sizes; resampler implementation and chunk parity; MP4 writer seeking strategy; text/font metric consistency; worker/main-thread Canvas equivalence; optional fallback value versus maintenance cost. These do not block the documentation design, but must not be represented as resolved performance or compatibility claims.

## M1 risk evidence

R1 has partial evidence from actual VP8/WebM and H.264/MP4 video-only encode/decode in Linux Chrome 154. AAC encoder probing is false and Opus is true; audio output has not been qualified. R2–R5 remain open for the real editor pipeline. R6 has a pinned direct/transitive license inventory with no undeclared lockfile licenses; distribution notices and project licensing remain future gates. [Qualification evidence](../implementation/MEDIA_QUALIFICATION.md), [dependency inventory](../implementation/DEPENDENCIES.md).

## M3 evidence and remaining risks

VP8/Opus, H.264, VFR MP4, mono 44.1 kHz/stereo 48 kHz PCM WAV, actual layered pixels, shared audio sample mixing, missing-file recovery, worker generation cancellation and native codec closure have real-browser evidence. Opus restart mismatch was caught by chunk parity and corrected with fixed source windows/pre-roll. An overlap benchmark caught per-sample rational overhead and decode-completion presentation lag; constants now compile per span, and bounded decoded-frame/composition lookahead feeds audio-clock presentation. [Current evidence](../implementation/MILESTONE_3_MEDIA.md), [measurements](../implementation/MILESTONE_3_PERFORMANCE.json).

The broad 60-second/1080p/two-layer/four-source envelope is still unqualified. Application caches are bounded (64 MiB video, 8 MiB PCM, small composition queue), but browser/GPU/decoder allocations are not included in those budgets. Physical audio/display latency is not calibrated. AAC/MP3/VP9, other browsers, HDR/wide gamut, unusual packet discontinuities, B-frame/edit-list camera timing and untested sample rates remain restricted or unqualified. Preview rejects missing/unsupported/excess concurrency rather than omitting it. Images/text, waveform/thumbnail UI, broad media/resampler quality, safe original-byte GC, long-form editing and export parity remain future work. No M3 result implies export readiness or a public release/license decision.

## M2 evidence and remaining risks (historical)

Exact commands, linked transactions, bounded history, schema validation, autosave/CAS, actual OPFS/IndexedDB roundtrip, prior recovery and missing-byte relink now have automated evidence. Input is still deliberately bounded: 10 MiB, 1080p, ten-minute mono/stereo video/audio; images/text and broader media/PTS/color qualification await M3. Hashing runs in bounded workers and verifies stored bytes before binding. Staged orphan bytes are retained rather than automatically deleted, so repeated cancelled imports can consume quota. Browser eviction remains possible; manifests exclude originals. One measured 500-clip edit varied roughly 33–88 ms under local concurrent test load; responsive large-timeline gestures/virtualization need profiling before a performance claim. Schema extensions, playback/export fidelity, other browsers and application-license selection remain open. No M2 completion implies M3/M4 qualification.

## M3.1 evidence and remaining risks

Native Chrome AAC-LC/MP3 decoding and explicit unsupported-audio video-only selection now have actual media tests. One-MiB hash/read/write chunks remove whole-file JS buffers. Actual 19.95 MiB encoded H.264 and a 2 GiB padded MP4 pass import/hash verification/reopen/seek. The latter proves I/O, not two GiB of compressed camera footage. Quota, partial writes, hash mismatch, cancellation, interruption, live-tab locks and database upgrade have browser regressions. Only uncommitted stages are cleaned; committed originals still consume quota after removal from the live document. Browser estimates can change and cannot guarantee physical disk capacity. Without Web Locks abandoned cleanup is deferred.

4K pixels and 601-second media have import/seek evidence; native frame allocations remain full-resolution and proxies/long-project throughput are unqualified. HDR, other codecs/rates/layouts, gapless MP3, unusual priming/edit lists/camera timing and other browsers remain open. A positive configuration probe does not guarantee future native resource availability. The database upgrade is non-destructive but older M3 application code cannot reopen version 2. Native/GPU/shared memory is outside cache counts; sampled RSS is not private memory or a continuous maximum. [Current compatibility/evidence](../implementation/MILESTONE_3_1_MEDIA.md).

## Owner-media SDR correction

BT.470BG PAL metadata was falsely rejected as HDR in a 118.12-MiB owner-provided H.264/AAC portrait recording. Import/preview now share the SDR guard and an owned first/last-frame/playback/reopen regression covers PAL primaries/matrix. Four supplied files pass inspection; three distinct files pass verified import/reopen/last-frame seeks and linked editing/history smoke checks. This reduces one validation gap, not the broader arbitrary-camera or full-duration playback risk. Browser-only conversion with per-file consent is an owner preference for future scope; no conversion/proxy fallback is yet implemented. Desktop/device coverage and long-project budgets need clarification. The original M3 server and feature worktree must remain clearly distinguished during manual testing.

## M3.1 playback follow-up risks

Repeated keyframe-prefix decoding caused owner-media picture freezes and delayed audio in the serial worker. Two retained forward native iterators replace those repeated restarts; only requested PTS images are converted and surfaces are reused. Latency-aware monotonic preparation avoids chasing expired clock frames. Two-second audio pre-roll/refill headroom protects short video stalls, while exhausted buffers still pause visibly. A resize during buffered Play no longer cancels it into a seek. Native queue backpressure limits sample counts; cache byte limits do not bound native/GPU memory or guarantee real-time decoding on every device. Backward/distant seeking can still require pre-roll. The current playback evidence reports actual drops, holds and completion; historical 4K/high-bitrate figures have not been requalified by this change. No conversion/proxy fallback is introduced.


## M3.2 presentation freshness

Merged-main qualification exposed an intermittent selection-to-draw race: synchronous publication/Canvas work crossed an AudioContext frame boundary. M3.2 rechecks converted half-open frame intervals at the draw boundary and retains the original strict post-draw software offset assertion. [Evidence](../implementation/MILESTONE_3_2_STATUS.md). This mitigates stale submission; arbitrary browser/OS/GPU pauses can still hold existing pixels and reduce cadence. Dropped frames, excess hold and software clock offset remain separate metrics. Physical display/speaker latency and other browsers/hardware remain uncalibrated. Do not interpret a passing short injected-stall test as universal smooth or long-project playback.

## M4 qualified limits

Native availability does not establish cross-decoder fidelity: VP8 mixed-color output failed default independent FFmpeg interpretation despite container color tags. Block VP8 pending a qualified fix; VP9 passes the retained tolerance. AAC encoding is unavailable here; audible MP4 is blocked without substitution. Native resources can still fail after probing, and unqualified browsers/long/high-resolution sources have no performance guarantee.

Sampled Chrome process-tree RSS reaches approximately 1.80 GB for the owned sixty-second 1080p case and includes shared-page/browser overhead. Application cache/queue bounds do not bound all native/GPU allocations. Cooperative cancellation closes the writer before acknowledgment; unresponsive/crashed workers can need explicit next-open stage recovery after browser handle release. Browser eviction remains a risk to originals and downloaded manifests; output staging is temporary. Image/text/font work still blocks broader full-MVP readiness. [Exact evidence](../implementation/MILESTONE_4_STATUS.md).
