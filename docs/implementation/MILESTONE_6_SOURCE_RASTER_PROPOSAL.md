# M6 proposed selected-grid source raster refinement

**Owner-approved isolated refinement; initial qualification completes with all four repetitions passing.** See [measured results and current gate](MILESTONE_6_RASTER_STATUS.md). The following proposal records the approved contract and historical trigger. The approved [bounded overlap study](MILESTONE_6_OVERLAP_STATUS.md) completes two native/two Docker matrices: three pass, but native 1 fails 1080p landscape layered at 21.55 FPS, P95 83.4 ms. Retain every failure and stop full M6 at this gate. No further rendering backend, proxy encoding, cloud service or reduced quality is approved by this proposal alone.

## Evidence and intended change

Source profiling locates a large cost inside native `VideoSample.draw`: native run 1's A/B averages 17.95/21.15 ms, versus packet lookup 0.04/0.03 ms, iterator wait 0.58/2.18 ms and cloning 0.27/0.07 ms. Run 2's draw averages 9.58/10.14 ms and the same layered cohort sustains 40.74 FPS. The samples use 960×540 intermediate source rasters before rendering an explicit 427×240 preview. This demonstrates a costly boundary and variable wall time, not a proven codec/driver/GC fault.

Propose keeping the two source workers, same original decoder/native codecs, same FrameLane ownership/backpressure/generations and shared CPU effects. Let the preview decoder produce a bounded source raster appropriate for the explicitly selected preview grid and clip geometry. For the current matching-aspect cohort, use 427×240 /240×427 directly, avoiding the oversized intermediate and second resize. Original files, native frame identity/PTS, project values, displayed preview grid, blur derivation and full-quality export settings remain unchanged.

## Concrete scope

1. Add an optional validated preview-raster bound to `MediaDecoder`, preserving 960 as the default for every existing M4/M5 caller. Its `original` purpose ignores preview sizing and keeps source pixels. No production effects or schema/UI change during this feasibility amendment.
2. The isolated source workers select the bound from the requested preview tier/geometry within existing <=960 limits. For zoom/crop/rotation and different source aspect ratios, compute adequate source detail from shared geometry, cap it explicitly and disclose/qualify approximate playback. Do not silently degrade full-quality still/export inspection or claim that matching-aspect fixtures qualify every transform.
3. Include the requested bound/purpose in cache/generation identity; invalidate derived sources before a grid/project change. Preserve decoder cursor/cache limits, bitmap metadata/ownership and request frame validation. No resampled-video file, extra lossy encode/decode, cloud media upload or new codec/dependency.
4. Keep <=48 MiB preview /<=96 MiB export renderer scratch, <=16 MiB additional source transfer, <=128 MiB combined inputs and <=64 MiB aggregate decoded-video cache. Measure native allocations/RSS separately. Budget reductions are measurements to prove, not promised whole-browser savings.
5. Record that preview sampling changes from two resampling stages to one. This is an internal approximation at the already disclosed preview grid; validate it against an independently downscaled original reference, visible transforms/alpha/edges and equal-grid serial delivery. Full-grid pixels/effect order/encoder output must retain the original <=1 uncompressed /<=8 decoded tolerances.

## Qualification and decision

Run repeated native/Docker matrices with all existing source fixtures, 540/360/240 candidates, original full-grid exports, strict >28.5 FPS/<=50 ms interaction/encoding ping, analytical references, exact source frames, seek/cancel/reprepare/ownership and fixed allocation bounds. Add source-size/default/original-path/cache tests and representative transformed compositions. Keep every prior/raw miss; do not choose only the fastest repetitions.

Native materialization/color conversion may still process original pixels regardless of destination size, so this refinement may not solve the bottleneck. If mandatory qualification fails, stop and report before another architecture change. Hardware/browser/device measurements remain necessary before support claims. Full M6, optional cloud export infrastructure, automatic merge and M7 are outside this isolated proposal.
