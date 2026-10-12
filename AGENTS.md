# ClipCraft engineering instructions

## Purpose and current gate

ClipCraft is an independently built, local-first browser video editor for creators. Prefer free and open-source technology and original code, branding, and assets. Editing must be non-destructive and exported media must reflect every supported edit.

Milestones 0–2 were approved. The owner explicitly authorized Milestone 3 media playback and synchronized preview from commit c0d12106592922b88f4df5b1b028aa8d7f799fec. M3 was completed locally at b09e1fb0fffe8220033b30ecff27b4b0fe43161f. The owner explicitly authorized M3.1 import fixes: native AAC/MP3, resource-aware large-file persistence, scaled higher-resolution preview and qualification. Preserve the original M3 checkout; this work uses an isolated worktree. M3.1 evidence lives in STATUS. The repository has exact timeline commands/history, local snapshots and bounded worker/Canvas/Web Audio playback. **Do not begin Milestone 4 or implement export until the owner reviews M3 and authorizes it.** Read [README](README.md), [product scope](docs/PRODUCT.md), [system design](docs/architecture/SYSTEM.md), and [ROADMAP](docs/implementation/ROADMAP.md) before work. Evidence lives in [STATUS](docs/implementation/STATUS.md).

Run `npm run typecheck`, `npm run lint`, `npm run test`, `npm run build` and relevant dev/production Playwright suites. Lint checks public package imports and formatting. Use pinned toolchains and `npm ci`; never bypass engine checks. Keep `apps/web/qualification` separate from editor imports. Production inspection/decoding belongs to media-engine and app-owned workers. No decoding occurs in React or pure core; saved manifests contain no native resources.

## Historical M3.2 gate

M0–M3.1 are merged at ae932b9. The owner authorized M3.2 playback timing stabilization after the mandatory M4 production baseline failed. Work on `feature/milestone-3.2-playback-timing` in an isolated worktree; preserve historical branches and the original M3 checkout. Retain the strict <40 ms software presentation/audio-clock requirement, record repeated real-media evidence and commit locally. No push/merge or M4 export implementation in this task. After owner approval and merge, rerun M4's complete baseline before proceeding. See [M3.2 status](docs/implementation/MILESTONE_3_2_STATUS.md).

## Historical M4 gate

The owner renewed M4 authorization after M3.2 merged at e5b60ba. A fresh complete baseline passed before implementation. Work locally on `feature/milestone-4-export` in an isolated worktree; preserve main/historical branches. M4's video/audio foundation reuses shared composition/mixing, qualifies real output independently, and keeps format/audio limitations explicit. No push, merge, M5, or full-MVP release claim is authorized. Image/static-text/font delivery remains a separate full-MVP dependency. See [M4 evidence](docs/implementation/MILESTONE_4_STATUS.md).

## Current gate and shared handoff

M5 PR #10 is merged at 81fd340, including its preview-resize CI correction. The owner approved [M6 plan](docs/implementation/MILESTONE_6_PLAN.md), then the [WebGL2 amendment](docs/implementation/MILESTONE_6_REVISED_ARCHITECTURE.md), both subject to mandatory feasibility/correctness/performance/resource gates. Fresh mandatory native/Docker baselines passed and the M6 feature branch was created. CPU and the isolated shared WebGL2 prototype both fail throughput on this software-GPU executor; [current GPU status](docs/implementation/MILESTONE_6_WEBGL_STATUS.md) preserves all findings. **Full implementation remains stopped at the owner's explicit failed-gate restriction. The owner subsequently authorized committing/pushing the isolated study and creating a draft PR for review while hardware evidence is pending.** The owner permits a GPU-enabled cloud host and selected **headed desktop Chrome using the user’s system GPU as the default when no cloud GPU host is supplied**. Qualify the same approved backend on that accessible hardware before continuing the full feature set; see [local qualification](docs/development/M6_LOCAL_GPU_QUALIFICATION.md). No new backend or threshold/quality/scope change without approval. Read [AI_HANDOFF](docs/implementation/AI_HANDOFF.md), [CPU evidence](docs/implementation/MILESTONE_6_STATUS.md), [M5 status](docs/implementation/MILESTONE_5_STATUS.md), and [CREATOR_FIRST](docs/roadmap/CREATOR_FIRST.md). Conditional commit/push/PR/CI authorization applies only after complete successful implementation and mandatory validation; no completed-feature or merge-ready M6 publication while a required gate fails. The explicitly authorized draft contains qualification code/evidence only. Never merge automatically or begin M7. Preserve originals/history/browser storage and every existing assertion.

