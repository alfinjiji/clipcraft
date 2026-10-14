# M6 revised rendering architecture — approved subject to feasibility

Latest owner-approved source-raster refinement: [all four repeated native/Docker initial matrices pass](MILESTONE_6_RASTER_STATUS.md). Full M6 implementation may continue under the existing conditional approval, while complete application/audio/performance/resource gates remain mandatory before completion or merge-ready publication. The optional MediaDecoder bound preserves existing default 960 and original export pixels; earlier reports/contracts below remain historical evidence.

Later amendment: the owner accepted [adaptive software preview/full-quality export](MILESTONE_6_ADAPTIVE_ARCHITECTURE.md). Its [cloud study](MILESTONE_6_ADAPTIVE_STATUS.md) passes native but fails mandatory Docker changing-media capacity. This document preserves the earlier canonical WebGL2 design and failure evidence; it is not a claim that either backend is production-qualified.

Status: **owner-approved WebGL2 amendment; full implementation is stopped at software-GPU feasibility**. The owner subsequently approved the shared canonical WebGL2 study and conditional full M6 scope. The isolated GPU prototype passes pixel/transfer/encoder/resource checks but fails throughput on SwiftShader; see [current WebGL2 evidence](MILESTONE_6_WEBGL_STATUS.md). The original [CPU plan](MILESTONE_6_PLAN.md) and [CPU failure](MILESTONE_6_STATUS.md) remain historical evidence. No schema v3, effects UI or full M6 feature is implemented.

## Why amend the backend

The tested sliding-window CPU implementation reuses typed buffers, preserves premultiplied alpha, and passes independent direct tent-kernel references. Nevertheless, at 720p it takes about 82 ms for one maximum-blur frame and 158 ms for a blurred pair, before repeated original-media decoding, source transfers or audio/export competition. Merely putting this work in a worker preserves UI responsiveness but does not give the frame producer enough throughput. Neither a bigger lookahead queue nor ignoring the existing freshness deadline fixes sustained production capacity.

This is a failure of the tested prototype in the measured cloud environment, not proof that every optimized CPU implementation or every computer is incapable. Color-only cases and original M4/M5 rendering are separate results. Reducing the preview grid, blur radius, effects scope, output quality or timing assertions is not proposed.

## Recommended amendment: one shared canonical WebGL2 effects backend

Retain the approved project schema, effect slots/values/order, presets, exact time/fade rules, handle-based transitions, track semantics, edit rejection/remapping, immutable snapshots, migration/CAS/history and full UI/testing scope. Replace only the pixel-processing and pair-composition backend with an original, app-owned WebGL2 implementation used by **both preview and export workers**. Add no runtime package, backend service, media upload or paid dependency.

Keep canonical original-source resolution and final-scene-only downscaling. Reuse existing source mapping, Canvas geometry/font rasterization and audio evaluation. Use the same rendering package, shader sources and versioned evaluation rules in both workers; their scheduling and codec transport may differ. GPU processing must not depend on a browser CSS filter. The CPU prototype remains a qualification reference, not a second product renderer or a silent export fallback.

Proposed passes:

1. Produce the transformed transparent canonical layer using the existing geometry/text rules; upload without an unintended additional color-space or premultiplication conversion.
2. Apply preset, brightness, contrast and saturation in their approved encoded-sRGB order, including the same clamp/half-up quantization boundaries.
3. Apply the same premultiplied separable tent blur. Evaluate two box passes per axis using exact texel addressing, bounded radius and explicit zero extension/halo semantics. Use reusable floating-point intermediate targets; quantize only at the specified final blur boundary.
4. Apply opacity and exact clip gains; blend transition endpoints once in premultiplied space.
5. Composite tracks over the background, then downscale the completed scene for presentation or the chosen qualified export size. Keep WebCodecs timestamps/muxing and AudioContext freshness unchanged.

Require WebGL2, worker OffscreenCanvas support and renderable floating-point color targets (`EXT_color_buffer_float`) for this backend. Probe actual shader compilation, target completeness, upload/alpha/color behavior, owned bitmap creation and native encoder ingestion, not only API presence. Qualify FP32 intermediates against independent CPU/analytical references before choosing any smaller representation. Do not assume hardware acceleration; software GPU paths may still fail.

