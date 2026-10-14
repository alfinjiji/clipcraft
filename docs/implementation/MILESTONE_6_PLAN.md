# M6 architecture plan — Transitions, Filters & Effects

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Latest owner-approved amendment: [adaptive software preview/full-quality export](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md). [Cloud feasibility results](MILESTONE_6_ADAPTIVE_STATUS.md) pass native but fail mandatory Docker changing-media capacity; full implementation is still stopped. [Decode/render overlap](MILESTONE_6_DECODE_PIPELINE_PROPOSAL.md) is proposed for review, not approved or implemented. Original feature/schema/timeline scope remains required.

Historical first-CPU gate (superseded by the approved source-raster refinement): **full implementation was paused after the first CPU feasibility gate failed**. The owner approved this plan subject to its feasibility/correctness/performance/resource gates, instructed a fresh baseline, and required a stop and revised proposal if feasibility failed. Branch `feature/milestone-6-effects-transitions` was created from reverified main after all mandatory baseline checks passed. Only an isolated qualification prototype exists. The subsequent [WebGL2 amendment](MILESTONE_6_REVISED_ARCHITECTURE.md) was approved but its isolated software-GPU study also fails throughput; see [current GPU status](MILESTONE_6_WEBGL_STATUS.md). [CPU status](MILESTONE_6_STATUS.md) preserves this original plan's failed backend measurements. The owner subsequently authorized a qualification-only draft PR while hardware evidence is pending; full-feature publication, M7 and automatic merge remain blocked.

## 1. Verified foundation and baseline

