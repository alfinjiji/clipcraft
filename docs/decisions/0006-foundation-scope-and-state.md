# ADR 0006: Foundation scope, state and isolated qualification

Status: implemented under owner-authorized M1. Date: 2026-10-10. Preserves ADRs 0001–0005.

## Context and resolved gaps

The owner authorized the frontend foundation from M0 commit 4bfc48e. M0 documents still said owner review was pending; update their status, not their architecture. M1 requests name editing and aspect/preview controls while the full document and persistence belong to M2. M1 also requests initial package boundaries while the architecture prohibits empty implementation scaffolds. The roadmap mentions encode/mux qualification, while the task's explicit media exercise focuses on decode/display.

## Decision

Keep four small workspaces with actual identity/availability contracts only. Do not implement the version-1 document, time arithmetic, timeline commands/history, codecs or render graph. The active project is a session identity reference; no asset/clip/track arrays exist in Zustand. Name editing is transient with a 120-character UI bound (the future manifest's distinct name limit remains defined in PROJECT_FORMAT). Always show that persistence is unavailable.

Settings (preview shape/scale), panel layout, selected tool/item reference and unavailable transport are separate store fields. Workspace geometry changes are views only; they do not claim to change output/sequence settings. Tracks/ruler are explicitly labeled guides, with zero actual timeline duration. Disabled operations carry accessible reasons.

Use `/qualification.html` with an independently built page/worker. It imports the media library without production-editor imports. Decode bounded local files in a worker; transfer a bitmap and close resources before reporting success. Include a bounded ten-frame video-only encode/mux generator to satisfy the roadmap's feasibility gate. Keep audio support checks distinct from real audio output qualification. No runtime editing/preview/export engine is introduced by this exercise.

## Alternatives and consequences

Initializing the full project schema or pretending to save would move M2 work into the foundation. Duplicating media/timeline arrays in UI would violate the approved boundary. Empty packages add no executable contract; large processing adapters are premature. Putting the lab in the production editor would confuse genuine import/export capabilities with technical experiments.

This release is useful for validating workspace interactions and media feasibility, not editing videos. Tests exercise geometry, accessibility, true unavailable states, actual codec decode/encode and failure recovery. The lab ships as a separate artifact in the local multi-page build; it can be excluded from a future public deployment. M2 supplies the authoritative document/commands/storage behind these ports after approval.

M2 evolution: the owner subsequently authorized the document/commands/storage implementation. [ADR 0007](0007-timeline-and-persistence.md) advances this implementation boundary while preserving M1 history and the approved architecture.
