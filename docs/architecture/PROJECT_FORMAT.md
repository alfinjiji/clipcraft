# Project format and persistence

Status: approved normative design for version 1; executable document validators/schema are planned for M2. M1 exports only session identity/name normalization, not this persisted schema.

## Document structure

File extension: `.clipcraft.json`; UTF-8 JSON manifest with format identifier `clipcraft` and integer `schemaVersion: 1`. One root contains project ID/name, monotonically increasing revision, creation/update timestamps (informational UTC), `activeSequenceId`, asset records, and sequence records. MVP permits exactly one sequence. IDs are opaque strings; references must resolve, and unknown versions are never rewritten silently.

Asset records contain ID, display name, media kind, byte length, SHA-256 content hash after streamed hashing, and selected stream metadata. Root `assets` and `sequences` are arrays; each sequence has `tracks` and `clips` arrays, and each track has a `clipIds` array. IDs provide identity; array positions do not. Video streams include codec/config descriptor, width/height, rational duration, timebase/PTS information, pixel aspect and orientation, color metadata, and optional source FPS. Audio streams include codec, channels/layout, sample rate, rational duration and timing offset. Images include decoded dimensions. Normalize stream PTS onto a common nonnegative asset origin; record rational `streamStart` and `streamDuration` for each timed stream and preserve inter-stream offsets for synchronization. Clip sourceIn uses that common clock. Linked audio emits silence outside its declared coverage within the paired video span; standalone audio placement uses its actual stream bounds. Unsupported metadata stays in a bounded namespaced extension bag or is rejected explicitly; never trust a filename for codec identification.

Sequence records contain ID/name, width/height, rational FPS, background color, fixed SDR color policy, audio sample rate (48 kHz default), channel layout (mono/stereo input to stereo mix), `trackOrder`, tracks, and clips. Duration is derived from the greatest clip end, rather than a second conflicting duration field. Empty projects are valid; empty-sequence export is rejected.

Track records contain ID/name, kind, visible/muted/locked flags and clip IDs. Visual visibility and audio mute are separate fields with kind validation. Clip records contain ID, trackId, kind, startFrame, durationFrames, optional assetId/streamId, canonical sourceIn rational, speed rational, linkGroupId, visual/audio parameters, and type-specific payload. Audio requires stream reference; text uses a text payload; image has no timed source span. Cross-reference validation enforces track compatibility and timeline invariants.

Visual parameters: position in output pixels relative to canvas center, scale factors, clockwise rotation in radians, normalized crop margins, opacity [0,1], and fit mode. Defaults yield a centered contain-fit image. See RENDERING for transform order. Audio parameters: gain in dB (bounded -96 to +12) and linear fade durations in clip-local frames; validate fade-in + fade-out <= duration. UI can display alternate units but persistence has one meaning.

Text payload: plain text, font family/weight/style, output-pixel font size, line height, fill color, alignment, layout box, and explicit wrapping. No HTML. Bundle a redistributable default font later; custom fonts require verified availability/rights and resource storage. Never silently use a different font for export.

## Effects and keyframes

Reserve optional versioned `effects` and `keyframes` arrays, empty in MVP. Future effect records have ID, namespaced type, effect version, ordered parameters and enabled state; keyframes have property path, clip-local frame offset, value, and interpolation identifier. Unknown effects are preserved in read-only recovery mode and block preview/export of affected content. M5 introduces executable effect schemas and migrations. Do not serialize undocumented arbitrary executable expressions or shader code from a project.

## Serialization, validation and migration

JSON numbers represent bounded safe integers or bounded finite visual/audio parameters. Rational seconds serialize decimal strings and are canonicalized with BigInt internally; reject zero/negative denominators, oversized integers and noncanonical values at normalization. IDs and string lengths are bounded. Initial manifest import defaults: 10 MiB JSON, 1,000 assets, 256 tracks, 10,000 clips, one sequence, nesting depth 32, 128-character IDs, 1,024-character display names, 100,000 characters per text payload, and 64 decimal digits per rational component. Bound sequence extent to 24 hours. These parser limits differ from the much smaller tested performance envelope; revisit them with measurements. M2 implements these checks before expensive parsing/validation where possible; at least test malformed JSON, extreme arrays, `__proto__` keys, dangling references and overflow.

Validation order: envelope/version → structural types and size budgets → reference graph → timeline/source bounds → capability evaluation. A valid schema is not proof that codecs/fonts are available. Errors identify field/asset/clip and recovery action. Keep migrations pure, deterministic, version-by-version, fixture-tested, and non-destructive. Back up the pre-migration document; commit the new revision only after full validation. Newer schemas open as an explanatory read-only state or fail safely, never downgrade in place.

## Storage responsibilities and portability

The document is portable editing intent. Runtime storage bindings are separate: asset ID → OPFS object/IndexedDB Blob/user file handle. Do not persist absolute local paths, blob URLs, File objects, decoder state or browser handles in exported JSON. Local asset records may carry a hash/name hint for relinking; a manifest does not contain media bytes and is not a complete backup.

ProjectRepository uses IndexedDB for current and previous valid snapshots plus revision pointer; keep one known-good prior snapshot. AssetRepository prefers OPFS byte streams, falling back to bounded IndexedDB Blobs when unavailable. File picker handles are an optional optimization, never the sole recovery path. Storage estimate/persistence requests help users plan capacity but do not guarantee protection from clearing data. [Browser storage behavior](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria), [OPFS](https://developer.mozilla.org/en-US/docs/Web/API/File_System_API/Origin_private_file_system).

## Atomicity, autosave and recovery

OPFS and IndexedDB do not share a transaction. Import writes a staged asset, flushes/verifies its length/hash, then commits its metadata/binding in IndexedDB. On restart remove unreferenced staging files after checking live revisions/jobs/history. Never advertise an import as durable before this completes.

Autosave after 500 ms without a committed edit, with at most one save in flight and a latest-revision pending slot. Commit snapshot and current pointer in one IndexedDB transaction. Update saved revision only on success. A stale save cannot overwrite a newer revision. Quota/transaction failures preserve the previous snapshot, mark unsaved state and offer manifest download; do not keep retrying without limit. Use a single-writer lock where supported and revision compare-and-swap so multiple tabs cannot silently overwrite.

Startup validates the current snapshot; if corrupt, offer the prior valid snapshot without destroying the failed bytes. Missing bindings mark assets unavailable, preserve clips/edits, and allow relink by user-selected files. Verify hash/stream metadata; a deliberate replacement with different content is a separate undoable operation. Hashing happens in a worker using bounded chunks; whole-file reads for large media are disallowed. Unresolved assets block export. Save-before-close cannot rely on asynchronous unload handlers; surface dirty/saving/error state during editing.

## Backup and garbage collection

MVP supports manifest download/upload and relink, alongside local stored bytes; explain that backing up originals separately is necessary. A self-contained archive is future work and must address streaming, path traversal and decompression budgets. Byte deletion requires absence of references in current/prior snapshots, history, live jobs and other projects; no automatic destructive cleanup in MVP. Thumbnails/waveforms are disposable caches keyed by asset hash and algorithm version. Test interrupted import, failed autosave, corrupt snapshots, missing bytes, denied persistence and tab conflicts.
