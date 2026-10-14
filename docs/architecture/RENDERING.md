# Preview and export rendering

Current feature branch: M6's shared adaptive effects pipeline is implemented locally and under application qualification. [ADR 0015](../decisions/0015-adaptive-visual-effects.md), [current M6 evidence](../implementation/MILESTONE_6_STATUS.md). M5/M4 no-effect composition, original media and audio contracts remain supported; their historical evidence retains measured fidelity and codec exclusions.

Historical M3 status: owner-authorized M3 implements real video/audio preview and shared evaluation; final qualification is recorded in [M3 evidence](../implementation/MILESTONE_3_MEDIA.md). M4 export and full-MVP image/text parity remain unimplemented. [M1 historical findings](../implementation/MEDIA_QUALIFICATION.md).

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
4. Schedule audio against AudioContext.currentTime, mapping clock origin to timeline origin. M3 uses the same AudioContext clock for silent sequences; unavailable audio activation fails visibly.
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

## M2 boundary (historical)

Projects, source mapping and track visibility/mute/enabled parameters now persist through real commands. The new worker inspects metadata/hashes and stores originals; it never produces player frames or PCM. Playhead seeking updates exact UI state only. The preview canvas stays explicitly unavailable; view aspect/scale do not alter sequence output geometry. No render graph, playback clock, resampler, thumbnail/waveform or export implementation is introduced. The M1 qualification page remains an isolated exercise. M3 must validate the imported stream descriptors and actual sample selection before playback becomes available.

## M3 executable preview contract

`rendering/evaluator.ts` evaluates half-open frame/source plans, ordered layers, composition geometry, audio spans and a version-1 absolute-time linear resampler. Video follows actual PTS, including qualified VFR MP4; the media adapter rejects unknown terminal packet duration. Decoding normalizes orientation once. Crop → contain/cover → independent scale → clockwise radians → translation from sequence center → opacity/source-over is shared. One global scale letterboxes sequence coordinates into the preview. Geometry controls and project dimensions are undoable and saved. Missing/unsupported active content fails visibly instead of being omitted.

`PlaybackController` owns AudioContext as the master for silent and audible projects. A Play gesture resumes it before awaiting media. It pre-mixes up to one second using ≤24,000-sample stereo chunks, anchors playback 60 ms ahead of the running context, and replenishes with bounded source nodes. Timeline/sample positions derive from absolute anchors; no frame-duration accumulation. Pause preserves the continuous cursor, while explicit seeks/steps quantize to edit frames. Stop seeks to zero. Extent is exclusive and displays background. Visibility/context suspension and buffer underrun stop playback with an actionable explanation. A seek/edit/project load stops scheduled sources and terminates the old worker generation; stale results never publish.

Audio clips alone contribute audio, including linked embedded streams. Muted/disabled spans contribute none; linked stream coverage outside its declared interval pads known silence. Missing bytes or PCM inside declared coverage is an error. Mono duplicates to stereo; 44.1 kHz is linearly resampled to 48 kHz; samples use absolute output indexes and shared dB/linear fades. Sum then hard-limit ±1 and expose clipping counts. Constant rational envelope calculations occur once per span, outside the hot sample loop. No HTML media element runs a second soundtrack.

The app-owned worker serializes at most eight requests; decoder pools at most six Inputs. A 64 MiB/12-image bitmap LRU caches requested PTS images. At most two native iterators resume nearby forward requests; skipped higher-rate source frames close without bitmap conversion. Worker/composition drawing surfaces resize only when dimensions change. The controller preloads four future compositions, then prepares monotonically ahead using measured latency (up to 500 ms plus the bounded queue), retains at most five queued images plus one in flight, and only presents the current master-clock frame. Audio pre-roll is two seconds in half-second chunks; refill below 1.5 seconds is enqueued before more video work. Exhausted buffers still pause visibly. Paused/ended diagnostic time remains at its retained anchor; trailing missed frames count as drops at natural end. This resolves measured decode/composition lag without moving timeline cuts early. Fixed one-second source PCM windows with 200 ms preroll, ≤2 MiB/window/request and an 8 MiB/12-window LRU correct Opus restart artifacts and preserve chunk parity. Receiver transfers copy PCM cache buffers; all VideoSamples/AudioSamples close in `finally`, Inputs dispose on eviction/reset, and transferred/source/composed bitmaps close after presentation, error or cancellation. Native sink teardown can complete asynchronously after iterator return; actual close instrumentation waits for balanced native counters. Decoder/browser/GPU allocations are separate from application cache bounds and the original 128 MiB target is not a measured total-memory guarantee.

Historical M3 preview limits (the M3.1 import envelope is documented below): two simultaneous video layers, four audio sources, ≤64 audio spans per half-second chunk, ≤960 preview pixels per axis, ≤10 MiB/1080p/ten-minute input. Decode/draw occurs in a worker; shared composition runs on a main-thread offscreen Canvas outside React, then publishes atomically. Document-only panels ignore cursor updates. Sampled video may drop late frames; diagnostics count gaps in presented sequence frames and compare presented identity with the AudioContext timeline. Maximum excess hold beyond a frame interval and actual one-second color-cut lag are measured separately to expose delayed presentations. This is software timing evidence, not physical display/speaker calibration. Short-project measurements do not establish the original 60-second 1080p envelope.

