# Preview and export rendering

Status: approved design with qualification gates in M1/M3/M4. M1 includes an isolated real-file decode/display and tiny video-only encode/mux exercise; the editor preview/export pipeline remains unimplemented. [M1 findings](../implementation/MEDIA_QUALIFICATION.md).

## Technology evaluation and selection

WebCodecs supplies low-level timed decode/encode primitives; file container parsing and writing belong in a separate adapter. Select Mediabunny for that adapter, subject to version/license/fixture validation before production use. The W3C API exposes configuration support checks and resource controls; it does not promise every requested codec or hardware path. [WebCodecs specification](https://www.w3.org/TR/webcodecs/), [Mediabunny container/codec support](https://mediabunny.dev/guide/supported-formats-and-codecs).

Canvas 2D is the initial compositor because transforms, opacity, image/video overlays and static text share one simple implementation. OffscreenCanvas moves composition to a worker where qualified; a main-thread Canvas path uses identical evaluation and bounded work. WebGL2 is the planned effects backend when requirements justify it. WebGPU stays experimental; neither GPU API is mandatory. Acceleration is an optimization, never a correctness dependency.

Web Audio provides the playback clock and scheduled PCM sources. Use a shared audio evaluator for live and offline mixing; avoid unbounded whole-project AudioBuffers. Native FFmpeg/ffprobe validates fixtures and output in development, not runtime. FFmpeg.wasm is deferred to bounded compatibility/transcode jobs because payload size, memory, CPU cost, threading setup and build licenses need measurement. The wrapper license does not cover every codec library. [FFmpeg.wasm FAQ](https://ffmpegwasm.netlify.app/docs/faq/), [FFmpeg licensing](https://ffmpeg.org/legal.html).

MediaRecorder is not the deterministic export baseline: wall-clock recording does not provide the required offline frame scheduling/fidelity guarantee. It may later serve an explicitly qualified real-time capture mode, not a silent export fallback. HTML video elements may support asset inspection, but approximate seeking does not qualify a source for frame-accurate editing/export. Unsupported exact decode must be identified. [Recording support probe](https://developer.mozilla.org/en-US/docs/Web/API/MediaRecorder/isTypeSupported_static).

## Capability contract

Probe secure context, worker APIs, decoder configurations from actual media, OffscreenCanvas/compositor availability, audio context activation, storage, and exact output encoder configurations. Import recognizes container separately from selected stream decoding. Output profiles check video and audio encoders plus container compatibility at requested dimensions/FPS/sample rate/channels/bitrate. A positive probe still needs real initialization and may fail from resources; return a readable error.

Target qualification on current desktop Chrome/Edge on Linux/Windows/macOS, recording exact versions. Firefox/Safari receive capability-based access and truthful limits until measured qualification; mobile is deferred. Initial input fixture candidates: MP4 H.264/AAC, WebM VP8/VP9/Opus, WAV PCM, supported MP3, PNG/JPEG. These are test candidates, not blanket support claims. Reject HDR, unqualified color profiles, unsupported pixel aspects/audio layouts and encrypted media explicitly. Optional audio-less import must be a deliberate user action, never silent loss of audio.

## Render plan and composition

Compile a validated immutable sequence into ordered visual instructions and audio spans. FrameEvaluator accepts exact sequence time and output geometry; source mapping follows TIMELINE. Decode preceding keyframe then discard preroll until the target presentation interval. Present the frame whose PTS interval contains target source time; deterministic duplicate-PTS handling uses packet/sample order, and missing terminal duration must be normalized or rejected. Handle B-frame decode order separately from PTS presentation order. Normalize edit lists, stream origins and codec delay at the media adapter, with fixture evidence.

Sequence background fills output first, then visible visual tracks in trackOrder. Normalize file orientation once; crop in oriented source coordinates, calculate contain/cover fit for the cropped extent into the sequence, then apply user scale around the cropped content center, rotate clockwise, translate relative to sequence center, and composite with clip opacity using source-over. Crop margins sum to less than one per axis; transparent images retain alpha. For an export size different from sequence size, apply one global sequence-to-output scale; text and transforms scale with the sequence. Preview may downscale the completed composition but must not change crop/geometry semantics. Text uses validated font metrics and the same layout engine in both paths.

MVP uses SDR sRGB canvas output and Rec.709 video encoding metadata where supported. Define conversion and reject inputs that would silently produce incorrect HDR/wide-gamut output. Color/frame comparison is tolerance-based because decoders/encoders differ; timeline identity tests remain exact.

## Preview pipeline and clock

1. Select the current project revision and play time; build active visual/audio spans.
2. Prefetch bounded compressed packets and decoded frames/PCM for nearby playback time.
3. Composite the requested frame; on seek cancel older generations and publish only the latest complete result.
4. Schedule audio against AudioContext.currentTime, mapping clock origin to timeline origin; use monotonic performance time for silent sequences or unavailable audio after a user-visible failure.
5. Advance video from the master clock; drop late preview frames instead of stretching timeline time. Count/report dropped frames.

Pause stops scheduled sources and retains exact cursor time. Seeking cancels/reset audio schedules and decoders as required, decodes from keyframe, and reanchors the clock. Buffer underrun pauses/rebuffers the transport rather than silently desynchronizing. Resume requires actual buffer availability. User gestures unlock AudioContext; suspended context/background-tab throttling pauses playback and shows state. Seeking is serialized by generation, not a queue of stale pointer positions.

## Audio evaluation and synchronization

Normalize stream offsets and trim using actual source timestamps in the common asset clock. For linked audio, emit silence where the paired video span precedes/follows the known audio stream coverage; never turn a decode failure or missing asset into silence. For output sample index k at 48 kHz, sample time is exact k/48000 seconds. Evaluate contributing clips at that time; resample to stereo 48 kHz with a versioned deterministic algorithm; mono duplicates to L/R, unsupported layouts reject. Source A/V links preserve original offsets; video itself never contributes duplicate audio.

Convert dB to linear gain; fades are linear gain ramps in clip-local time, with fade-in + fade-out constrained to clip duration. Sum sources in floating point then hard-limit to [-1,1] for MVP and expose clipping indication; no hidden automatic normalization. Share channel mapping, resampling and envelopes between preview/offline paths. Web Audio nodes may realize the live schedule, but offline chunk evaluation must match within tolerance. M5 speed changes specify pitch behavior before availability.

Codec priming, padding, packet timestamps, VFR and sample resampling are explicit fixture requirements. Offline audio uses bounded chunks with filter state across chunk boundaries; do not allocate a full-hour stereo mix. Require sync within one output frame and no accumulating drift over the qualified sequence.

## Deterministic export pipeline

Freeze project revision, validate used assets/fonts/effects, reserve output storage, and select a supported profile. User chooses MP4 H.264/AAC or WebM VP8/VP9/Opus from actual qualified capabilities. Do not change requested profile automatically. No used audio means video-only output; otherwise both encoder configurations must work.

For sequence duration D and output FPS u/v, emit N=ceil(D*u/v) video frames at exact times i*v/u for i in [0,N). The encoded video duration is N*v/u. Sample visual content at timestamps within [0,D); the last sampled visual frame is held through its complete encoded frame interval. Audio after D is silence. Audio sample count is ceil(N*v/u*sampleRate), padded to the video end; validate encoder padding metadata. Fractional duration can extend output by less than one frame. Display that rounding policy instead of promising an impossible sub-frame CFR endpoint.

Per frame: request correct decoded source frames → shared compositor → VideoFrame with independently derived timestamp/duration → bounded encoder queue. Per audio chunk: shared mix → timestamped AudioData → encoder. Mux both packet streams by their timestamps with a qualified streaming writer; respect codec/container extradata and keyframes. Flush encoders and finalize container before announcing success. Download using matching MIME/extension; release URLs after use.

Export output goes to OPFS staging or a user-selected streaming destination where qualified. A bounded in-memory Blob fallback rejects outputs above its configured budget. MP4 muxer seeking/finalization and WebM duration metadata are tested against the chosen destination. A finished output must be independently parseable and playable; producing nonempty bytes is insufficient.

## Progress, cancellation and errors

Job states: idle → validating → decoding/composing/encoding/muxing → finalizing → complete, with cancelling/cancelled/error exits. Show completed video frames/total and audio samples/total; elapsed time and bytes are actual measurements. Finalizing remains a named stage until the writer closes; never run a progress timer or report 100% before completion. Remaining-time estimates, if added, must be labeled estimates based on measured throughput.

Cancellation stops scheduling, aborts reads/writes, resets/closes codecs, releases frames/PCM, removes partial output, and acknowledges only after cleanup. If a worker fails to respond, terminate and run recovery cleanup. Preserve the project and completed prior files. Report error stage, asset/clip/config, and retry action without logging private filenames/content remotely.

## Resource and fidelity gates

Start with two active visual decoders, small per-source frame windows and a total decoded-media cache target of 128 MiB; reserve separate bounded audio/encoder queues and reduce preview resolution on measured overload with a visible quality indicator. Treat budgets as tunable targets subject to capability and fixture measurements. Close VideoFrame/AudioData on every success/error/cancel branch. Never decode the entire asset for seeking or thumbnails.

Every implemented edit must be reflected in export. M3 may deliver a preview-only editor while export is unavailable; M4 must validate the full MVP feature set. M5 features ship only with qualified preview/export implementations or remain unavailable in editable projects. Render tests cover transforms, layer order, hidden tracks, text, cuts, gaps, audio links/fades and export-FPS conversion. See [TESTING](../implementation/TESTING.md).

## M2 boundary

Projects, source mapping and track visibility/mute/enabled parameters now persist through real commands. The new worker inspects metadata/hashes and stores originals; it never produces player frames or PCM. Playhead seeking updates exact UI state only. The preview canvas stays explicitly unavailable; view aspect/scale do not alter sequence output geometry. No render graph, playback clock, resampler, thumbnail/waveform or export implementation is introduced. The M1 qualification page remains an isolated exercise. M3 must validate the imported stream descriptors and actual sample selection before playback becomes available.
