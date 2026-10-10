# ADR 0009 — Resource-aware media import

Status: accepted for owner-authorized M3.1, 2026-10-10. Supersedes M2/M3's temporary 10 MiB/1080p/ten-minute envelope; historical evidence remains intact. Export is outside this decision.

## Context

M3 rejects AAC before native probing, omits MP3 formats, repeats inspection during verification, and reads entire files for SHA-256. Workspace, inspection, repository and preview independently cap size. Failed OPFS stages lacked a recovery journal. Actual Chrome decodes AAC/MP3 independently of unavailable AAC encoding. Container recognition is not codec support.

## Decision

Keep Mediabunny 1.61.3 and native WebCodecs. Add MP3 recognition and qualified AAC/MP3 with configuration and sample checks. Unsupported optional audio offers an explicit video-only retry after video validation; no binding/document exists before that choice. Saved stream selection records the decision; relink applies it again. Preserve original bytes and the shared clock.

Read/hash in one-MiB chunks in workers using pinned MIT-licensed @noble/hashes 2.4.0. CustomSource has an eight-MiB cache, bounded file-system prefetch, and rejects header/packet windows above 32 MiB before reads. Verification hashes stored bytes without repeating decode. Progress reports completed bytes; worker updates occur at most ten times per second except stage transitions/completion. Use a 60-second inactivity deadline. Cancellation terminates workers, aborts writers and removes stages.

Use OPFS through the measured 2 GiB I/O boundary. IndexedDB Blob fallback remains 10 MiB. Estimate quota with twice the original bytes plus 64 MiB reserve; also catch real write/commit failures. Close, length-check and rehash stages before binding registration. Version-2 IndexedDB adds a journal, preserving projects/bindings. Binding insertion/journal removal share one transaction. Per-job Web Locks protect live imports during startup cleanup; check bindings and recheck the journal after acquiring the lock. Without Web Locks defer abandoned-stage cleanup. Committed originals remain for current/prior projects/history; this is not original-byte garbage collection.

Replace ten minutes with the schema's 24-hour ceiling; actual qualification covers 601 seconds. Limit oriented pixels to 3840×2160 (portrait allowed), checking container/config dimensions before decode and sample dimensions before use. Reduce preview bitmaps to 960 pixels per axis before caching; preserve original dimensions and normalized geometry. Native decoding still occurs at source resolution. Existing 64 MiB/12-bitmap and eight-MiB PCM limits exclude some browser/native/GPU allocations. No proxy file is generated.

## Alternatives

Whole-file SubtleCrypto or Web Audio decodeAudioData recreates the bottleneck and lacks the bounded timestamp contract. Runtime FFmpeg/Wasm requires payload, threading, license and resource qualification; it is not justified for codecs the qualified browser already decodes. Existing PCM WAV/Opus and explicit local conversion guidance remain recovery options when native AAC/MP3 is unavailable. HTML seeking is not an exact-frame fallback. Defer a complete proxy/transcode subsystem until representative 4K measurements justify it. Development-only FFmpeg creates/independently validates owned fixtures.

## Consequences and revisit conditions

The 2 GiB padded MP4 qualifies hash/write/verification/reopen/seek I/O; a separate 19.95 MiB encoded H.264 file qualifies actual compressed media. Neither proves arbitrary camera files or long/4K throughput. Upgrades close old connections; M3 code opening database version 1 cannot operate after upgrade. Keep backups. Unsupported audio never becomes silent fallback. Native decoding can fail after probing. MP3 delay/padding is measured, not promised gapless. Expand codecs/rates/packet budgets/proxies with owned media and resource evidence.

[Before failures](../implementation/MILESTONE_3_1_BEFORE.json), [production large I/O evidence](../implementation/MILESTONE_3_1_LARGE_IMPORT_PRODUCTION.json), [status](../implementation/STATUS.md). API references: [Mediabunny source options](https://mediabunny.dev/guide/reading-media-files), [WebCodecs](https://www.w3.org/TR/webcodecs/).

## Owner-media follow-up

A real 118.12-MiB H.264/AAC recording exposed a BT.601 PAL SDR false rejection. The bounded/native design remains unchanged; inspection/preview now share a color guard and qualify PAL metadata with an owned fixture. Anonymized owner-media results cover verified storage/reopen/last-frame seeks and linked edit/history smoke checks, without a sustained-playback or arbitrary-two-GiB-camera promise. Browser-only per-file conversion consent is a preference for a separately reviewed future scope, not an implementation delivered by this decision.
