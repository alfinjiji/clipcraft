# Creator-First master roadmap

Current M6 gate: owner-approved full implementation is local and under final native/
Docker qualification after all four initial source-raster matrices passed. See
[application status](../implementation/MILESTONE_6_APPLICATION_STATUS.md). The completed
native long study passes; Docker long study and final regressions are pending. M5 is
merged on main at `81fd340`. Historical stop/proposal statements below retain their
original stage and are superseded by the latest approved refinement. No automatic
merge, M7, release or universal device support is authorized.


Latest M6 follow-up: the owner approved bounded decode/render overlap. [Four repeated cloud matrices](../implementation/MILESTONE_6_OVERLAP_STATUS.md) retain one native failure and three passes; full M6 stays stopped. [Selected-grid source-raster refinement](../implementation/MILESTONE_6_SOURCE_RASTER_PROPOSAL.md) is proposed for review. Browser-first remains the accepted direction; optional cloud export is future scope, not an implemented or mandatory service.

Status: owner-approved **development order**, not implementation approval for later milestones. M4 video/audio export and M4.1 tooling are merged; M5 image/title/manual-caption PR #10 is merged at `81fd34049fda6970ca49cdac505785ab4ff30388`, including its CI correction. Fresh native and Docker baseline gates pass on that main commit; see [M6 architecture plan](../implementation/MILESTONE_6_PLAN.md). The owner approved M6 subject to feasibility gates. The CPU prototype and approved [WebGL2 amendment](../implementation/MILESTONE_6_REVISED_ARCHITECTURE.md) fail throughput on the software-GPU host; full implementation paused at that historical hardware gate. The owner subsequently accepted [adaptive software preview/full-quality export](../implementation/MILESTONE_6_ADAPTIVE_ARCHITECTURE.md); [cloud results](../implementation/MILESTONE_6_ADAPTIVE_STATUS.md) pass native but fail mandatory Docker changing-media capacity. Full scope remains stopped; [bounded decode/render overlap](../implementation/MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) is proposed for approval. If no GPU cloud host is provided, the owner authorized headed desktop Chrome on the user’s system GPU as the default; see [local qualification](../development/M6_LOCAL_GPU_QUALIFICATION.md). See [current GPU findings](../implementation/MILESTONE_6_WEBGL_STATUS.md). See [M6 measured status](../implementation/MILESTONE_6_STATUS.md). See [M5 plan](../implementation/MILESTONE_5_PLAN.md), [M5 evidence](../implementation/MILESTONE_5_STATUS.md), [M4 evidence](../implementation/MILESTONE_4_STATUS.md), [handoff](../implementation/AI_HANDOFF.md), [historical roadmap](../implementation/ROADMAP.md) and [ADRs](../decisions/README.md). No automatic merge or M7 work is authorized.

Approved sequence: **M5 → M6 → M7 → M8 → M9 → M10 → M13 → M11 → M12 → M14**. M13 intentionally precedes M11/M12; IDs are stable labels, not numeric execution sorting. This sequence supersedes the old M5–M7 grouping in the historical roadmap. Do not renumber historical evidence or erase ADR rationale.

Every milestone begins with owner authorization, a clean latest-main audit/baseline and a bounded vertical-slice plan. Every enabled edit must pass command/history/persistence plus shared preview/export qualification. Unsupported content blocks success; no fake progress/assets, silent codec/audio substitution, or assertion relaxation. Commit on its feature branch; publishing/merging requires explicit approval. M5 has its own recorded owner approval; M4.1 alone did not authorize it.

Estimates below are provisional **single-engineer person-weeks including QA/docs**, not deadlines or commitments. Re-estimate after each feasibility spike and acceptance-scope review. AI is optional, browser-first and user-initiated. Models/weights require separate license, privacy, download, hardware and quality approval; existing browser-only and per-file conversion-consent preferences remain in force. No backend, paid API or mandatory GPU service is approved.

