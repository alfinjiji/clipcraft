# Milestone 1 browser media qualification

Date: 2026-10-10. Environment: Linux x86_64, Node 24.13.1, npm 11.8.0, Google Chrome 154.0.8037.97, Mediabunny 1.61.3. Both headless and headed media checks ran. This is a tiny-file engineering exercise, not a working editor preview/export pipeline or a benchmark of hardware acceleration.

## Actual results

The checked-in original VP8/WebM fixture is 1,837 bytes, 160×90, ten frames at 10 FPS, one second, no audio. The worker reads metadata and exact decoder configuration, probes support, decodes the first frame at PTS 0, draws it to OffscreenCanvas, and transfers an ImageBitmap. The page draws real pixels; E2E checks the blue field against [51,102,204] with lossy tolerance. Metadata/duration and resource cleanup pass.

The bounded generator actually encodes ten synthetic frames, awaits encoder backpressure, finalizes WebM, and decodes the resulting bytes. Native HTMLVideoElement playback independently reads the generated WebM, waits for a presented frame, verifies dimensions/duration and blue pixels, then releases its source. This confirms more than nonempty output or a configuration probe.

H.264 video-only generation/mux to MP4 and subsequent worker decode also passed. Actual decoder string: `avc1.640c0b`, 160×90, one second. The profile returned by the encoder is recorded, not assumed from a generic H.264 name. No AAC audio track was encoded or muxed.

At the exact tiny-profile probes (160×90, 10 FPS, 200 kbit/s video; stereo 48 kHz, 128 kbit/s audio), H.264 reported true, AAC false, Opus true. These are configuration probes; only the stated video paths were exercised. A full H.264/AAC export path is therefore unqualified on this environment. VP8/Opus remains a candidate until actual audio mixing/encoding/sync tests in M3/M4.

[Captured reports](MEDIA_QUALIFICATION.json), [decoded-frame screenshot](screenshots/media-qualification.png), [fixture provenance](../../tests/fixtures/README.md).

## Safety and cleanup checked

Input is explicitly user-selected; no upload or remote URL source. Limits: 10 MiB, 10 seconds, 1920×1080. Only MP4/WebM containers are accepted by the exercise. Decoder/OffscreenCanvas/secure-context absence produces an explanation. Corrupt and oversized media fail without a success report. The decode timeout terminates stalled work after 15 seconds.

Successful paths call sample.close and input.dispose before transferring results; the page draws/closes the bitmap and terminates the worker before reporting release. Failure paths close resources in finally. Cancel terminates the worker, invalidates older generations and permits same-file retry (the file input is reset after selection). The cancellation test uses a deliberately stalled test worker, followed by a real decode retry; it does not count the test double as media evidence. Clear resets frame/report and revokes generated downloads; pagehide also revokes URLs and terminates decoding.

The fixture generator is a separately bounded ten-frame video-only job, not a cancellable general export service. Its controls prevent concurrent fixture jobs. Decode cancellation and timeout are qualified; general export cancellation/resource budgets await M4.

## Limits and implications

Only these tiny video fixtures and the stated Chrome/Linux environment are qualified. Audio samples, VFR, B-frames, stream offsets, encoder priming, font/color parity, large media, Safari/Firefox/mobile, hardware acceleration and offline cold start are unqualified. Positive probes can still fail at initialization or under resource pressure. The lab requires worker OffscreenCanvas and does not silently fall back to approximate video-element seeking.

The main editor does not import Mediabunny or the lab's worker/generator. Its preview is empty and playback/export stay unavailable. The production build contains a separate `/qualification.html` entry plus a media worker; both dev and built-artifact suites validate this isolation and actual behavior. Future hosting can omit this engineering page.

No native FFmpeg/ffprobe was available or installed in M1. Independent HTML video playback was used for the tiny-file smoke test. M4 still requires independently decoded full exported-output validation using the planned native tooling. The results narrow R1, but do not close timing, audio, performance or fidelity risks.

## Reproduce

Install the pinned toolchain and browser as described in README. Run the app and open `/qualification.html`; select `tests/fixtures/blue-vp8.webm` or generate a tiny fixture. E2E uses `npm run test:e2e`, and production artifacts use `npm run build` followed by `npm run test:e2e:production`. Use a headed run for actual display-context checks. Store the exact browser/config and report unsupported cases rather than treating skipped profiles as success.
