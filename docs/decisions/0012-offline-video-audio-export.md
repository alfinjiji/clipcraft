# ADR 0012 — Offline browser video/audio export foundation

Status: owner-authorized implementation, 2026-10-11. Advances ADR 0003 after merged M3.2 and a clean mandatory baseline. No M5 authorization or release-readiness claim.

## Context

The owner requested Import → Edit → Preview → Export → Download → Play for existing video/audio edits. M3.2 is merged at e5b60ba. Fresh baseline passes static checks/build, 56 unit/integration tests, 61 development and 61 production browser tests. Existing image/text import and font layout remain undelivered broader MVP dependencies; this decision does not silently enable them.

Actual headed Chrome worker qualification produces and independently decodes thirty candidate files at 720p/1080p, landscape/portrait/square, 30 FPS. AAC encoding is unavailable, while Opus works. Availability alone is insufficient: mixed-color VP8 composition fails independent default FFmpeg interpretation (17.50/255 mean channel error versus the unchanged 8/255 tolerance). Container tags describe full-range BT.709, but the independent decoder's default VP8 path uses limited-range BT.601. Forced tagged interpretation recovers the sampled reference. VP9 passes the identical comparison (maximum 1.21/255). Retain the failure and exclude VP8 instead of forcing decoder overrides in acceptance tests.

## Decision

Keep Mediabunny 1.61.3 behind media-engine; add no dependencies or runtime server. Offer runtime-probed VP9/Opus WebM, and H.264 MP4 only when every required encoder succeeds. Here MP4 is video-only; active project audio blocks it explicitly. VP8 remains unavailable pending cross-decoder color qualification. Never change a selected format or discard audio automatically.

Rendering traverses a validated cloned revision offline, independently of PlaybackController/AudioContext. Preview and export share rational source-time evaluation, Canvas geometry/layer order, and absolute-sample PCM mixing. The decoder's explicit original-resolution mode leaves its default 960-axis preview behavior intact. Derive each 30 FPS output timestamp independently; ceil the exact sequence endpoint to whole output frames and pad only the remaining audio tail with silence. Sequence edit FPS need not be changed.

One app-owned export worker resolves immutable local bindings, decodes/composes/mixes, encodes with awaited backpressure, and muxes to seekable OPFS staging. Use one-MiB StreamTarget chunks, a one-GiB output bound, ten-minute/500-clip safety limits, two video layers and four active audio sources. These limits are not performance promises for every permitted input. Finalize, count/check timestamp identities and tracks, and actually decode first/last output video/audio before offering download. Independent FFmpeg verifies fixture outputs outside the producing adapter.

The application job owns the worker, OPFS stage ID, Web Lock, inactivity deadline, and completed file lifetime. Cancellation is cooperative: invalidate traversal, finish closing the writer/native work, remove the stage, then acknowledge. Immediate termination initially produced a real OPFS lock-cleanup failure; it is retained as diagnosis. An unresponsive worker has a bounded cancellation deadline and visible error. Worker crash may require explicit next-open stage recovery after browser handle release. UUID stages in a separate export directory form the recovery journal; Web Locks prevent cleanup of another live job. Originals and saved revisions are never written by export.

## Alternatives and consequences

Real-time MediaRecorder would tie output to presentation stalls. Whole-output BufferTarget would make large files resident in memory; it is used only for bounded encoder probes. A server/Wasm encoder would add unqualified deployment/license/resource scope. Forcing FFmpeg color overrides or increasing the tolerance would conceal playback compatibility failure. Custom color conversion or VP8 bitstream policy needs a separate qualified fix; VP9 supplies the verified choice now.

Qualified software checks do not prove calibrated physical output latency or universal browser/codec performance. Native/GPU/browser memory is outside application cache budgets; report sampled process-tree RSS separately. Long/4K sources, other platforms, images/static text, and broader full-MVP parity remain explicit gates. Commit locally; owner review is required before publishing or merging this milestone.

References: [WebCodecs](https://www.w3.org/TR/webcodecs/), [Mediabunny writing](https://mediabunny.dev/guide/writing-media-files), [sources](https://mediabunny.dev/guide/media-sources), [output formats](https://mediabunny.dev/guide/output-formats), [current evidence](../implementation/MILESTONE_4_STATUS.md).