## M5 — Text, Images & Captions

**Objective:** Finish creator essentials: still-image overlays, static titles and manually authored/imported captions.

**User-facing functionality:** Image import/place/trim/transform; editable titles; manual caption segments and validated SRT/VTT import/export; accessible property editing, undo/redo and save/relink.

**Technical design:** Introduce an explicit text/caption document model and a shared font/layout evaluator. Inspect bounded raster inputs off the UI thread; validate selected fonts and use the identical layout/composition in preview and export. Keep caption editing independent of speech recognition.

**Affected packages:** project-schema, editor-core, media-engine, rendering; web media/text/caption features.

**Dependencies:** Merged M4.1 tooling, qualified M4 export and an owner-approved vertical-slice/font-license plan.

**Data schema implications:** M5 introduces schema v2 with validated v1 migration, explicit text/caption variants and group styles. Opening v1 alone does not persist v2; an explicit save/content edit does. Native/font resources remain outside manifests.

**Preview/export integration:** Every supported title/image/caption must render identically at sequence and export scale; missing fonts/images block rather than substitute silently.

**Performance constraints:** Bound image dimensions/cache bytes and caption segment/font counts; measure sixty-second two-video/four-audio plus title/image workload before expanding concurrent limits.

**Testing strategy:** Owned alpha/checkerboard/oriented image fixtures and a licensed font; text metrics/wrapping/reference pixels, caption boundary and SRT/VTT corruption tests; command inverses/save/load/relink, preview/export independent decode, keyboard/focus.

**Definition of Done:** The original PRODUCT image/static-title acceptance scenario passes with faithful exported titles, images and manually timed captions; all gates pass and limits/licenses are recorded.

**Out of scope:** AI transcription, text animation, advanced typography, unqualified font substitution and arbitrary SVG/HTML execution.

**Risks and blockers:** Font shaping/platform differences, alpha/color handling, schema migration and caption-file untrusted inputs; unavailable fonts remain actionable errors.

**Estimated effort:** 3–5 engineer-weeks, including qualification; first slice should be static title plus image parity.

## M6 — Transitions, Filters & Effects

**Objective:** Make ordinary creator polish reliable and export-faithful.

**User-facing functionality:** A small approved transition set, basic color/filter controls and a limited original effects library; handles/overlap validation and clear unsupported-operation feedback.

**Technical design:** Typed effect descriptors with deterministic evaluation order. Define transition source handles and cross-track overlap explicitly in core. Begin with qualified Canvas/CPU effects; introduce GPU paths only after paired reference and fallback qualification.

**Affected packages:** project-schema, editor-core, rendering, media-engine; web transition/effect/property features.

**Dependencies:** M5 render graph/font/image parity; owner approval for the initial effect set and any GPU redesign.

**Data schema implications:** Version effect IDs/parameters and transition edges; reject unknown descriptors. Migrate prior documents without adding effects; no opaque executable shaders in saved data.

**Preview/export integration:** Share effect/transition evaluation and color rules in both paths; export preflight blocks an unavailable effect instead of dropping it.

**Performance constraints:** Limit simultaneous effects/transition surfaces and reuse bounded buffers; measure GPU/native memory separately from application caches.

**Testing strategy:** Exact overlap/handle/source mapping and inverse tests; start/mid/end transition reference frames; filter identity/clipping/color tests, GPU context-loss/cancel paths, independent decoded export parity.

**Definition of Done:** Each enabled effect/transition has known limits, persisted undoable controls, qualified preview/export and failure cleanup; ordinary no-effect M4 output remains equivalent.

**Out of scope:** An unlimited effects marketplace, plugin execution, advanced masks, HDR grading and variable-speed/reverse.

**Risks and blockers:** Color conversion, backend divergence, transition handles across short clips and GPU context loss.

**Estimated effort:** 3–5 engineer-weeks for a small named set; additional effects are separately estimated.

## M7 — Keyframes & Animation

