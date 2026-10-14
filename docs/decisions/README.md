# Architecture decision records

ADRs 0001–0005 form the owner-approved M0 baseline. ADR 0006 records the owner-authorized M1 boundary; ADR 0007 records the M2 timeline/persistence implementation and bounded import scope. Runtime-dependent assumptions remain qualification gates rather than proven compatibility.

- [0001 Local-first modular monorepo](0001-local-first-monorepo.md)
- [0002 Exact timeline time and transactional commands](0002-exact-time-and-commands.md)
- [0003 Shared browser rendering and capability-dependent export](0003-browser-media-and-rendering.md)
- [0004 Portable manifests and local durable storage](0004-project-persistence.md)
- [0005 Optional backend and local inference](0005-optional-services-and-ai.md)

- [0006 Foundation scope, state and isolated qualification](0006-foundation-scope-and-state.md)

For a significant new choice, add the next numbered ADR with status/date, context, decision, alternatives, consequences and validation/revisit conditions. Supersede old decisions with links; do not erase their rationale. Routine implementation choices belong in feature docs/PRs.

- [0007 Executable timeline and durable revisions](0007-timeline-and-persistence.md) — owner-authorized M2 implementation and bounded media scope adjustment.
- [0008 Synchronized preview](0008-synchronized-preview.md) — M3 worker ownership, shared composition/audio, bounded pre-roll and master-clock decisions.
- [0009 Resource-aware media import](0009-resource-aware-media-import.md) — M3.1 native AAC/MP3, chunked identity/storage, explicit stream selection and scaled preview.

- [0010 Bounded sequential preview decoding](0010-sequential-preview-decoding.md) — M3.1 playback correction, native iterator ownership and Canvas reuse.

- [0011 Playback freshness at the Canvas write](0011-playback-presentation-freshness.md) — M3.2 strict timing stabilization.

- [0012 Offline browser video/audio export](0012-offline-video-audio-export.md) — immutable offline traversal, shared full-resolution composition/mixing, qualified VP9/Opus, OPFS staging and cooperative cancellation.

- [0013 Optional developer containers and handoff](0013-developer-containers-and-handoff.md) — pinned non-root developer tooling, safe cleanup, separate browser qualification and Creator-First sequencing.

- [0014 Static visuals and caption documents](0014-static-visuals-and-caption-documents.md) — M5 versioned migration, verified bundled fonts, shared static composition and exact caption interchange.

- [0015 Shared adaptive visual effects](0015-adaptive-visual-effects.md) — M6 schema/effects, explicit preview approximation, original-grid export and bounded worker ownership under qualification.