Latest remote main inspected and checked out: **`81fd34049fda6970ca49cdac505785ab4ff30388`**, the merge of M5 [PR #10](https://github.com/alfinjiji/clipcraft/pull/10). GitHub reports PR #10 merged; its corrected head `ad11bf6` is an ancestor of main. Main's native `checks` and `developer-tooling` CI jobs pass. Main and that corrected M5 head have identical tracked trees. The checks below nevertheless ran afresh on the merge commit.

Read AGENTS, [Creator-First roadmap](../roadmap/CREATOR_FIRST.md), [AI_HANDOFF](AI_HANDOFF.md), README, PRODUCT, SYSTEM, TIMELINE, PROJECT_FORMAT, RENDERING, TESTING and the M4/M5 contracts. Some current-status prose still describes M5 as unmerged; actual Git/GitHub state takes precedence. Historical milestone evidence and the superseded roadmap grouping remain historical.

| Baseline gate on verified main | Result |
| --- | --- |
| `make setup format-check check` | Locked installation, source/Compose formatting, tooling **6**, strict typecheck, lint/import boundaries, units/integration **69 in 16 files**, build, development **84 (3.7 min)** and production **84 (2.0 min)** browser tests pass |
| `make docker-build docker-up` | Pinned image build and actual HTTP health pass |
| Native Chromium against Docker dev: `node scripts/smoke-dev.mjs` | Empty editor, actual bind-mount HMR, secure context and OPFS pass |
| `make docker-test` | **69** fresh unit/integration tests pass |
| `make docker-build-production` | Validation stage executes typecheck/lint/format, tooling **6**, units **69** and build successfully |
| `make docker-test-e2e` | Full development **84 (3.5 min)** and production **84 (2.0 min)** browser tests pass |
| `make docker-down` | Task containers stopped; volumes retained |

Node **24.13.1**, npm **11.8.0**, Playwright **1.64.0**, Chromium **156.0.8078.4**; native FFmpeg **7.1.5**, Docker FFmpeg **5.1.9**. Browser suites include real-media exports and independent FFmpeg pixel/PCM verification. No skips, retries or relaxed assertions.

Cloud-only configuration: npm uses a writable workspace cache; Docker's supported `DOCKER` override supplies the existing proxy CA through temporary build-secret/read-only mounts and a Compose override outside the checkout. Repository Makefile, Dockerfile, dependency declarations, lockfile and application files are unchanged. The first installation attempt failed on the read-only default npm cache before application checks ran; the cache override corrected that prerequisite. No application baseline gate failed. Valid dependency layers were reused; the validation stage and runtime suites executed. Logs are local setup artifacts, not committed media/evidence.

This is fresh development/readiness evidence, not a new headed hardware-performance qualification. M5's recorded warm-seek P95 **209.7 ms** exceeds the proposed 200 ms target; an earlier cleanup-seek timeout remains disclosed. M6 must measure its own cost.

## 2. Actual code integration points

| Existing implementation | What M6 must preserve or extend |
| --- | --- |
| `project-schema/src/model.ts`, `validation.ts`, `time.ts` | Strict schema v2, exact rational time, half-open clips, normal-rate source mapping, validated v1 migration, text/caption variants and sequence caption groups |
| `editor-core/src/timeline.ts`, `history.ts` | Same-track collision rejection; linked A/V moves/trims/splits; immutable commands; sequence branch patches; 100-transaction/8 MiB history |
| `rendering/src/evaluator.ts` | `visualPlanAt` evaluates exact time; `compose` applies crop/fit/transform/opacity in track order; `audioChunk` is shared by preview/export |
| `rendering/src/playback.ts` | AudioContext master clock, generation cancellation, bounded lookahead, strict final-draw freshness, explicit pause reasons |
| `rendering/src/export.ts`, app export worker | Immutable snapshot, exact 30 FPS output sampling, preflight, awaited encoder writes, sample padding, real progress and cancellation cleanup |
| `rendering/src/static-visuals.ts`, `text.ts`, app static worker | Verified fonts, original image identity, shared text layout, owned bitmap clones and bounded static cache |
| `media-engine/src/decoder.ts`, preview port/worker | Original versus scaled decoding, two native video cursors, actual presentation timestamps, explicit resource disposal |
| `media-engine/src/repository.ts`, workspace store | Current/prior snapshots, CAS, migration pending until explicit save/edit, autosave and verified original-byte relink |
| App timeline, PropertiesPanel, MediaPanel | Existing real controls and shortcuts; Transitions/Effects/Filters are currently unavailable placeholders |

Two important gaps: export's concurrency preflight currently samples clip boundaries only, and repository migration warnings check specifically for schema version 1. M6 must add transition-window boundaries to preflight and generalize migration reporting for both old versions.

## 3. Proposed M6 scope

Implement the complete requested bounded set:

- Linear crossfade, smooth dissolve, fade-to-black, visual clip fade-in and fade-out.
- Brightness, contrast, saturation, blur, four original reusable color presets and intensity.
- Add/remove, enable/disable, property reset and reset all M6 visual effects.
- Real inspector/timeline feedback, history, save/reopen and shared preview/export.
- Video, PNG/JPEG, static titles and captions as visual participants.

All are visual operations. Linked or separate audio retains its current clip intervals, source mapping, volume/mute/fades and sample mixer. A visual transition does not introduce an audio crossfade or extend audio into video handles. Advanced audio is M8.

No new npm/runtime dependency, backend, paid service, mandatory GPU or separate preview/export effect algorithm is proposed.

## 4. Schema v3 and effect descriptors

Introduce **project schema v3**. Retain authoritative strict v1 and v2 validators/models for migration. Add required `Sequence.transitions: Transition[]` and a typed `visualEffects` field: fixed slots on video/image/text/caption clips, null on audio clips.

The slots are `preset`, `brightness`, `contrast`, `saturation`, `blur`, `fadeIn`, `fadeOut`. Each is null or an exact-key descriptor with `version: 1`, `enabled` and bounded typed parameters. Slots give deterministic order and prohibit duplicate/arbitrarily reordered operations. They are not an executable plugin graph. Disabled descriptors retain their values; unknown kinds/versions/keys are rejected even when disabled.

| Slot | Parameters and bounds | Identity/default |
| --- | --- | --- |
| Brightness | Integer amount −100…100; additive encoded-sRGB offset amount/100 | 0 |
| Contrast | Integer amount −100…100; factor 1 + amount/100 about 0.5 | 0 |
| Saturation | Integer percent 0…200 | 100 |
| Blur | Integer radius 0…24 sequence pixels | 0 |
| Preset | `warm`, `cool`, `mono`, `vivid`; integer intensity 0…100 | Intensity 0 |
| Fade-in/out | Signed integer clip-local ramp start; positive integer duration; fixed directional linear gain | Null |

New fades are anchored to their respective clip edges. Signed starts exist only to preserve a continuing ramp through split/trim operations; they do not enable arbitrary M7 keyframes. Safe-integer/time bounds apply to both ramp endpoints. At most seven bounded slots per visual clip.

Presets are immutable version-1 recipes expressed with integer basis points:

| Preset | RGB offsets | Contrast factor | Saturation factor |
| --- | --- | --- | --- |
| Warm | R +0.04, G 0, B −0.04 | 1.04 | 1.08 |
| Cool | R −0.03, G 0, B +0.04 | 1.02 | 0.95 |
| Mono | None | 1.04 | 0 |
| Vivid | All +0.015 | 1.12 | 1.25 |

The preset result is mixed with the original color by intensity, followed by manual adjustments. These are creator looks, not calibrated camera/HDR grading or remote LUTs. Applying a preset does not destroy editable manual settings.

`Transition` has `id`, `version: 1`, `enabled`, `trackId`, `fromClipId`, `toClipId`, `kind` (`crossfade`, `dissolve`, `fade-to-black`) and `durationFrames`. Its cut is derived from the endpoints, not redundantly stored. IDs are unique within a sequence; one descriptor per cut. Bound the array to possible adjacent edges within the existing clip limit; export still permits only 500 clips.

Loading v1/v2 first validates that complete old document, then adds neutral effects and empty transitions in memory, preserving IDs, assets, timings, links, revisions and caption styles. No effects are synthesized. Opening does not queue a write. Explicit save/content edit writes v3 through existing CAS and retains the prior snapshot. Update current/prior/backup/restore migration reporting together. No IndexedDB version/store change or lossy downgrade. Older apps cannot read v3; show that consequence before saving.

## 5. Transition timing, handles and layer semantics

### 5.1 Cut-centered virtual overlap

Keep ordinary clip intervals non-overlapping. A paired transition joins **adjacent visual clips on the same track**, with A.end = B.start = C. Cross-track pairs, gaps, arbitrary within-track overlaps and missing endpoints are rejected.

For integer duration D:

- 2 ≤ D ≤ floor(2 × sequence FPS), bounded by the adjacent clip durations.
- L = floor(D/2), R = D − L.
- Window is **[C − L, C + R)**. The extra frame of an odd duration goes after the cut.
- Require L ≤ A.duration and R ≤ B.duration; a clip's incoming/outgoing transition windows cannot overlap.
- Transition edits never change clip placement, durations, sequence extent, unrelated tracks or source offsets.

Crossfade/dissolve evaluate both visual sources inside this window, using the existing exact mapping `sourceIn + (time − clipStartTime) × rate`, including virtual handles outside the assigned interval. Video requires **A trailing handle ≥ frameTime(R)** and **B leading handle ≥ frameTime(L)** within the actual selected stream coverage. Check with rational comparisons before decoding. Images/text/captions extend their unchanged static content and require no temporal media handle.

Missing handles produce an actionable rejection identifying the endpoint and frame requirement. No repeated/frozen terminal frame, invented source, automatic trim or ripple fallback. Users may explicitly trim/place clips with existing commands before adding a transition.

Example at 30 FPS: A is timeline [0,75), source [0,2.5) in a 3-second original; B is [75,150), source [0.5,3) in another 3-second original. D=15 gives [68,83), requiring seven incoming and eight outgoing handle frames. Both sources remain within their real coverage; sequence length stays 150 frames.

### 5.2 Blend definitions

Let p = (exact time − window start)/(window end − window start), bounded to [0,1], converted to a numeric pixel weight only after exact time evaluation.

- **Crossfade:** premultiplied RGBA result = (1−p)A + pB.
- **Dissolve (smooth):** same blend using weight p²(3−2p). UI describes its easing; this is a smooth opacity dissolve, not a noise/luma matte.
- **Fade-to-black:** before C, interpolate A toward opaque sequence-sized black using (time−start)/L; at C show opaque black; after C interpolate black toward B using (time−C)/R. It needs no extended video source handles because each clip is sampled only on its own side.

The result replaces the two endpoint instructions once at their track's z-position, then composites source-over onto lower tracks. A naive pair of half-opacity source-over draws is prohibited: it darkens an opaque midpoint and leaks the lower layer. Black is applied to this track's sequence area; upper title/caption tracks remain visible. A whole-project blackout requires a deliberate upper-track black visual in a later supported workflow.

At window start the result equals A, at the exclusive end ordinary B resumes. Odd duration crossfade/dissolve has cut weight L/D, not an invented exactly-half timestamp. Fade-to-black is exactly black at the cut even for odd durations.

Each endpoint retains its own crop, fit, transform, opacity, color settings and blur before pair blending. Reject enabled clip-fade ramps that intersect a participating transition window; offer explicit disable/remove-and-add as one undoable batch. Do not silently suppress or double-apply a fade.

Hidden tracks suppress their transition. An edge is inactive if either endpoint is disabled; remaining clips render only within their normal intervals. Retain the descriptor and show the reason. Enabling again revalidates handles and capability limits.

### 5.3 Runtime and editing invariants

Count every contributing source, including virtual handles, in the existing **two video/four static** limit. Multiple transitions are possible only within those limits and the memory budget; process pair operations serially with reusable surfaces. A video/video crossfade consumes both video slots, so another concurrent video requires an explicit timeline change or is rejected. Fade-to-black has only one video contribution on each side.

Preflight all clip boundaries, transition starts/ends/cuts and relevant fade endpoints, including interior rational samples where contribution count changes. A transition cannot render endpoint clips twice.

Moves/trims that break adjacency, handle coverage or fade/window invariants fail atomically. UI can offer an explicit batch to remove the affected edges and perform the edit. Delete/remove-track prunes directly attached transitions in the same undo transaction and reports the count. Split remaps an external incoming edge to the left fragment and outgoing edge to the right fragment; reject if the preserved window no longer fits. No transition is created at a new split. Duplicate copies clip-local effects with new clip IDs but does not copy edges to unrelated neighbors. All cases retain linked A/V edit rules and locks.

## 6. Frame-exact clip fades and edit behavior

For local time x in sequence-frame units, start a, duration d:

- Fade-in gain = clamp((x−a)/d, 0, 1).
- Fade-out gain = 1 − clamp((x−a)/d, 0, 1).
- Final clip alpha = image alpha × transform opacity × fade-in gain × fade-out gain.

Active fade intervals on the same clip cannot overlap. Null/disabled fades contribute unity. A newly added D-frame fade-in has zero gain at the first frame and reaches unity at local frame D; a fade-out reaches zero at the exclusive clip end. A one-frame fade is therefore a defined abrupt ramp, not a fabricated extra frame.

Split preserves the original envelope: keep applicable ramps on fragments and subtract the split offset from right-fragment ramp starts. Remove only portions whose gain is identically one over the fragment; keep a constant-zero contribution if required to preserve output. Left trimming translates ramp starts by the same local offset; right trimming preserves them. Extending a clip preserves its existing ramp intent. Inspector offers explicit **Re-anchor fade to this edge** and duration changes, rather than silently restarting/repositioning a retained fade. Pure tests compare pre/post edit gain at every surviving rational sample.

Fade durations/starts and transition windows are validated together. Changes to one never silently alter the other. Resets are ordinary undoable commands. Visual fades reveal underlying content; they look black only when the underlying composition is black. They never change audio fades.

## 7. Shared composition and effect processing

### 7.1 Evaluation order

Compile exact time into ordered single-clip or paired-transition instructions. For each visual:

1. Resolve real video/image or verified shared text/caption raster.
2. Apply existing orientation normalization, crop, fit, scale, rotation and translation into a transparent sequence-space layer.
3. Apply preset → brightness → contrast → saturation → blur.
4. Apply transform opacity and the exact fade envelope once.
5. Blend transition endpoints in premultiplied RGBA when present.
6. Composite in track order over the sequence background.
7. Apply final preview letterbox/downscale or export output-size conversion.

Color operations use encoded SDR sRGB RGB values, not a claim of linear-light/HDR grading. Saturation uses fixed 0.2126/0.7152/0.0722 luminance weights. Clamp after each documented color stage, preserve alpha, and define half-up quantization. Blur version 1 is a separable tent kernel implemented by two bounded sliding-window box passes per axis, with transparent-zero extension and premultiplied channels. Radius 0 is identity. It is not silently replaced with a browser-dependent CSS filter.

Reset every reusable context's transform, alpha, filter and composite operation; use save/restore around clip work. No neighboring clip, lower track or letterbox receives another clip's filter.

### 7.2 Canonical grid and worker boundary

For a snapshot containing enabled non-identity color/blur effects or paired transitions, use a **canonical sequence-sized effects raster**, initially qualified for 720p/1080p landscape, portrait and square sequence geometries (maximum 2,073,600 pixels/1920 axis). Preview and export request original-resolution video/image content and the same canonical text rasters, process identical pixels at identical exact times, then scale only the completed scene. This prevents nonlinear color/blur being applied after preview-only source downscaling.

Choose this mode for the whole transport generation/snapshot, including frames before a future effect; do not swap decoder resolution at every transition edge. Explicit purpose/resolution selection in the media worker disposes the prior mode and shares its existing byte/cursor limits. Static-worker raster bounds and cache keys gain the same validated purpose/canonical dimensions. Existing projects outside the effects geometry envelope remain loadable; unsupported enabled pixel effects fail preflight with repair guidance. They are never silently reduced to a different quality.

Projects with all M6 slots/edges disabled or neutral use the unchanged M4/M5 fast path. Alpha-only clip fades can use its existing compositor with the shared exact gain evaluator; they need no pixel readback or expanded source resolution. Golden/reference tests preserve ordinary no-effect output.

CPU pixel processing and pair blending run off the UI thread in an app-owned preview composition worker. The existing export worker imports the **same rendering package implementation** directly. Only scheduling/transport differs. Define the composition port in rendering, not a media-engine → rendering circular dependency. React stays a presenter; no CSS/DOM effect determines exported pixels. Keep the existing decoder/static workers, shared geometry/font layout, media resource ports and offline encoder pipeline.

One active composition request and one pending replacement per preview context; latest generation wins. Transfer owned input bitmaps, close them in the receiving worker on all exits, return a presentation-sized owned bitmap and close stale replies. Export uses the same workspace and effect functions without an RPC round trip. Cancellation yields/checks between bounded processing tiles/passes; stale work never publishes. Preview's final AudioContext freshness check stays strictly <40 ms.

## 8. Resource and performance limits

Proposed budgets require approval and actual qualification; they are not current measurements:

| Resource | Proposed bound |
| --- | --- |
| Existing video/static/PCM caches | Retain 64/48/8 MiB per media context |
| Additional effect scratch pool | ≤96 MiB per rendering context, counting nominal raster/readback/typed-buffer allocations |
| Decoded input bitmap clones | ≤128 MiB per in-flight scene, checked from declared/actual dimensions before transfer/allocation |
| Composition concurrency | One preview and one export context maximum; one active heavy frame per context |
| Prepared preview images | Existing ≤5 prepared +1 in flight; presentation axis remains ≤960 |
| Visuals/audio | Existing two video/four static/four audio contributions; include transition handles |
| Project/export | Existing ten minutes/500 clips/one-GiB output ceiling; transition duration ≤two seconds |

Scratch surfaces and blur buffers are reused serially across layers/pairs. There is no unbounded processed-video-frame cache. A large imported image may fit the original import policy yet exceed an effects scene's combined input budget; report that before allocating, preserve originals, and offer removal/disable or a deliberately smaller source. No automatic transcode or source replacement.

The conservative cache + scratch + input ledger is up to 688 MiB for two full contexts, plus ≤22 MiB of preview lookahead and existing encoder/IO queues. Native decoders, GPU/browser backing stores and internal encoders are additional and must be sampled separately. This explicitly exceeds the earlier decoded-cache target because it counts different resources; it is not a whole-browser RAM guarantee. Keep current audio behavior and measure export while preview is active, rather than silently changing transport behavior to hide the cost.

First post-approval feasibility gate: original media decode + canonical composition + representative maximum blur/pair blend, at 720p and 1080p. Measure worker/readback/transfer cost, warm seek, P95 interaction latency, drops, strict software A/V offset, underruns, cancellation, owned-byte counters and process RSS. Reuse the M5 sixty-second two-video/four-audio/image/title/caption workload, with a transition consuming the two video slots and overlapping static overlays. Include portrait and landscape, repeated exports and ten open/play/seek/export/cancel/switch cycles.

Retain every existing correctness deadline/assertion. Report misses of proposed 50 ms interaction, 200 ms warm seek and <5% drop budgets honestly. Do not claim 1080p real-time blur, camera/4K/long-project capacity, physical device sync or new browser support before measurement. If the chosen backend cannot meet the approved acceptance envelope, stop for an amended plan; do not omit a requested effect, degrade silently or adopt a GPU/backend redesign without approval.

## 9. Commands, history, persistence and UI

Add pure typed commands for setting/removing/toggling each effect slot, resetting one property/all M6 effects, and adding/updating/removing/toggling a transition. Caller supplies transition IDs; commands never randomize. Validate complete resulting intent before commit. Existing sequence branch patches already capture the new data; preserve the current history bounds, single-revision batch behavior and rejection rollback.

**Reset to original** means clear M6 visual processing/fades on the selected clip. It does not erase trims, placement, transforms, text, audio settings or original media. Removing attached transitions is a separate explicit action; an optional combined reset must list affected edges and be one undoable batch.

Replace unavailable Transitions/Effects/Filters panels with genuine controls after qualification. Selection becomes a discriminated clip/transition selection in transient UI state. Show readable active/disabled effect badges, transition windows at cuts, endpoint names, frame durations, handle requirements and inactive/conflict reasons; no timeline ripple or misleading ordinary clip overlap.

Inspector has labeled numeric/range controls, enable checkboxes, individual reset, preset intensity, fade duration/re-anchor, transition kind/duration and remove. Track locks apply. Keyboard and narrow-layout access remain available; shortcuts do not fire inside inputs. No playback autoplay or motion-only feedback.

Slider gestures use a bounded transient preview intent/epoch separate from authoritative project/history/autosave. Coalesce updates and discard stale rendered replies; commit one command/batch on release. Escape cancels, restoring content and displayed pixels. Exports always snapshot authoritative content. Pause an active preview explicitly while editing, consistent with current content-edit behavior; do not alter the mixer/clock or mutate revisions during playback. Cache identity includes project/revision, preview epoch, clip/effect descriptors, canonical geometry and decoded source identity.

Preserve current/prior snapshots, migration-pending behavior, CAS conflicts, backup/restore and relink. Resource/effect caches are evictable derived state outside manifests. No stored Canvas, native frame, typed buffer, URL, shader code or browser handle.

## 10. Implementation sequence after approval

1. Re-fetch main and confirm it is still the verified base; if changed, inspect and rerun affected mandatory baseline gates. Create `feature/milestone-6-effects-transitions` from verified main.
2. Qualify the canonical CPU/worker backend with owned media and independent references. Stop for a revised plan if feasibility fails.
3. Implement strict v3 descriptors/migrations and pure transition/fade math; add schema/reference/source-handle tests.
4. Implement atomic core commands and edit/remap/history behavior before exposing controls.
5. Integrate the shared compositor, worker transport, preflight, original-resolution purpose, bounded workspace and cancellation.
6. Deliver inspector/timeline/preset controls and genuine transient feedback.
7. Complete persistence, actual-media/export, repeated cleanup, accessibility and performance qualification.
8. Update M6 status/PR, user editing docs, architecture contracts and an ADR for the approved schema/transition/backend decisions.
9. Review the complete diff and licenses; no unrelated changes, credentials, private media or routine generated outputs. Commit and normally push only after mandatory validation passes.
10. Create/update the existing head-branch PR against main, title **`feat: M6 transitions, filters and effects`**; verify/fix/recheck CI on this branch. Never merge automatically.

## 11. Test and qualification plan

### Pure schema/core/evaluation

- v1/v2 fixtures migrate in memory with unchanged IDs/revision/source/timeline/caption content; malformed/future descriptors and prototype keys fail without writes.
- Exact cut/window boundaries, odd/even durations, rational 30000/1001 FPS, all source-handle limits, real stream origins, VFR mapping, gaps, short clips, disabled/hidden/locked tracks and overlapping transition windows.
- Crossfade endpoints/midpoint premultiplied-alpha references; smooth dissolve curve; exact black cut; translucent endpoints over another layer without darkening/double rendering.
- Every fade frame and fractional export sample; trim/split/extend/duplicate phase preservation, explicit re-anchor, fade conflicts and atomic rejection.
- Color identity, neutral/disabled slots, extreme values, stage order, alpha, transparent edges, blur impulse/tent-kernel reference, preset identity/intensity and resets.
- Commands through undo/redo, save/serialize/reload, delete/track-removal cleanup and rejected edits; extend existing seeded timeline invariants.

### Real browser and independent exports

- Actual H.264/AAC, VP8/Opus, MP3/WAV, PNG/JPEG, both bundled fonts and caption cues; no fake codec success.
- Video/video, video/image, image/image and text/caption edge pairs; layered original video/image/title/caption compositions, crops/rotation/opacity, portrait/landscape/square 720p/1080p.
- Exact first/start/mid/cut/end/last-frame identities and independent known color/alpha/kernel/layout references. The existing shared reference worker alone is insufficient to detect a shared algorithm bug.
- Preview output versus downsampled canonical/export references at identical rational times; decode actual downloads using FFmpeg/ffprobe. Retain mean channel error ≤8/255, PCM error <0.01, duration/alignment within one frame and existing text geometry tolerances. Add analytical uncompressed checks; never compensate a failure by loosening old thresholds.
- Export-FPS resampling, output padding, no-effect equivalence, future inactive effects preflight, missing source/font, malformed configuration, insufficient input/scratch budgets and unsupported geometry.
- Enable/disable/remove/reset, one-gesture history, keyboard/focus/escape, locked controls, narrow layout, save/reopen, prior recovery, migration save opt-in and two-tab CAS.
- Actual seek/play/pause/end, editing during playback, audio suspension, delayed resize, FIFO stalls, repeated playback and export while preview is active; retain strict <40 ms presentation checks and unchanged audio.
- Cancel during decode, color/blur passes, pair composition, encoding and finalize; generation supersession/worker crash, output-stage recovery, bitmap/buffer ownership and zero retained workers/requests after switch/release.

### Mandatory gates

Run `make setup format-check check`; `make docker-build docker-up`; actual HTTP/HMR/OPFS smoke; `make docker-test docker-build-production docker-test-e2e`; and task-scoped `make docker-down`. Run both full browser suites; they already contain independent real-media export tests. Use pinned tools, frozen installation, isolated ports/profiles/Compose project and a verified proxy trust configuration where required.

Run representative performance separately from correctness suites and record actual hardware/browser/tool versions, repeated medians/P95, source provenance, byte counters, timing/drop/underrun data and cleanup/RSS findings. Preserve unsuccessful run evidence. A zero-test run, PID, skipped profile or passing formatter is not media qualification.

## 12. Definition of Done and publication

M6 is complete only when every requested named transition, fade, adjustment and preset works through non-destructive commands, undo/redo, save/reopen and actual shared preview/export. Unsupported combinations give actionable errors without content loss or false output. All mandatory checks pass without skips/retries/relaxed assertions; supported profile/geometry/resource limits and actual performance have evidence.

Create `MILESTONE_6_STATUS.md` and `MILESTONE_6_PR.md`; update handoff, PROJECT_FORMAT, TIMELINE, RENDERING, SYSTEM, TESTING, relevant product/roadmap status and user editing documentation. Record all commands/counts, failed investigations, source hashes, effects, migrations, codec/browser limits, performance and remaining risks.

The post-approval PR description must cover objective/features; architecture; every new/modified file and purpose; timeline/render logic; schema/migrations; parity; test commands/results; real media; performance; browser/codec limits; risks/regressions; manual QA and DoD checklist. Update an existing head-branch PR instead of duplicating it. Investigate CI failures, push normal fixes and verify the current head; never bypass protection.

Final implementation report: feature branch, commit, PR URL/number, files/features, exact local/remote checks, measured limitations/performance and merge readiness. Owner approval is required to merge. M7 requires M6 review/merge and separate implementation authorization.

## 13. Risks and out-of-scope features

- Original-resolution canonical preview and CPU readbacks/blur may miss real-time budgets; the feasibility gate is mandatory.
- Source handles make fully used video edges ineligible for a centered blend. Explicit trimming is a workflow constraint, not a reason to synthesize frames or ripple.
- Two-video/four-static limits include transition contributors. Large original images can exceed the combined input budget; input support is not an effects-performance promise.
- Premultiplied alpha, color clamping, transformed transparent edges, odd cut windows and split fade phases need independent references.
- Browser/native font, resampling and codec variation remains; validate within each declared environment, not byte-identical text across browsers.
- Schema v3 compatibility, stale transient previews, worker ownership, concurrent export/playback, CAS and prior-snapshot migration require end-to-end coverage.
- Existing VP8 export exclusion, unavailable AAC encoding on qualified hosts, OPFS/Web Locks requirements and original media compatibility limits persist.

Out of scope: arbitrary keyframes/animation (M7), audio processors/transitions (M8), AI, external LUTs/plugins/shaders, masks, motion/noise/luma dissolves, motion blur, HDR/wide-gamut grading, variable speed/reverse, new codecs/FPS, automatic proxies/transcoding, mandatory GPU/native/cloud services and universal 4K/mobile/browser guarantees.

## Original approval request (historical)

Approve this bounded complete M6 set, schema v3 migration, cut-centered handle-based transitions, smooth-dissolve terminology, phase-preserving fade edits, canonical CPU/worker rendering and explicit resource/geometry limits. Approval authorizes implementation and the already requested conditional commit/push/PR/CI workflow after successful validation. Material changes to these decisions require an amended plan. The owner subsequently approved this request with an explicit feasibility-first stop. That stop is now active; application features and publication remain pending an approved amendment and successful qualification.