M4 must consume this same evaluator, qualify encoders/destinations and independently decode exports. Images/text/font layout, full-MVP parity, AAC/other codecs and broader browser/camera timing qualification remain explicit prerequisites; no export jobs are implemented in M3.

## M3.1 reduced-resolution source preview

M3.1 permits sources through the qualified 4K pixel boundary. Native frames still decode at full source resolution, then the adapter draws into a canvas capped at 960 pixels per axis before caching. Original stream dimensions/timing stay in the manifest, and normalized crop/aspect/transform semantics use the scaled image's matching aspect. This is preview reduction, not a transcoded proxy or an export-quality surface. M4 must separately request/qualify full-resolution decoding and output parity. AAC/MP3 use the existing bounded PCM windows, shared gain/mute/fade evaluator and AudioContext clock; input decoding does not imply encoding support. [Current media evidence](../implementation/MILESTONE_3_1_MEDIA.md).

Playback retains at most five scheduled mixed-audio buffer nodes (distinct from the four active input clips). Completed nodes retire by their scheduled end time as well as onended; cancellation stops/disconnects all retained nodes. The repeated-play regression checks the new two-second/five-node contract and zero nodes after Stop/project switch.


## M3.2 timing follow-up

M3.2 revalidates each playing composition against the AudioContext timeline immediately before drawing. Rational frame boundaries and Canvas acquisition precede the final native clock read; expired compositions close without presentation. Cursor publication follows drawing, and the opaque full-surface composition replaces redundant clearing. The original post-draw frame-start offset remains; the audit dataset uses the same sample. Software offset, held-frame excess, drops and expiry counts are distinct from physical speaker/display latency. [ADR 0011](../decisions/0011-playback-presentation-freshness.md).

## M4 executable video/audio export

`visualPlanAt` shares exact rational time/source mapping with the existing integer-frame preview wrapper. `renderExport` freezes/validates a clone, visits independently derived 30 FPS timestamps, composes through the same Canvas function and mixes bounded 48 kHz chunks through the same audio evaluator. It never uses PlaybackController or AudioContext time. Original-resolution decoder mode is explicit; preview defaults remain unchanged. Ceil exact duration to complete output frames and zero only the audio tail after content ends.

The app-owned worker constructs media-engine's encoding/mux/destination adapters. Sequential awaited additions provide native backpressure; recorded pending video maximum is nine. OPFS supports seekable one-MiB target writes without collecting the whole output. Enforce one-GiB output and ten-minute/500-clip safety bounds, retaining two layers/four active audio inputs. Finalize, verify identities/count/duration/tracks, and actually decode output endpoints before returning a file. Independent FFmpeg compares frames and PCM; it is development tooling.

Here VP9/Opus passes mixed-color parity, while VP8's independent default interpretation fails and is blocked. AAC encoding is absent, so MP4 is restricted to video-only content. Cancellation is cooperative because immediate termination initially left a writer lock outstanding; native crash/timeouts report errors and journaled stage recovery, never success. Worker/lock/file ownership is separate from manifests and originals. Images/static text/fonts remain unimplemented broader MVP prerequisites. [ADR 0012](../decisions/0012-offline-video-audio-export.md), [evidence](../implementation/MILESTONE_4_STATUS.md).

## M5 static visual evaluation

Track order and exact half-open intervals select both media and static layers. The independent limits are two videos and four static overlays; audio remains four sources. Images resolve original local bytes and native orientation exactly once. Text/captions resolve verified locally bundled font bytes and actual glyph coverage before Canvas layout; absent resources and overflow block success. Every future enabled cue is preflighted, not only the current frame.

Shared layout computes wrapping/line spacing/box/background/outline/alignment in sequence coordinates. Text rasters match the presentation/output axis; their source crop scales back to sequence geometry before the same fit/position/rotation/opacity composition. Preview prepares resources in a bounded static worker; offline export retains original image resolution and output-sized text rasters. The isolated lab uses shared composition for lossy references and a separate known-glyph reference verifies font/layout geometry without importing production layout. Transparent bitmap antialiasing is compared at the same native boundary.

Static cache originals occupy at most 48 MiB; callers own and close clones. Video/PCM/static caches sum to 120 MiB, excluding transient/native/GPU allocations. Preview cancellation/project changes terminate stale static requests/resources; export cleanup disposes resources in `finally`. Audio master-clock scheduling and the strict <40 ms final presentation/audio offset remain unchanged. See M5 status for actual native/container benchmark evidence and unqualified devices/content.

## Historical M6 feasibility stops

The owner subsequently accepted [explicitly adaptive software preview and original-quality export](../implementation/MILESTONE_6_ADAPTIVE_ARCHITECTURE.md). The isolated shared CPU/worker Canvas2D renderer uses bounded static caches and cooperative tent work; production rendering remains M5. [Cloud measurements](../implementation/MILESTONE_6_ADAPTIVE_STATUS.md) pass native at a disclosed 240-short-edge preview grid but fail Docker changing-media capacity. Full M6 is stopped. The [decode/render overlap proposal](../implementation/MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) requires approval before implementation; it does not lower quality/FPS/resource gates or require a GPU/cloud service. Earlier canonical CPU/GPU failures below remain historical evidence.

