# ADR 0011 — Check playback freshness at the Canvas write

Status: implemented for owner-authorized M3.2; qualified locally; owner review pending. Date: 2026-10-11. Supplements [0010](0010-sequential-preview-decoding.md).

## Context

The merged M3.1 production baseline reached natural end with zero audio underruns but reported a 41.33 ms presentation/audio-clock offset against the unchanged strict <40 ms requirement. A development repeat also reported 44 ms. `tick` selected a composition from AudioContext.currentTime, published state synchronously, then acquired/cleared/drew the Canvas. The [Web Audio specification](https://www.w3.org/TR/webaudio-1.0/#dom-baseaudiocontext-currenttime) defines currentTime as an independently updated rendering-thread clock; frame identity could expire before drawing.

A captured baseline frame 85 was selected at timeline time 2.8626667 s and drawn at 2.8733333 s, after its exclusive 2.8666667 s endpoint. A 10.6667 ms clock advance happened over 1.1 ms of main-thread work. A controlled 50 ms synchronous Canvas-acquisition fault makes the unchanged baseline fail at 60 ms. This is an intermittent product race, not accumulated source mapping or audio scheduling drift.

## Decision

Convert canonical rational frame boundaries and anchor to native seconds before acquiring the Canvas. Immediately before the Canvas write, sample the same AudioContext master clock and reject compositions outside their half-open frame interval. Return without changing the displayed identity or presentation count; `finally` still closes the composition. Count rejected compositions explicitly. Later successful presentation/end retains existing dropped-frame accounting.

Publish cursor state after presentation. Avoid a redundant clear: the shared compositor already produces a complete opaque background covering the output surface. No change to composition, source mapping, queues, caches, pre-roll, clocks, PCM evaluation, saved documents or decoder ownership.

Retain the original post-draw absolute difference between timeline time and frame-start time. Capture it immediately after drawing, before bookkeeping; write that same clock sample to the audit dataset rather than reading another audio quantum later. The test still requires strictly <40 ms. Record expiry/held-frame/drop metrics separately; accepting fresh compositions does not imply uninterrupted frame-perfect playback during a stall.

## Alternatives and consequences

Relaxing the threshold conceals stale identity. Adding sleeps/retries or expanding pre-roll does not prevent a main-thread boundary crossing. Replacing AudioContext with rAF or decoder completion would detach video from audio. Changing to physical-output clock calibration is a separate scope; Canvas draw completion and AudioContext time do not measure actual display/speaker latency. Repeated tests are observations on declared hardware, not a universal scheduling guarantee.

## Validation

Keep the original real AAC/PCM transient-stall test intact. Add a bounded synchronous Canvas-delay regression asserting freshness, an observed rejected composition, continuous audio, natural end, retained last-frame pixels and balanced resource cleanup. Run repeated dev/production tests, independent frame/audio-clock tracing, complete suites and full-duration supplied media. Exact completed results and remaining limits belong in the M3.2 status report.
