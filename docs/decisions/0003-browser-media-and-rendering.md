# ADR 0003: Shared browser rendering and capability-dependent export

Status: accepted design; media qualification remains incremental. Date: 2026-10-10.

## Context

A local editor needs real output, accurate timing, bounded memory and room for effects. No single browser codec API guarantees every profile. File containers and codecs are different responsibilities.

## Decision

Use WebCodecs with a Mediabunny adapter for demux/mux and timestamped processing; Canvas 2D initially, OffscreenCanvas workers where qualified, and a shared visual/audio evaluator. Web Audio supplies live timing and bounded scheduled playback; offline audio mixing uses the same parameters/resampling policy. Export uses explicit offline timestamps, bounded encoder queues and actual finalization. Select MP4 H.264/AAC or WebM VP8/VP9/Opus only after config qualification and user choice.

Mediabunny is MPL-2.0; pin/version and license review precede production adoption. [Library documentation](https://mediabunny.dev/guide/introduction), [license](https://github.com/Vanilagy/mediabunny/blob/main/LICENSE). WebCodecs support is configuration-dependent. [Specification](https://www.w3.org/TR/webcodecs/).

## Alternatives

Native FFmpeg is a good development oracle but a required server breaks the local browser objective. FFmpeg.wasm offers compatibility at payload/memory/CPU cost and is deferred to bounded tasks. MediaRecorder offers real-time capture without the selected deterministic offline schedule. WebGL2-first complicates basic text/images; WebGPU-first makes acceleration a compatibility gate. Handwritten demuxers/muxers increase correctness/security work; separate legacy muxers duplicate adapters.

## Consequences and revisit gate

The baseline sacrifices universal codec claims and unqualified large-project support. Shared rendering reduces divergent output but needs font/color/audio parity testing. M1 tiny real-file qualification, M3 frame/sync fixtures and M4 independent decoded-output validation are mandatory. Failure on the owner's environment triggers an explained profile/adapter revision before export implementation, never fabricated output or an unapproved backend requirement.
