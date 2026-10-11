# ADR 0008: Bounded media decoding and synchronized timeline preview

Status: accepted implementation decision under the owner's explicit M3 request. Date: 2026-10-10. Preserves ADRs 0001–0005; advances the M2 boundary in ADR 0007.

## Context

The owner approved M2 commit c0d12106592922b88f4df5b1b028aa8d7f799fec and requested real video/audio preview, exact seeking, basic transforms, volume/mute, resource cleanup and measurements. The original roadmap also assigns images, text and media-analysis UI to M3; those are outside this task's stated acceptance criteria and remain unimplemented MVP dependencies. There is no permission to build export or later milestones.

## Decision

Keep version-1 manifests and timeline timing/link/overlap semantics. Add validated commands for visual/audio properties, audio-only enabling (clip mute without disabling linked video), and sequence size. Shape is now an undoable output setting; preview scaling remains transient. Existing crop/rotation/fades are evaluated, so accepted manifest properties are never silently dropped.

Keep Mediabunny behind media-engine. Decode in one app-owned worker per transport generation with bounded RPC requests and lazy asset-ID/hash byte resolution. Worker cancellation terminates codecs; receiver ownership closes every transferred bitmap. Decoder retrieval owns/cleans samples and internal preroll. Inputs use a six-entry LRU. Audio uses fixed one-second source windows, 200 ms pre-roll, an eight-MiB/12-window PCM cache and copies for transfer. This corrects the experimentally observed Opus chunk restart mismatch and makes evaluation independent of request chunk size. The standard recommends at least 80 ms pre-roll; our 200 ms choice is measured against the owned samples, not a guarantee for every Opus configuration. [RFC 7845](https://www.rfc-editor.org/rfc/rfc7845.html#section-4.6), [WebCodecs Opus configuration](https://www.w3.org/TR/webcodecs-opus-codec-registration/).

Rendering owns exact frame/audio plans, Canvas 2D geometry and absolute-time linear resampling. Orient in the decoder, then crop/fit/scale/rotate/translate/opacity in sequence coordinates; bottom-to-top visible track order and sequence background are shared rules. Decode/draw to a worker bitmap, compose outside React, and atomically publish the completed generation to the preview canvas. Limit preview to two concurrent video layers and four audio sources; reject excess without dropping content. React subscribes to transport UI, while document-only panels avoid cursor ticks.

After measurements identified per-frame decoder restarts and late composition, add a 64 MiB/12-image source bitmap LRU and four-frame composition lookahead. Present only the master clock's current frame, close missed/superseded compositions, and record both dropped frames and excess hold duration. The prepared queue is bounded to five images plus one in flight. These caches optimize measured bottlenecks; cold seeks still reset the worker to make cancellation and ownership explicit.

Use AudioContext as the master clock for all playback, including silence. Resume from a Play gesture; decode/mix bounded half-second stereo 48 kHz buffers and schedule at most roughly one second ahead. Sum audio once from audio clips, duplicate mono, apply dB/linear fades, hard-limit and report clipped samples. Pause/seek/edit/switch stops sources and invalidates generations; unavailable/hidden/suspended/underrun states pause visibly. End is exclusive and displays background at extent. Preserve the continuous cursor when pausing; frame steps/seeks use the exact edit grid.

Actual qualification enables VP8/WebM, H.264/MP4, Opus and signed 16-bit PCM WAV only, with decoder initialization checks. Reject ambiguous terminal video durations, unsupported audio/color/layouts and missing active assets explicitly. Keep ten-MiB/1080p/ten-minute imports; no whole-asset decode, unbounded cache, audio stripping, mandatory server or new dependency. Export remains unavailable.

## Alternatives and consequences

HTML video/audio would provide approximate seeking and duplicate-clock risks. Whole-asset PCM simplifies seeking but exceeds memory for longer media. Independent per-request Opus decoding failed chunk parity; bounded canonical windows with pre-roll resolve it while retaining random seeks. Full worker composition would require a second controller/transfer protocol before measurements justify it; the shared Canvas compositor currently runs outside React on the main thread, and decode remains in the worker. Broader codecs and images/text need their own fidelity fixtures and validated schema/UI work. M4 must reuse these evaluation rules and independently qualify encoded output, full MVP parity and destination lifetimes.
