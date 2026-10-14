# Project format and persistence

Current feature branch: M6 implements schema v3 under qualification, extending M5's validated media/title/caption documents with fixed visual-effect slots and transition descriptors. See [ADR 0015](../decisions/0015-adaptive-visual-effects.md) and [M6 status](../implementation/MILESTONE_6_STATUS.md). Complete v1/v2 documents validate before migration. Older implementation sections below are historical; unknown versions, keys, effects and extensions remain rejected.

## Document structure

File extension: `.clipcraft.json`; UTF-8 JSON manifest with format identifier `clipcraft` and integer `schemaVersion: 3` (validated v1/v2 manifests migrate in memory). One root contains project ID/name, monotonically increasing revision, creation/update timestamps (informational UTC), `activeSequenceId`, asset records, and sequence records. MVP permits exactly one sequence. IDs are opaque strings; references must resolve, and unknown versions are never rewritten silently.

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

## M2 implementation and version boundary (historical baseline)

Public types in `packages/project-schema/src/model.ts` are the executable wire contract. Current asset/clip kinds are video/audio/image; the UI imports/places video/audio only. Text/effects/keyframes/extension bags are not accepted yet and must receive an explicit validated schema evolution before authoring. Unsupported fields/versions fail without rewriting stored bytes; no migration or read-only render capability is claimed. Structural validation checks exact keys, bounds, canonical rationals, unique IDs, full reference graph, track membership/compatibility, overlap, source intervals, linked pairs, fades and 24-hour extent. The parser bounds UTF-8 JSON to 10 MiB and scans nesting before JSON.parse. Names/IDs/array/rational budgets follow the design; native resources and unsafe prototype keys are rejected.

The wire fields `Stream.start/duration` mean common-origin streamStart/streamDuration, and `Clip.rate` means the designed speed rational. `sourceOut` is stored as required by the M2 task, but strictly derived/validated against duration and sourceIn so it cannot disagree. Stream descriptors currently record codec string, oriented dimensions, rotation, pixel-aspect policy, SDR/presentation timing and nullable source FPS; complete decoder configuration, color/PTS qualification and image/text support belong to M3. Library timestamps are converted once from finite decimal seconds to rational strings; integer-frame and rational edits thereafter are exact. This does not claim recovery of finer container timestamps beyond the library's numeric boundary.

`LocalRepository` owns IndexedDB `projects` (current/prior JSON plus CAS revision pointer) and `bindings` (keyed by asset ID + hash; asset metadata and OPFS path or bounded Blob). Writes to projects are transactional, optionally Web-Locks serialized, and always revision-CAS checked. Corrupt current snapshots require explicit prior recovery; corrupt bytes survive until a recovered revision successfully saves. Current/prior pointer IDs and revisions are checked. Autosave waits 500 ms, has one active write and one newest pending slot, and stops after failure until explicit retry. Switching waits for saves and blocks edits during loading; failed saves block switching unless the user explicitly confirms discard/reopen. Browser-close dirty warnings do not attempt asynchronous unload saving.

Imports stage a unique OPFS object, close it, verify byte length and SHA-256 in a worker, then commit its binding before document registration. When OPFS is absent, ≤10 MiB Blobs use IndexedDB. Errors/cancellation before binding leave no visible asset. Unreferenced staged objects/bindings are retained conservatively; destructive orphan cleanup and large-file streaming hashes remain M3 work. No automatic deletion can remove bytes needed by current/prior snapshots or undo. Reopen checks binding/hash identity and byte length; relink verifies both original hash and inspected metadata. It does not continuously rehash every asset at startup.

The Projects menu creates/saves/opens, explicitly recovers prior revisions, downloads manifests (without bytes), and restores validated manifests as new copies to avoid overwriting existing project identities. Missing bindings retain all editing intent, mark media unavailable and offer original-file relink. Storage eviction/denial/quota and other-tab conflicts stay visible; originals and manifests require separate backups.

Per-tab sessionStorage remembers only the active project ID; denial falls back to the newest stored project. It stores no media or authoritative document. Binding identity includes content hash so different restored projects can reuse an opaque asset ID without overwriting each other’s original bytes. Metadata matching ignores display labels and JSON property/stream order.

## M3 persisted properties and runtime boundary

No wire fields or schema version change. Visual/audio properties and sequence width/height now have validated undoable commands and a shared preview evaluator. `Clip.enabled` also supports an audio-only mute command, preserving the linked video's enabled state and all paired timing. Output aspect derives from sequence dimensions; preview scale is transient. Playback clocks, workers, bitmaps, PCM, AudioContext and source nodes remain outside the manifest. Seeks/playback never change revision or autosave content. Unsupported formats/features are rejected by capability evaluation; saved editing intent is preserved. Images/text, large-file streaming and conservative staged-byte cleanup remain unimplemented; M3 resource release concerns decoded/runtime resources, not destructive original-file GC.

