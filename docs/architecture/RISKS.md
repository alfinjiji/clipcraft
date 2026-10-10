# Architectural risk register

Status: open design risks as of 2026-10-10; M1 tiny-file qualification has been performed, but no representative editor performance benchmarks exist. Milestone gates below require evidence, not optimism.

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

## M2 evidence and remaining risks

Exact commands, linked transactions, bounded history, schema validation, autosave/CAS, actual OPFS/IndexedDB roundtrip, prior recovery and missing-byte relink now have automated evidence. Input is still deliberately bounded: 10 MiB, 1080p, ten-minute mono/stereo video/audio; images/text and broader media/PTS/color qualification await M3. Hashing runs in bounded workers and verifies stored bytes before binding. Staged orphan bytes are retained rather than automatically deleted, so repeated cancelled imports can consume quota. Browser eviction remains possible; manifests exclude originals. One measured 500-clip edit varied roughly 33–88 ms under local concurrent test load; responsive large-timeline gestures/virtualization need profiling before a performance claim. Schema extensions, playback/export fidelity, other browsers and application-license selection remain open. No M2 completion implies M3/M4 qualification.