**Objective:** Let creators animate existing supported properties accurately.

**User-facing functionality:** Keyframes for position/scale/rotation/opacity and selected effect parameters; numeric/keyboard curve editing, copy/remove keyframes and restrained presets.

**Technical design:** Use exact sequence-frame key times and typed interpolation with explicit hold/linear/easing rules. Evaluate immutable parameter curves in the shared compositor; commands atomically validate keys and property ranges.

**Affected packages:** project-schema, editor-core, rendering; web keyframe/property timeline UI.

**Dependencies:** M6 stable typed properties and M5 layout; owner-approved interpolation and time-remapping boundaries.

**Data schema implications:** Add bounded versioned keyframe curves keyed to supported properties; define behavior under trim/move/split/duplicate and migrations. Preserve integer frame ownership and rational source time.

**Preview/export integration:** Identical parameter values at the same rational time; no independent React animation or wall-clock CSS for exported content.

**Performance constraints:** Bound keys per property/clip and visible widgets; cache evaluation by immutable revision without floating-point accumulation.

**Testing strategy:** Interpolation endpoints/half-open intervals, split/trim/undo/save/load invariants, sampled animated reference frames across export-FPS conversion, accessible keyframe editing and cancellation.

**Definition of Done:** Keyframe edits survive history/persistence and decoded exports reproduce all supported interpolation rules with documented tolerances.

**Out of scope:** Motion tracking, arbitrary scripts, unqualified physics, reverse or variable speed and complex character rigs.

**Risks and blockers:** Keyframe ownership when clips are split/trimmed and discontinuities at boundary keys.

**Estimated effort:** 2–4 engineer-weeks for the initial property set.

## M8 — Advanced Audio

**Objective:** Make dialogue/music editing practical while preserving deterministic mixes.

**User-facing functionality:** Bounded waveform display, clip envelopes and selected normalization/ducking/EQ tools; explicit metering/clipping feedback and editable results.

**Technical design:** Worker analysis stores bounded derived caches outside authoritative source bytes. Version audio processors and their exact offline/live evaluation contract; CPU-first qualified algorithms with explicit latency/state and cancellation.

**Affected packages:** project-schema, editor-core, media-engine, rendering; web waveform/audio features.

**Dependencies:** M7 curve semantics, existing absolute 48 kHz stereo mixer and an owner-approved processor set.

**Data schema implications:** Version processor/envelope settings; never serialize AudioNodes or native buffers. Derived waveforms/meters may be evicted and regenerated; preserve old gain/fade defaults.

**Preview/export integration:** The same gain/processor order and state policy for preview/export; delayed processors require a documented compensated timing contract.

**Performance constraints:** Bound analysis windows/PCM caches; keep large originals streamed and processing off the UI thread. Measure four-source playback/export and audio-context underruns.

**Testing strategy:** Owned impulse/sine/noise fixtures; channel/resampling/onset/ducking/EQ response, chunk-size invariance and no growing drift; waveform cancellation/quota/recovery, history/persistence and independent exported PCM.

**Definition of Done:** Supported audio controls produce measured results in preview and export, survive undo/save/load, retain continuity and clean up resources.

**Out of scope:** A full DAW, arbitrary VST plugins, surround/spatial formats or silently removing clipping/unsupported audio.

**Risks and blockers:** Stateful filter chunk seams, latency compensation, normalization interpretations and memory on large files.

**Estimated effort:** 3–5 engineer-weeks for a limited processor set and waveforms.

## M9 — AI Auto Captions

**Objective:** Offer optional automatic speech transcription with user-controlled results.

**User-facing functionality:** Explicit model download/run/cancel, editable timed caption suggestions and confidence/limitations; selected language qualification and local manual fallback.

**Technical design:** Browser-first worker/Wasm inference behind a versioned job adapter; qualify CPU-first speech recognition and separately audit model weights/licenses. User initiates downloads and applies suggestions through normal caption commands. No automatic media upload.

