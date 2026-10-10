# Development status — Milestone 2

Historical snapshot of the approved M2 delivery. The later explicit M3 request supersedes this document's next-milestone gate; see [current STATUS](STATUS.md).

Date: 2026-10-10 (Asia/Kolkata). Owner-authorized M2, based on approved M1 commit `ee32b36510bd5c27db4b862d5b27c7f53e9caa77`. Branch: `feature/milestone-2-timeline`. No push, merge, public PR or deployment is performed. M3 is not started or authorized. [M1 historical delivery](MILESTONE_1_STATUS.md).

## Delivered functionality and architecture

Users can create/rename an empty project, import a bounded real video/audio file, add tracks and clips, move/trim/split/duplicate/delete, change track order/flags, select/seek/zoom, undo/redo, save locally and reopen the same valid editing intent. Defaults contain no fake assets. Numeric, keyboard and pointer edits call pure commands; gestures preview transiently and commit once. Cancel/Escape/lost capture discards previews. Linked A/V edits, collision/lock/source checks and batch rollback are atomic. Preview/playback/export remain visibly unavailable.

project-schema owns strict version-1 manifests and BigInt rational time; editor-core owns commands/queries/inverse branch history. One immutable document reference is adapted through Zustand; view state and native controllers remain separate. History is bounded to 100 transactions/8 MiB, structurally shares branches and resets on load. Content revisions increase through edits and undo/redo. [ADR 0007](../decisions/0007-timeline-and-persistence.md) resolves the roadmap's M3-only import restriction against the owner's real M2 placement requirement.

media-engine now provides worker-used metadata inspection plus IndexedDB projects/bindings, OPFS originals and bounded Blob fallback. SHA-256/metadata relink and stored-byte hash verification happen in workers before visible registration. Autosave debounces 500 ms, serializes writes with a newest-pending slot, CAS-checks revision and stops on error. Save status reflects actual completion. Current/prior recovery is explicit; failed bytes survive until recovery saves. Manifest restore makes a new project copy; backups exclude originals. Missing bindings preserve clips. Bindings are keyed by asset ID plus hash, preventing cross-project relinks from replacing different content; metadata identity ignores JSON property/stream order. Quota/conflict errors offer backup/retry or confirmed discard/reopen. Project switching guards lifecycle races. No media decoding or composition is connected to the player.

## Quality evidence

- Clean `npm ci` passed with Node 24.13.1/npm 11.8.0; no engine/peer bypass. Audit reported zero known vulnerabilities at execution.
- `npm run typecheck`, `npm run lint` (ESLint, package/lab boundaries, formatting) and production build passed.
- Unit/component suites cover state/schema/time, pure commands and autosave. Final validation covers 40 tests across seven files.
- Development and built-artifact Chrome suites each passed 27 real browser tests with zero skips; final rerun includes deterministic query ordering, per-tab reopen, explicit conflict recovery and asset-ID/hash isolation.
- 12 seeds × 80 randomized commands check invariants, rejection rollback and undo/redo equivalence. Repeated single-frame splits verify exact 30000/1001 timing with nonzero sourceIn and mixed source FPS.
- Browser tests cross real worker metadata/hash, VP8/WAV files, OPFS/IndexedDB, editing/gestures, project reload, backup/restore, corrupt-current recovery, missing media/relink and Blob fallback. Quota exhaustion is injected; two-tab CAS is real. Existing codec lab and responsive/keyboard tests remain enabled.
- Desktop and narrow screenshots were visually reviewed using only the owned synthetic VP8 fixture through normal import/edit actions: [desktop](screenshots/m2-workspace-desktop.png), [narrow](screenshots/m2-workspace-narrow.png). They are test evidence, not default project content.
- Exact license inventory has 306 declared lockfile entries (including npm's expanded optional bundled-platform records); no new library/version, paid service or upstream covered-source modification. Mediabunny's existing pin is promoted to the runtime metadata adapter. CI is configured but not executed remotely.

## Performance findings and limits

Environment: Linux x64, Intel Core i5-9300H @ 2.40 GHz, 8 logical CPUs/8 GiB RAM, Node 24.13.1, Chrome 154.0.8037.97. A 500-clip pure-core diagnostic during concurrent test runs measured one validated move around 29–88 ms and 1,000 interval queries around 9–31 ms. These are noisy single measurements, not a release budget or 500-clip gesture qualification. Whole-graph validation/history-size estimation and nonvirtualized UI need profiling for large projects; no GPU/preview/export performance claim is made.

M2 imports are ≤10 MiB/file, ≤1080p, ≤ten minutes and mono/stereo video/audio. New projects use 30 FPS; validated manifests support rational rates in [1,240]. Only normal rate is enabled. Timestamp precision is the media library's finite-seconds boundary, rationalized once; edits do not accumulate drift. VFR/B-frame/color/pixel-aspect/decoder fidelity, broad codecs/platforms and linked real A/V playback need M3 qualification. Text/effect/unknown schema records fail safely; image references are schema-supported, but image/text import/placement is not enabled. SourceOut is redundant only as a strictly checked derivation. Storage eviction remains possible. Orphan staged bytes are conservatively retained, so cancelled imports may consume quota until safe cleanup is added. Large-file streaming/hash and recovery tooling remain M3 work. Application licensing remains an owner decision before distribution.

## Next gate

M2 meets its real editing/save/reopen acceptance scenario; owner review is next. See [local PR and file inventory](MILESTONE_2_PR.md). Do not begin M3 until explicitly authorized. Its first slice should qualify real stream/sample metadata and seek fidelity, then implement synchronized composition/playback using this immutable document and source mapping.
