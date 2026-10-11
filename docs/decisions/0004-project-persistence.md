# ADR 0004: Portable manifests and local durable storage

Status: accepted by owner for M1 implementation. Date: 2026-10-10.

## Context

Editing intent must survive reloads while keeping original bytes immutable. Browser storage differs by environment and can disappear. Raw handles and object URLs are not portable project references.

## Decision

Versioned validated JSON manifests reference stable asset IDs/hashes; local storage bindings are separate. Use IndexedDB transactional current/prior snapshots and OPFS staged media bytes, with a bounded Blob fallback. Autosave tracks actual committed revisions; revision conflicts prevent silent tab overwrites. Relink missing assets using hashes/metadata. JSON backup explicitly excludes original media. No destructive automatic asset GC in MVP.

## Alternatives

localStorage is synchronous/string-only and unsuitable for media. Keeping all files in memory loses work on reload. File handles alone lack cross-browser/portable access. Bundling all media into JSON creates large buffers and inefficient copies. A mandatory cloud database conflicts with local-first budget/privacy. Full ZIP archives are useful later but require streaming and archive safety design.

## Consequences and revisit gate

Two storage technologies lack a shared transaction, so staging/recovery is required. Hashing and backup UX add cost but make missing-file handling credible. Quota/clearing failures remain user-visible limits; persistence requests cannot replace backups. M2/M3 must prove interrupted-save/import recovery and relink. Revisit portable archives and optional synchronization as distinct later features.