**Affected packages:** media-engine analysis/job adapters, editor-core caption commands, project-schema, rendering; web caption/model UI.

**Dependencies:** M5 manual captions plus M8 qualified audio extraction; explicit owner approval of model/license/download size and measured browser feasibility.

**Data schema implications:** Persist validated accepted caption segments and optional provenance; keep models/tensors/temporary PCM outside documents. Treat generated strings/timestamps as untrusted.

**Preview/export integration:** AI creates editable caption data, not a separate visual path. Burn-in and caption-file export use the same M5 boundaries/font layout.

**Performance constraints:** Bound audio chunks/tensors/model residency, report CPU/RAM/download size; browser-only two-GiB originals do not imply two-GiB inference buffers.

**Testing strategy:** Licensed multilingual/noise fixtures, timed word/segment accuracy with declared metrics, malformed output rejection, download consent/cancel/retry, save/history and caption export parity.

**Definition of Done:** A qualified optional local model produces usable editable captions with measured accuracy/time/memory; manual editing remains available and every accepted caption exports correctly.

**Out of scope:** Mandatory accounts/cloud APIs, automatic uploads, automatic model downloads or universal-language accuracy claims.

**Risks and blockers:** Browser Wasm/model memory, model redistribution licenses, language accuracy and unavailable CPU performance; feasibility failure is a blocker, not fabricated progress.

**Estimated effort:** 1–2 engineer-weeks qualification, then 3–6 implementation weeks if feasible.

## M10 — AI Smart Editing

**Objective:** Turn analysis into transparent editable suggestions.

**User-facing functionality:** Approved silence/cut/scene suggestions, selectable highlights and an explicit review/apply action; undo every accepted change.

**Technical design:** Prefer deterministic worker analysis where it meets the need; add optional licensed inference only for a measured benefit. Produce validated proposed command batches against a known revision, with reasons and stale-revision rejection.

**Affected packages:** media-engine analysis, editor-core batch commands, project-schema; web suggestion review. Rendering uses normal resulting edits.

**Dependencies:** M9 optional inference/job policy, M8 audio analysis and stable core source mapping; separately approve each suggestion type.

**Data schema implications:** Store accepted edits as ordinary clips/commands; keep transient scores outside the project unless bounded provenance is deliberately added. No competing AI timeline model.

**Preview/export integration:** Suggested edits preview through the normal evaluator; accepted edits export exactly as manual edits.

**Performance constraints:** Chunk analysis and cache by content identity; cancel stale jobs and cap proposals. Measure background analysis effects on UI/playback.

**Testing strategy:** Owned scene/silence fixtures, exact trim/cut mappings, false-positive/quality measurements, atomic undo/apply, stale revisions, malformed proposals and independent resulting exports.

**Definition of Done:** Users can inspect, accept/reject and undo measured suggestions without altering originals or weakening manual editing.

**Out of scope:** Unreviewed autonomous timeline edits, remote analysis by default, promised virality and universal semantic understanding.

**Risks and blockers:** False positives, boundary accuracy, model/license cost and suggestion quality on varied content.

**Estimated effort:** 2–3 engineer-weeks qualification plus 3–5 for an approved suggestion set.

## M13 — Templates & Creator Tools

**Objective:** Package proven features into reusable original creator workflows.

**User-facing functionality:** Safe reusable title/caption/effect layouts, project presets, replaceable media placeholders, creator aspect presets and an explicit template preview/apply flow.

**Technical design:** Declarative versioned templates reference approved existing features; validate every reference/limit before applying one atomic command transaction. Original/licensed assets only; lazy bounded previews and no template JavaScript.

**Affected packages:** project-schema template contracts, editor-core application commands, media-engine asset resolution, rendering; web template/preset UI.

**Dependencies:** M5–M10 qualified primitives; approved asset/font/model licenses and template version/compatibility policy.