## Architecture and boundaries

- Prioritize timeline correctness, non-destructive editing, preview accuracy, rendering correctness, performance, extensibility, then UX.
- React presents state; pure TypeScript domain commands implement edits. Zustand adapts state to UI and must not become a second project model.
- `project-schema` owns serialized types, validators, versioning, and exact time utilities; `editor-core` owns commands, history, and timeline queries.
- `media-engine` owns codecs, containers, asset I/O, persistence adapters, and resource lifetimes. `rendering` owns composition and shared audio evaluation. Neither imports React or Zustand.
- Timeline widgets remain an application feature initially. Create packages only when the documented boundary has an implementation. No generic `shared` dumping ground or premature services.
- Preview and export evaluate one immutable project snapshot through the same composition rules. Keep capability detection explicit; never assume container support implies codec support.
- Laravel, native render services, and AI are optional future systems. Basic local editing must never require authentication, a server, a paid API, or a GPU service.

## Coding standards

Use strict TypeScript, explicit public interfaces, discriminated unions, validated external inputs, immutable domain updates, and structured errors. Avoid `any`, circular imports, hidden mutation, floating-point timeline accumulation, and module-level media side effects. Separate components, commands, selectors, workers, and adapters. UI components do not decode media or encode exports.

Sequence boundaries use integer frames; source time and frame rates use canonical rationals. Convert to floating point only at browser/display boundaries. Use half-open intervals throughout. Keep File, Blob, handles, object URLs, decoders, frames, and AudioContext out of serialized project data.

## Real functionality

Never fabricate projects, simulate progress, or add controls that suggest unsupported editing works. A new project starts empty. Fixtures belong in tests; examples, if later added, require explicit labels and user action. Disable unavailable operations with a specific reason or omit them. Playback, persistence, and export successes require actual completed operations. Never silently drop an effect, mute unavailable audio, substitute a codec, or export with missing assets. Document any approximation.

## Testing and performance

Follow [TESTING](docs/implementation/TESTING.md). Test command invariants, inverse operations, source mapping, persistence failures, cancellation, and rendered frames/audio with deterministic owned fixtures. Integration tests must cross real boundaries; mocks alone do not validate media. Run relevant checks, fix failures, and record exact results. No claiming tests passed when tooling or hardware prevented execution.

Keep decoding, hashing, waveform generation, and export off the UI thread where supported. Bound queues and caches by bytes, close media resources, virtualize visible timeline content, cancel stale work, and measure representative hardware. Performance budgets are targets until measured; report hardware/browser and regressions.

## Security and privacy

Treat media, project files, names, metadata, archives, and worker messages as untrusted. Enforce byte/dimension/count/time limits; reject invalid references and prototype keys; render text as text, not HTML. No remote project asset fetches in MVP. No automatic media uploads, analytics containing project content, or secrets in source, logs, fixtures, or commits. Keep local services on loopback with origin restrictions if later introduced. Audit dependency and model licenses before adoption; a permissive wrapper does not license its codecs or weights.

## Development and Git workflow

1. Inspect repository state and relevant docs; preserve unrelated owner changes.
2. State scope, dependencies, acceptance criteria, and significant tradeoffs before implementation. Obtain the active milestone's required approval; do not reinterpret approval of one milestone as approval of later ones.
3. Implement a focused vertical slice, test, review the diff, and update docs and status.
4. Work on `feature/<scope>` branches and use conventional commits. Never push directly to main or merge without explicit approval. Do not discard work, rewrite history, or publish without authorization.
5. Prepare a focused PR explaining resulting behavior, architecture impact, validation evidence, risks, and limitations. A local PR draft is sufficient when publication is not authorized.

Do not introduce paid dependencies or substantially redesign architecture without owner approval. Do not scaffold all future directories or dependencies. Prefer small, reviewable changes and stable module APIs.

## Definition of Done and documentation

A feature is done only when its acceptance criteria pass, edits survive undo/redo and save/load where applicable, preview/export parity is validated where applicable, failures/cancellation clean up resources, accessibility is checked, and known limits are documented. A milestone is done only when all exit conditions have evidence.

Update architecture docs with changed contracts, PRODUCT with scope, ROADMAP with dependencies, and STATUS with evidence and next gate. Record significant choices in numbered ADRs with alternatives and consequences; supersede decisions rather than silently rewriting history. Keep README commands accurate and distinguish planned functionality from working functionality. Store no machine-specific credentials or private media in documentation.
