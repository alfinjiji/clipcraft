# M6 application qualification — in progress

Branch: `feature/milestone-6-effects-transitions`. Verified main: `81fd340` (M5 merged).
Implementation `3594d089b498da7da6895565d10351705e34e4b6` is committed/pushed and
[PR #11](https://github.com/alfinjiji/clipcraft/pull/11) is updated to the full feature title.
Latest GitHub CI is in progress; keep owner review/explicit merge approval separate from
local qualification. Documentation updates may add commits with unchanged runtime hashes.
Do not claim completion, new GitHub CI, merge readiness or universal device support.

## Implemented local scope

Schema 3 with strict v1/v2 migration; fixed versioned effect slots; exact adjacent-cut
crossfade, smooth dissolve and fade-to-black; phase-preserving clip fades;
brightness/contrast/saturation/tent blur; four presets/intensity; accessible inspector,
library and timeline controls; history/persistence; transient live effect intent with
Escape cancellation and one commit; shared preview/export CPU renderer; explicit
approximate preview and original-quality still inspection; bounded ownership and errors.
No dependency, cloud upload/service, paid component or mandatory GPU was added.

The approved [source-raster initial study](MILESTONE_6_RASTER_STATUS.md) passes all four
repeated matrices. Preserve every earlier CPU/GPU/adaptive/overlap failure unchanged.
Those passes authorize implementation; they do not replace the application gates here.

## Completed checks and their source limits

Before the newer transport/resource/live-preview changes, native full Make validation
passes **6 tooling, 138 unit/integration tests in 26 files, 88 development and 88
production browser tests**, plus type/lint/format/boundaries/build. Docker static
validation passes the same 6/138 and build checks. Its first browser run records four
`ENOSPC` failures (84 pass); task-owned unused validation/cache layers were removed
without changing assertions, then **88 development +88 production** pass on recovery.
These are historical full-check results, not a claim that the latest source has had
its final full native/Docker runs.

Latest targeted native checks: **7 real editor effect workflows pass** (49.0 seconds),
including migration, transient pixels/cancellation/history and actual effect-context
release before the legacy path. Two allocation-reservation unit tests pass. Typecheck
and targeted lint pass on the later source. The final full suites remain required.

All four effect-bearing native export cases pass: 1280×720 crossfade, 720×1280 smooth
dissolve, 1920×1080 fade-to-black and 1080×1920 crossfade. Each uses real H.264/AAC and
VP8/Opus originals, PNG/title/caption layers, radius 24, all four presets/manual color,
opacity, clip fades and 15-frame cut windows. Twelve sampled full-grid preview hashes
per case match the canonical original-grid witnesses exactly. FFmpeg independently
decodes 90 video frames and stereo 48 kHz Opus; decoded color mean error stays ≤8/255
and audio RMSE stays <0.025. The measured PCM RMSE is 0.00275722 in these cases.
The witnesses reuse the production effect implementation for parity; the independent
scalar/color/alpha/tent oracles and existing native-media/font references provide the
separate correctness evidence. Do not label a shared witness an independent effect oracle.

## Real playback failures and corrections

Keep raw reports:

- `MILESTONE_6_APPLICATION_NATIVE_TIMEOUT.json`: a five-second cold Play assertion
  expires during Auto calibration. Playback/drop performance was not measured.
- `MILESTONE_6_APPLICATION_NATIVE_INITIAL.json`: completed tiny-source sixty-second
  run drops **22.11%**, despite 32 ms maximum software offset and zero underruns.
- `MILESTONE_6_APPLICATION_NATIVE_REUSE.json`: prepared-snapshot/source reuse reduces
  drops to **4.0%**; this is only preliminary preview qualification on tiny inputs.
- `MILESTONE_6_APPLICATION_DOCKER_HD_INITIAL.json`: real two-source Full-HD portrait
  run drops **12.89%**, with 32 ms maximum offset, zero underruns and 73.1 ms revisited
  warm seek P95. Short Auto capacity passes at 240; actual playback does not.
- `MILESTONE_6_APPLICATION_DOCKER_PREFETCH.json`: bounded exact-time boundary prefetch
  alone still drops **13.44%**. Preserve this unsuccessful optimization.
- `MILESTONE_6_APPLICATION_DOCKER_UI.json`: separating document clip/transition DOM
  from clock-only playhead/seek subscriptions reduces the same Full-HD portrait run to
  **0.61%** drops and 26.7 ms maximum offset. This is a preliminary pass, not complete
  concurrent/export/lifecycle qualification.

Prepared worker contexts validate immutable snapshots once; later frames reference
their identities. Original file/stream/raster contexts can hand off adjacent clips
with at most one prefetched frame, retaining it only when its recorded exact source
time equals the new mapping; otherwise delivery generations invalidate. Source lanes
and transfer reservations retain their original bounds. All releases are checked and
counted, and only two detailed release snapshots are kept. No resolution, effect
radius/value, output rate/bitrate, alpha rule or audio clock threshold was lowered.

Cold first visits are retained separately from revisited warm seeks. Auto's three-grid
calibration took about 6.4 seconds in the initial native runs; the new stress script
waits for and measures calibration rather than applying M5's implicit five-second
startup expectation. Existing M4/M5 tests/scripts are unchanged. A full sixty-second
M6 stress output allows a thirty-minute test deadline per profile because full-grid
processed static caches are disabled for the scratch bound; actual speed must be
reported. A longer test deadline does not change output timestamps or quality.

## Mandatory remaining gates

### Latest application measurements (2026-10-14)

The first complete native attempt is preserved in
`MILESTONE_6_APPLICATION_NATIVE_FULL_TIMEOUT.json`. Its sixty-second HD landscape
preview drops 0.6111%; concurrent export/playback drops 2.2222%, with no audio
underruns and 13.3 ms export-control ping P95. The subsequent sixty-second 720p
export does not finish within its thirty-minute deadline. This is a failed gate;
1080p export and ten lifecycle cycles were not reached.

An equivalent-work optimization restricts color work to the actual nonzero-alpha
support and blur work to that support plus its full radius. Canonical raster sizes,
allocated planes, tent weights, transparent-zero extension, radius, frame rate and
output quality are unchanged. Independent direct triangle convolution and full-plane
comparisons pass, including edges, sparse/disjoint alpha and radius 24. All four
real three-second export cases pass again in 3.4 minutes (previously 6.6 minutes).
These short outputs do not prove the long-export gate.

The first post-optimization application attempt is preserved in
`MILESTONE_6_APPLICATION_NATIVE_ALPHA_INITIAL.json`: ordinary preview drops 0.8333%,
but concurrent preview/export drops **5.5%**, failing the unchanged <5% requirement.
Audio has zero underruns; control ping P95 is 16 ms. Export advances 67 frames during
that run. Full exports/lifecycles were not reached. Full-width color rows now retain
32-row batches, avoiding unnecessary per-row validation/async overhead. The corrected full native result is recorded below; the preceding miss remains evidence.

The latest native unit/integration run passes **143 tests in 28 files**. Strict
typecheck, targeted CPU lint and formatting pass. The actual calibration-cancel/seek
browser test passes: cancelling an in-flight Auto study cannot replace the newly
requested real frame. Final full native and Docker gates remain pending.

Complete changing-media/audio native and Docker qualification, repeated representative
720p/1080p portrait/landscape runs, actual concurrent playback/export (<5% drops,
<40 ms freshness, no underruns, export progress and ≤50 ms worker ping P95), original
sixty-second full exports, ten open/play/seek/export/cancel/switch cycles, cancellation,
cleanup/heap/RSS evidence, and final full native/Docker regression checks. Confirm
bounded scratch/cache/input/transfer ownership and no-effect path cleanup. Finish docs,
review the entire diff, then commit/push/update PR #11 and verify CI only after all
mandatory gates pass. Never merge automatically or begin M7.

The cloud EPYC/SwiftShader environment can qualify this software path; it cannot
establish physical Android/iPhone/integrated-GPU performance, thermal behavior, battery,
display/audio timing or universal browser/codec support. Memory RSS is sampled Linux
`/proc` Chrome process-tree RSS, with shared-page double counting, not a native/private
or continuous maximum. Report explicit allocation ledgers separately.

## Completed corrected native long study

`MILESTONE_6_APPLICATION_NATIVE_FULL.json` records exit 0 with real 1920×1080 source
inputs, sixty seconds of changing media/audio/captions and maximum blur/color. Ordinary
preview drops **0.2778%**; concurrent export/preview drops **4.7778%**, with no underruns,
<40 ms maximum software offset and **17.1 ms** export-control ping P95. Export progresses
0→68 frames during concurrent playback. Revisited warm seek P95 is **74.8 ms**; sampled
presentation offset P95 is **12 ms**. These qualify this workload/environment only.

The actual 720p and 1080p outputs each contain 1800 independently decoded VP9 frames and
2880000 stereo 48kHz audio samples. Each completes in about**1305 seconds (21.8 minutes)**,
or 0.046× realtime, because effects use the Full-HD sequence grid before output resizing.
They are completed files, replacing no earlier timeout record. Temporary stages disappear
within 7.0 ms/118.4 ms after close. Final export cancellation UI acknowledgment is 67.1 ms
(concurrent cancellation 72.0 ms). Peak sampled aggregate Chrome RSS is 2151.3 MiB.

All ten actual open/play/seek/export-cancel/project-switch/reopen cycles complete.
The completed-report audit verifies all tracked native samples/cursors/cache bitmaps,
producer/consumer leases, static/font caches, effect surfaces/ports and output ownership
balance; no forced context release occurs. Full scratch is**95.92 MiB**, selected preview
scratch**6.48 MiB**, full input peak**31.70 MiB**, extra preview transfer**2.35 MiB** and full
decoded cache peak**31.64 MiB**, within approved 96/48/128/16/64 MiB limits respectively.
Post-GC heap decreases 553836 bytes from first to tenth cycle. Sampled aggregate RSS
increases 34156544 bytes (32.6 MiB); retain this observation and do not label it independent
private/native-memory leak proof. Explicit lifetimes and byte bounds provide the separate
resource evidence. Docker long qualification/final full suites remain pending.

## Completed Docker long study and later corrections

`MILESTONE_6_APPLICATION_DOCKER_FULL.json` completes both 1800-frame outputs and ten
real lifecycle cycles, with full tracked-resource audit. Ordinary/concurrent portrait
preview drops 0.8333%/3.3333%, zero underruns and 16.2 ms control ping P95. Revisited warm
seek P95 is 68.7 ms. Full outputs take 1106.3/1098.2 seconds (about 18.4 minutes) and stage
cleanup takes 14.8/9.7 ms. Cancellation acknowledgment is 66.6 ms; aggregate RSS peak is
2257.7 MiB. Native and Docker cohorts have different geometry/overhead; do not attribute
the time difference to a universal Docker advantage.

The first Docker ten-cycle main heap contains a single approximately 9 MB step at cycle6,
then a plateau. Preserve it: post-GC heap increases 8405480 bytes, aggregate RSS increases
78340096 bytes. Tracked resource balances do not explain all browser allocations.
A further ten-cycle study after the cleanup fix is preserved in
`MILESTONE_6_APPLICATION_DOCKER_FINAL_LIFECYCLE.json`: heap decreases 359632 bytes and
aggregate RSS increases 29245440 bytes. Three main-heap snapshots show identical named
ArrayBuffer/Blob/Worker/OffscreenCanvas/ImageBitmap/MessagePort/VideoDecoder node counts;
string/code self sizes decrease. This supports a bounded observation for these cycles,
without attributing the earlier step or proving private native-memory behavior.
Snapshots stay outsideGit. The lifecycle-only outcome does not claim full export proof.

Review exposed a cleanup acknowledgment race during a second seek. Disposal now retains
its original request generation while newer frame work invalidates. A real browser test
delays only the actual released acknowledgment, seeks, and verifies cooperative release,
zero forced termination and recovered original pixels. Capability failure/recovery and
maximum-blur export cancellation/storage cleanup also pass. Reanchor feedback now states
which duration will fit a shortened clip before applying the change.

Final full native checks at this stage pass 6 tooling,143 units in 28 files and99 dev+99
production browser tests, type/lint/format/import boundaries/build. Subsequent source
reuse/cache-identity changes below require their final regression runs; retain the
measured-version distinction rather than relabelling earlier source hashes.

A separate changing-transition Docker720p landscape run fails with **13.3333% drops**,
despite passing Auto capacity. `MILESTONE_6_APPLICATION_DOCKER_TRANSITIONS_INITIAL.json`
records41 source-worker releases. Alternating originals repeatedly restart module/decoder
contexts. Reuse now keeps at most the same two native contexts, including idle contexts;
idle lanes invalidate ready/consumer deliveries, exact times remap on reuse, and idle
contexts evict before a third context or the unchanged16 MiB transfer reservation.
All retained contexts count toward cache/ownership diagnostics and context disposal.
The first corrected run drops 0.6667%, with 39 reuses, peak 2 contexts and2.35 MiB reserved
transfer. Four final geometry repetitions and post-change resource/regression gates are
in progress. Full effect math, original pixels, radius, frame rate, encoder quality and
cache budgets are unchanged.

Cache/source identity now uses structured tuples to prevent valid opaque IDs containing
colons from aliasing. The actual landscape720p export case compares three unaliased
original-grid hashes with deliberately ambiguous alias IDs using duplicate bindings to
already imported/verified owned originals. Original bindings/bytes stay intact; no decoder
or output is mocked. Pixel/hash/FFmpeg/audio assertions pass. This is a correctness check,
not weaker metadata binding or a different renderer.

The final warm-source Docker changing-transition runs pass all four geometries:
1280×720 drops 0.7778%,720×1280 drops 0.6111%,1920×1080 drops 1.1111%,1080×1920 drops 0.5556%.
Each plays sixty real seconds with 39 transition edges and maximum effects plus overlays/
four audio sources. Warm seek P95 is75.2–85.8 ms; maximum software A/V offset is21.3–29.3 ms,
with zero underruns. Each reuses 39 inactive source contexts, peaks at2 retained contexts,
2.35 MiB transfer reservation and9.38 MiB final aggregate decoded video cache. All fixed
thresholds stay unchanged. Raw `APPLICATION_DOCKER_TRANSITIONS_WxH` reports remain
explicitly preview-only supplements to the separately completed full export studies.
Current native repetitions, post-change ten-cycle cleanup and final regressions remain
required before commit/push/publication. Ordinary UUID cache semantics/full effect math
are unchanged by structured identity keys; the real ID-invariance test provides additional
source correctness rather than a pixel/rendering algorithm replacement.

Final native changing-transition preview repeats (same warm-context source) pass all
four geometries:1280×720 drops 1.0%,720×1280 drops 0.2778%,1920×1080 drops 0.3333%,
1080×1920 drops 0.7778%. The separate current native/Docker transition lifecycle cohorts
complete ten actual cycles each, with all idle/active contexts included and released,
peak 2 contexts, unchanged byte bounds and zero forced releases. Their main-heap series
contain warm-up steps followed by plateaus (native11.17–11.22 MB, Docker27.246–27.296 MB
across later samples). First→last heap increases 4.96 MB/8.92 MB; sampled aggregate RSS
increases 4.78 MiB/48.01 MiB. Keep those increases alongside the steady later samples and
tracked ownership proof, without assigning a cause or promising private/native leak freedom.

Final Docker development/static gates execute successfully on the later source:
build/start/health/HMR/secure-context/OPFS,143 units,6 tooling, type/lint/format/import
boundaries/build. The first browser-container creation fails with ENOSPC; vfs clones
consume much more physical disk than the nominal image size. This also invalidates a
simultaneous native export gate. Only verified unused task-owned images/cache records
are removed; user/PR10 images and persistent volumes are retained. Recovery browser
suites and the complete native rerun must pass before publication. No storage failure
is treated as an application pass or repaired by weakening output assertions.

Current Docker recovery finishes **99 development +99 production** browser tests
(6.3/4.0 minutes), including real effect/ID/parity/audio/export/capability/cancellation
and existing M4/M5 journeys. Production build passes and task-owned development service
shuts down with volumes retained. The first startup/storage failures remain in local
logs with their nonzero statuses; the fresh recovery has exit0, no skips/retries and no
assertion changes. Current complete native recovery is running with the pinned browser
path and recovered disk; completion/publication waits for that outcome and final review.

## Final local validation and publication gate

Current native recovery `make format-check check` finishes exit0: **6 tooling,143
unit/integration tests in28 files,99 development +99 production browser tests**
(6.1/4.0 minutes), typecheck, lint, format/import boundaries and build. Docker has the
same6/143/99+99 results, actual development health/HMR/OPFS, static production validation,
build and shutdown with volumes retained. Four-geometry actual effect exports, independent
FFmpeg pixels/PCM, source-ID invariance, capability/cancellation, migration/history/save,
representative changing transitions and current ten-cycle resource audits pass.

Source review confirms no dependency/lockfile/Make/Docker/CI change, credentials, generated
media/build/heap/log artifacts or unrelated edits. Raw measurement/provenance/failure JSON
is intentional milestone evidence. Earlier full-export source stages and subsequent cache/
control fixes remain explicitly identified; no original failure or quality/frame/radius/
resource threshold is removed. Heavy software export speed, warm-up heap steps/RSS limits
and physical-device/browser/codec qualification limits remain disclosed.

The authorized next action is commit/push/update existingPR11 targetingmain and verify
GitHub CI, fixing any actual failure on the same branch. Local success is not remote CI
success, owner review or permission to merge. Never merge automatically or beginM7.

## Publication evidence

Implementation3594d08 is pushed on the approved branch; PR11 targetsmain with the
full15-section feature description and current file inventory. GitHub CLI's deprecated
Projects classic query prevents its edit command, so the same PR is updated successfully
through the supported GitHub REST PATCH API. No duplicate PR or merge is created.
Initial push/PR CI runs38550726493/38550732407 are in progress; actual latest-head checks
must finish before claiming remote success/readiness. The Codex artifact attachment tool
was called but did not return an acknowledgment; the GitHub PR URL remains available.