**Data schema implications:** Separate template schema from project schema; materialize accepted templates into ordinary project content. Missing assets/fonts/features block apply/export or require explicit repair.

**Preview/export integration:** Template preview and final export use the existing evaluator; placeholders never become fabricated user media.

**Performance constraints:** Bound template bytes/items/preview jobs, validate archives before any future bundling, and avoid eager large asset downloads.

**Testing strategy:** Malformed/prototype-key/reference rejection, template migrations, exact substitution/undo/save/load, missing media/font recovery and sampled preview/export parity.

**Definition of Done:** A small owned template set applies safely, remains editable and produces faithful output with full provenance/compatibility evidence.

**Out of scope:** A marketplace, paid assets, arbitrary scripts, remote project fetches or silent placeholder substitution.

**Risks and blockers:** Template/feature version drift, licensing/redistribution and unsafe archive inputs.

**Estimated effort:** 2–4 engineer-weeks for the first reusable set.

## M11 — AI Video Generation

**Objective:** Investigate optional generated media without weakening the editor foundation.

**User-facing functionality:** Only after feasibility approval: explicit prompt/model/job/cancel controls and real generated media imported for normal editing, with provenance and licensing information.

**Technical design:** Begin with a browser-only feasibility spike using licensed models and bounded local worker jobs. Record real CPU/GPU/Wasm requirements and output quality. If not feasible, stop and request a separately approved architecture option; no automatic companion/cloud service or paid dependency.

**Affected packages:** media-engine optional generation adapter and import validation; web job/provenance UI. Core/rendering operate on ordinary verified media.

**Dependencies:** M13 reusable creator primitives, M9 model policy and explicit generation/model/hardware authorization; basic editing never depends on it.

**Data schema implications:** Generated bytes become actual assets via the same verified import path; persist bounded provenance only after schema review. No tensors/native resources in manifests.

**Preview/export integration:** Generated clips pass normal decode/color/timing checks and share preview/export rules; generation failure creates no fake asset.

**Performance constraints:** Measure model download/RAM/VRAM/CPU, duration/resolution/queue limits and cancellation; no claim of laptop-scale full generation before actual evidence.

**Testing strategy:** Model/weight license and provenance audit, deterministic owned prompt qualification with actual decode, quota/cancel/recovery, generated-asset identity and edited export parity.

**Definition of Done:** First the feasibility decision passes owner review; if implemented, every success is real decoded output with recorded quality/resource limits and optional operation.

**Out of scope:** Mandatory cloud/GPU subscriptions, hidden media transfers, universal realism, model adoption without approval and unaudited pretrained weights.

**Risks and blockers:** Browser memory/GPU availability, huge downloads, licenses/content rights and unsuitable CPU speed; a documented blocker is an acceptable research finding but not a shipped feature.

**Estimated effort:** 2–4 engineer-weeks feasibility; implementation estimate follows measured results, provisionally 4–10+ weeks.

## M12 — Performance & Scale

**Objective:** Expand demonstrated capacity without reducing correctness.

**User-facing functionality:** Measured smoother large-project editing, faster seeking/export and explicit qualified input/project envelopes; consent-based browser-local editing copies only where approved.

**Technical design:** Profile the existing engine first. Optimize visible timeline virtualization, decode/cache/job reuse and bounded scheduling; qualify GPU/Wasm paths only against exact shared composition/mix references. Proxies require per-incompatible-file consent and original/source mapping retention.

**Affected packages:** web timeline/transport, editor-core queries, media-engine caches/I/O/jobs, rendering; schema only for explicitly required proxy metadata.

**Dependencies:** Qualified earlier creator features and representative owned camera/long-project corpus; each limit increase requires evidence and owner review.

**Data schema implications:** Preserve existing exact mappings and original identities; derived caches remain evictable. Any proxy descriptors need versioned source linkage and migrations.

**Preview/export integration:** Optimization must retain feature parity, strict timing, color/audio fidelity and cleanup. Export uses originals unless an explicit qualified policy says otherwise.

