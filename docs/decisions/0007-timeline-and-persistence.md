# ADR 0007: Executable timeline, bounded history and durable revisions

Status: implemented under owner-authorized M2. Date: 2026-10-10. Preserves ADRs 0001–0005; advances ADR 0006's M1-only boundary.

## Context and resolved inconsistencies

The owner approved M1 commit ee32b36510bd5c27db4b862d5b27c7f53e9caa77 and explicitly requested real timeline editing and save/reopen. Repository gates still said M2 was unauthorized. The roadmap delayed real media import until M3, which would prevent M2 users adding genuine clips. The task also requires sourceOut/duration, while the design derives source span.

## Decision

Implement the schema/time model, pure transactional engine, bounded structural-sharing branch inverses, React gesture adapter and local storage. Clip sourceOut is serialized but strictly validated against sourceIn/duration/rate. Keep content history separate from selection/seek/zoom. Commit one transaction per pointer gesture; cancellation discards preview. Linked A/V editing is atomic and locks/collisions/source bounds reject the whole transaction.

Bring only bounded primary-stream video/audio metadata, identity hashing, byte storage and relink into M2. Reuse pinned Mediabunny 1.61.3 behind media-engine in app-owned workers. Limit files to 10 MiB, 1080p/ten minutes/mono-stereo; verify stored bytes before binding. This is metadata/storage adoption, not decoder/rendering qualification. No additional library or paid service is added.

Use transactional IndexedDB current/prior snapshots, optional Web Locks and mandatory revision CAS; 500 ms autosave with one active write/latest pending slot and no unbounded retry. Recovery and discard are explicit user actions; manifest restore creates a new project copy. Keep originals in OPFS with bounded IndexedDB Blob fallback when OPFS is absent. Native resources never enter manifests. Orphans are retained conservatively until safe staging cleanup is implemented.

## Alternatives and consequences

Synthetic ordinary projects would fail the owner's real-functionality requirement. Full M3 decoding/preview would exceed authorized scope. Pointer-event snapshots or an unbounded history log would inflate memory and fracture undo. Bare localStorage cannot provide the required atomic revisions or byte bindings. A single-writer lock alone cannot prevent stale overwrites, so CAS remains mandatory.

Current schema rejects unknown fields/versions and unsupported text/effect records safely; future extensions require documented validation/version evolution. Core editing is exact after a one-time finite-decimal media timestamp conversion; container/native PTS reconstruction and actual VFR frame fidelity need M3 qualification. Bounded whole-file hashing runs only on ≤10 MiB files in workers; larger imports need streamed hashing. UI scale/performance and broad browser/color/codec support remain qualification gates. Stop after M2 delivery; M3 needs separate authorization.