## M3.1 storage upgrade and selected streams

Project manifests remain version 1. Explicit video-only import records only the video stream while preserving original file size/hash and common time origin. Reopening/relinking obeys that selection; unsupported audio is never reintroduced silently. The runtime IndexedDB database upgrades from version 1 to 2, retaining projects/bindings and adding `staging`. Binding insertion and stage removal are atomic within IndexedDB; OPFS verification completes first. Per-stage Web Locks prevent cleanup of another tab's live job. Abandoned uncommitted stages are recoverable on startup; committed originals remain conservatively retained. Without Web Locks recovery cleanup is deferred. Older M3 code requesting database version 1 cannot reopen an upgraded database. Backups/originals remain required. [ADR 0009](../decisions/0009-resource-aware-media-import.md).

## M5 executable static-content contract

Public `model.ts`/`validation.ts` are authoritative. Media clips retain their original exact asset/stream/source/rate fields. `TextClip` and `CaptionClip` retain common identity/track/start/duration/transform/audio/enabled fields but require `assetId`, `streamId`, `sourceIn`, `sourceOut`, `rate` and `linkGroupId` to be null. Text adds `text`/`style`; captions add `text`/`captionGroupId`. Sequence `captionStyles` holds unique `{id, style}` groups. Text/caption clips are visual, share existing no-overlap/lock/history rules, and split/trim by timeline frames without fabricated source times. Unused groups are pruned on delete/remove-track and restored by undo.

Styles have exact keys `fontId`, `fontHash`, `fontSize`, `boxWidth`, `boxHeight`, `align`, `fill`, `outlineWidth`, `outlineColor`, `background`. Only the two bundled font ID/hash pairs are accepted. Text is plain, ≤2000 code points/16 lines with bounded controls; glyph/box capability is checked before rendering. Layout uses sequence pixels and fixed 1.4× line spacing; no stored DOM, FontFace or native bitmap. Caption groups are bounded to sixteen. Still images have original-byte asset records and oriented dimensions; text never enters asset/relink storage.

The preserved v1 model/validator first checks all old fields/invariants, then migration changes only the schema number and adds empty group arrays. Existing identifiers/assets/media/times/revision are preserved. Repository loading reports an in-memory migration; loading alone queues no save. Explicit save increments revision and writes v2 through CAS; ordinary edits also persist v2. Prior snapshots remain readable/recoverable. No IndexedDB store/version change, automatic downgrade or older-app v2 support is claimed.

Caption sidecars are interchange files rather than serialized native resources: ≤1 MiB/500 plain UTF-8 cues, floor start/ceil end to frames with confirmation, nearest-millisecond export with upward ties. Overlap, malformed/unsupported markup/settings and output-byte overflow fail atomically. Saved project timing remains integer frames/canonical rational FPS.

## M6 executable schema-3 contract

Every visual clip has an exact-key `visualEffects` object with nullable `preset`,
`brightness`, `contrast`, `saturation`, `blur`, `fadeIn` and `fadeOut` slots. Audio clips
require `visualEffects: null`. Adjustment descriptors are `{version:1, enabled, amount}`;
preset descriptors add a fixed preset name and intensity; fade descriptors have signed
local `startFrame` and positive `durationFrames`. Disabled descriptors still validate
their versions/ranges. Signed starts retain the fade phase across trims and splits.

Each sequence has `transitions: []`. An edge has exact fields `id`, `version`, `enabled`,
`trackId`, `fromClipId`, `toClipId`, `kind`, `durationFrames`. Adjacent clips on one visual
track determine the cut; edges do not store separate absolute timing or shift clips.
Validate overlap, real video handles, active fade conflicts and contributing-layer
limits. Inactive edges retain their descriptors and revalidate when enabled again.

The preserved v2 validator rejects schema-3 fields before migration. Migration changes
only the version and adds neutral visual slots/null audio slots and empty edge arrays;
identities, revisions, media/text/caption data, source times and audio remain intact.
The v1 path first performs its existing strict migration, then adds these neutral fields.
Loading alone writes nothing. Explicit save/edit writes v3 through existing CAS/autosave;
prior snapshots and backups remain recoverable. Restore retains original bytes and
creates an ordinary new project identity. The IndexedDB store/version is unchanged.