**Performance constraints:** Record actual two-GiB I/O versus compressed decode, 4K/long-duration throughput, peak native/browser/GPU memory, p95 interactions, drops/underruns and cancellation on declared hardware.

**Testing strategy:** Baseline/comparison workloads, repeated open/play/export/cancel soak, long source/frame/sample timing, quota/recovery, cross-browser/camera tests and all existing strict regressions.

**Definition of Done:** Named capacity envelopes improve measurably with no correctness regressions or monotonic retained-resource growth; publish limitations and benchmark recipes.

**Out of scope:** Unlimited codecs/size promises, relaxed synchronization/color limits or required native services without approval.

**Risks and blockers:** Native memory opacity, browser scheduling, proxy drift/color changes and unstable shared CI timing.

**Estimated effort:** 1–2 engineer-weeks profiling, then 4–8 optimization/qualification weeks for a bounded target.

## M14 — Open-Source Public Beta

**Objective:** Release an honest reproducible editor with supportable limits.

**User-facing functionality:** Beginner native/Docker setup, creator tutorials, accessible workflows, recovery guidance, declared browser/codec support and feedback/issue reporting.

**Technical design:** Audit licenses/assets/model distribution, security of all external inputs and release artifacts. Reproducible clean installs/builds, documented handoff/release gates and versioned migrations; optional features remain optional.

**Affected packages:** All implemented packages/app, developer tooling, docs and CI/release metadata; no unnecessary backend.

**Dependencies:** Owner-approved delivered earlier slices, M12 qualified capacities and the full PRODUCT MVP scenario; optional AI may remain explicitly unavailable if feasibility failed.

**Data schema implications:** Freeze/version public manifest contracts, maintain migration fixtures and reject unsupported future versions safely. Backups never imply bundled originals.

**Preview/export integration:** Full regression matrix independently decodes outputs for every enabled feature/profile; accessibility and real creator workflows accompany automated checks.

**Performance constraints:** Published budgets tie to measured devices/source profiles, including memory and local storage; no generalized professional/unlimited guarantees.

**Testing strategy:** Fresh-machine native/Docker reproduction, declared browser matrix, real-media/full-workflow parity, a11y keyboard checks, fuzz/corruption/quota/migration, license/security audit and regression/soak.

**Definition of Done:** Owner signs off evidence, licenses, known limits and release notes; public artifacts contain no private media/secrets and a clean tested main commit is recorded.

**Out of scope:** Paid infrastructure, undisclosed analytics/media uploads, support for unqualified features and a public release without approval.

**Risks and blockers:** Maintenance bandwidth, codec/platform differences, dependency/model security and premature release claims.

**Estimated effort:** 2–4 engineer-weeks hardening/release preparation after prerequisite delivery.

## Shared milestone exit and handoff

Record exact commit/browser/tool versions, fixture provenance, commands/results, resource ownership and measured limits in STATUS. Run typecheck, lint/formatting, unit/integration, build and both complete browser suites; independently decode real export evidence for new supported features. Investigate failures, never hide them with skips/retries. Keep Docker codec evidence separate from host/GPU/physical playback claims. Maintain native editing without containers.

Update product/render/media contracts when behavior changes; add a numbered ADR for significant decisions and migrations. Update the small [AI handoff](../implementation/AI_HANDOFF.md) with latest verified main, active branch, remaining blockers and exactly the next authorized action. Approval of this roadmap order is not approval to jump to AI, expand codec support, adopt models, publish or merge.


## Latest M6 source-raster gate

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](../implementation/MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Two native/two Docker initial matrices pass unchanged quality/frame/radius/resource/interaction thresholds; previous raw failures remain preserved. Current regression: 6 tooling, 111 unit/integration tests in 22 files, 84 development +84 production browser tests natively and in Docker. Full original M6 scope and subsequent changing-media/audio/long-session/application/performance validation remain required. Never automatically merge or begin M7.