## Explicit compatibility change requiring approval

The original approved plan needed no mandatory GPU for M6. This amendment would make the qualified GPU capability a requirement **for enabled pixel effects and paired transitions**. Ordinary M4/M5 projects and alpha-only clip fades keep their existing path. All manifests remain loadable; unsupported enabled effects produce actionable preflight errors with explicit disable/remove options. No effect is silently omitted and no export switches algorithms or quality.

This narrower effects capability was a material architecture change; the owner explicitly approved it after reviewing this document. Approval remains conditional on the mandatory feasibility gates. Do not implement another backend or the complete feature set while those gates fail. If mandatory GPU access for effects is unacceptable, an alternative is a separately approved shared WASM/SIMD CPU feasibility study, with its build/toolchain and license costs specified first; that alternative is also unmeasured and unapproved.

## Resource and cleanup requirements

Keep the original two-video/four-static/four-audio limits, source-handle accounting, 720p/1080p canonical geometry envelope, 96 MiB nominal scratch target, 128 MiB combined in-flight input target and bounded lookahead. Account for explicit textures/render targets, Canvas rasters, uploads, staging arrays and owned bitmaps before allocation; classify source/upload copies explicitly rather than hiding duplicate GPU storage. Reuse ping-pong targets and process layers serially. No unbounded video/processed-frame cache or added composition concurrency.

The proposed target layout is not measured yet. If the complete honest allocation ledger cannot meet the approved limits, stop for a resource-budget amendment. Native driver/decoder/encoder backing stores and sampled RSS remain additional disclosures. On supersession/cancel/switch, close owned bitmaps and delete textures, framebuffers, programs and buffers. Handle context loss explicitly; rebuild only after probing and fail output visibly rather than substituting pixels.

## Next feasibility gate, before full implementation

First reproduce the failed CPU cases on the amended worker backend, including portrait and landscape 720p/1080p, neutral equivalence, enabled/disabled extremes, alpha, transformed borders, maximum blur and paired endpoints. Retain the existing <=8/255 decoded-pixel and <0.01 PCM thresholds, exact timeline assertions, strict <40 ms final presentation check and no retries/skips. Independent tent/preset/alpha references must detect a shared shader bug.

Only if that initial capacity/correctness/resource gate passes, run the original full qualification: actual changing original media, sixty seconds of two video/four audio plus image/title/captions, bounded lookahead on the existing transport, real 720p/1080p exports, preview/export parity, concurrent preview/export, warm seeks, interaction latency, drop/underrun measurements, cancellation/context loss and ten release/switch cycles. Measure native and Docker separately; record exact browser/GPU/driver/CPU and distinguish software from hardware acceleration. Preserve all unsuccessful evidence.

The 50 ms interaction, 200 ms warm-seek and <5% drop targets still apply; no throughput success alone declares M6 complete. Any failed mandatory gate blocks full implementation/completed-feature publication until its cause is fixed within the approved amendment or another revision is approved.

## Original approval request (historical)

Approve a **shared canonical WebGL2 worker feasibility study and, only after it passes, the full original M6 scope with this backend**, including the explicit GPU capability requirement for pixel effects/pairs and unchanged correctness/resource gates. Otherwise retain the stop and specify a preferred alternative. No automatic merge or M7 is proposed.

## Current decision after approval

The approved implementation is now exercised by an isolated shared GPU prototype. Software-GPU throughput failed; correctness/API availability alone is insufficient. The owner subsequently authorized **headed desktop Chrome using the user’s system GPU as the default when no GPU cloud host is provided**. Use the same approved WebGL2 backend and unchanged gates on that desktop or an accessible supplied cloud GPU host. See [local qualification instructions](../development/M6_LOCAL_GPU_QUALIFICATION.md). Desktop GPU results remain unmeasured; changing the execution environment does not pass the gate. Preserve all current evidence and thresholds. Any further architecture change still needs approval. See [WebGL2 status](MILESTONE_6_WEBGL_STATUS.md); no full implementation/completed-feature publication/merge/M7 is authorized at a failed gate. The owner subsequently authorized committing/pushing the isolated study and creating a draft PR for hardware qualification; see [PR scope](MILESTONE_6_PR.md).