The approved canonical CPU/worker effects design failed its first necessary throughput gate on reverified main 81fd340. Qualification-only code retains shared geometry/static rendering and independent premultiplied tent/alpha references; it is not imported by the editor and does not extend the project schema. See [M6 measurements](../implementation/MILESTONE_6_STATUS.md). M4/M5 rendering, source mapping, export, audio and timing checks are unchanged.

The owner approved the [shared canonical WebGL2 amendment](../implementation/MILESTONE_6_REVISED_ARCHITECTURE.md), including an explicit effects GPU capability requirement. An isolated single renderer now serves actual preview bitmaps and a native encoder canvas; independent color/alpha/tent/transfer/real-output checks pass, but SwiftShader throughput fails. [GPU evidence and hardware-host access gate](../implementation/MILESTONE_6_WEBGL_STATUS.md) record the stop. It is not integrated into the editor or a completed effects implementation. Do not interpret this proposal or the earlier planned WebGL2 paragraph as current effects support.


The later approved [bounded overlap experiment](../implementation/MILESTONE_6_OVERLAP_STATUS.md) adds only lab source workers, generation/ownership/backpressure and responsive scheduling of the same CPU effect functions. Native/Docker correctness, full-grid video-only encoding and isolated seek/cancel/reprepare checks pass, but one of four repeated capacity matrices fails. Production rendering remains M5; the [source-raster proposal](../implementation/MILESTONE_6_SOURCE_RASTER_PROPOSAL.md) is the next review gate. No mandatory cloud rendering or GPU requirement is introduced.


## Latest M6 source-raster gate

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](../implementation/MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

## M6 shared effect evaluation

`visual-plan.ts` evaluates exact rational times into ordered single/pair instructions,
including real trim handles. `effects/renderer.ts` owns one immutable snapshot and grid.
Each endpoint is rasterized in transparent sequence coordinates using shared geometry,
then preset → brightness → contrast → saturation → premultiplied tent blur is applied.
Opacity and exact clip-fade gain apply once. A weighted premultiplied pair is composited
once at its track's z position; fade-to-black adds opaque black at the same position.
Higher layers remain independent. Context state resets prevent effect leakage.

`effects/color.ts`, `cpu.ts` and `tent.ts` are the sole production effect implementation
for preview and offline export. Encoded SDR sRGB values clamp/half-up quantize at fixed
stages; this is not linear-light/HDR grading. Tent radius has transparent-zero extension.
Cooperative bounded work checks cancellation. Static processed caches have at most four
entries and a byte budget, and full-grid processing disables them. No video output freezes
into a processed cache. Schema effect versions specify presets and pixel semantics.

The app's effect-preview worker owns renderer/media contexts and references prepared
snapshot identities between frames. Two app source workers use media-engine codecs,
explicit geometry-aware preview bounds, and one-ready/one-flight/one-consumer FrameLane
ownership. File/stream/raster identity stays immutable; exact source-time mappings can
change at a clip boundary only after invalidating previous delivery. Snapshot/tier changes
dispose contexts; late/stale bitmaps close. Diagnostic release history retains only two
details plus checked lifetime totals. Domain/persistence code never contains native resources.

Auto evaluates 540/360/240 short-edge grids before audio anchoring. Preview is explicitly
approximate and reports grid/source-detail caps. Full-quality paused inspection and export
use original inputs and the full sequence grid, followed by output-size conversion.
An output profile smaller than the sequence therefore retains the sequence effect radius.
The effects grid allows at most 1920 per axis and 2,073,600 pixels. Capability/budget failures
are explicit; no CSS filter, codec substitution or mandatory cloud/GPU service is used.

M4/M5's supported path handles disabled/neutral pixel effects, including exact alpha-only
clip fades. Audio source intervals, mixer, master clock, freshness and export samples are
unchanged. Actual application drops, concurrent exports, fidelity and lifetime/resource
qualification remain required; isolated throughput passes do not prove those gates.

Preview retains at most two immutable native source contexts, including idle contexts
between alternating clip edges. Idle lanes close ready/consumer deliveries and invalidate
their generations; reuse remaps exact time without a new worker or decoder cache budget.
Evict idle contexts before a third context or exceeding the existing 16 MiB transfer
reservation. All contexts appear in decoded-cache/ownership diagnostics and dispose on
snapshot/tier/context release. Original-grid export evaluation is unchanged. Source and
frame cache keys serialize structured identities, including purpose/raster, so arbitrary
valid opaque IDs cannot collide through separator characters.

Two native/two Docker initial matrices pass unchanged quality/frame/radius/resource/interaction thresholds; previous raw failures remain preserved. Current regression: 6 tooling, 111 unit/integration tests in 22 files, 84 development +84 production browser tests natively and in Docker. Full original M6 scope and subsequent changing-media/audio/long-session/application/performance validation remain required. Never automatically merge or begin M7.
