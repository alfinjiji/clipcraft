# ADR 0005: Optional backend and local inference

Status: accepted by owner; future services unimplemented. Date: 2026-10-10.

## Context

Authentication, cloud sync/rendering and AI may be useful later, but local editing must not require paid APIs or service operation. AI wrappers and weights have separate performance/license constraints.

## Decision

Do not initialize backend or AI infrastructure in M0/MVP. Introduce Laravel when authentication/sync/asset/job responsibilities justify it. Render workers and inference are separate deployments behind explicit job contracts. Investigate CPU-first whisper.cpp for captions first, and segmentation/enhancement independently; no models are selected/downloaded yet. Service outages leave local editing usable. User initiation is required for media transfer and applying suggested edits.

## Alternatives

Mandatory cloud APIs simplify some ML work but violate initial budget/privacy/local requirements. Embedding all inference in the web app increases download/startup/memory costs. A single Laravel request handling encode/inference risks long-running resource contention. Premature service scaffolding consumes solo maintenance capacity.

## Consequences and revisit gate

Optional services need explicit health/progress/cancel/version boundaries and deployment instructions when implemented. Caption timing must use core exact time and render identically in export. Model licensing, CPU feasibility, accuracy, download consent and local-service origin restrictions are reviewed in M6; backend introduction requires an approved product/architecture plan. No paid dependency is adopted without owner approval.
