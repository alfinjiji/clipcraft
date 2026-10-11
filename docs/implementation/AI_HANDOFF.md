# Shared ClipCraft engineering handoff

Update this small document at each gate or task completion. Record facts and the **next authorized action**, not an inferred permission. Detailed evidence belongs in milestone status reports; future scope belongs in the master roadmap.

## Product vision and contracts

An original, free/open-source, local-first browser editor for creators: import → non-destructive edit → synchronized preview → faithful local export/download. Basic editing requires no account/backend/paid API/GPU service. Browser-only remains the owner's preference; ask before converting each incompatible file. React presents state, pure core owns commands/history, schema owns exact frames/rationals, media-engine owns native resources/storage/codecs, rendering shares preview/export evaluation. [AGENTS](../../AGENTS.md), [product](../PRODUCT.md), [system](../architecture/SYSTEM.md), [ADRs](../decisions/README.md).

## Current state

- Current milestone: **M4.1 developer experience and Creator-First planning**, explicitly authorized after M4 merge. No M5 implementation.
- Latest verified main: **`f68187ec380155ac0c970cb5c48094a26bdad777`**, M4 PR #8 merge. Both GitHub checks passed; fresh native baseline passed install/static/build, 58 unit/integration and 73 development + 73 production browser tests, no skips/retries.
- Active branch: **`feature/milestone-4.1-devex-master-plan`**, isolated checkout. Preserve original main and historical worktrees. Determine current local tip with `git log -1 --format=%H`; do not confuse a local feature commit with verified merged main.
- M0 architecture, M1 original workspace/qualification, M2 exact timeline/history/local snapshots, M3 native media/Canvas/Web Audio preview, M3.1 compatibility/large local I/O/playback fixes, M3.2 strict presentation freshness, and M4 immutable offline video/audio export are merged.
- M4.1 adds pinned Docker development/validation/browser-test targets, actual-script Make wrappers, developer tooling tests, native/Docker instructions, this handoff and the approved future order. [Current qualification and remaining gate](MILESTONE_4_1_STATUS.md), [pre-change audit](MILESTONE_4_1_AUDIT.md).

## Known limitations and blockers

Qualified host output: VP9/Opus WebM at 720p/1080p, 30 FPS, landscape/portrait/square. AAC encoding absent here means audible MP4 is unavailable; video-only H.264 MP4 is probed. VP8 export fails independent color fidelity and is blocked. Images/static text/fonts/manual captions remain unimplemented and block broad MVP release; M5 plans them. OPFS/Web Locks and runtime per-profile codec probes remain requirements. [M4 compatibility](MILESTONE_4_MEDIA.md).

Safety ceilings (ten minutes/500 clips/two video/four audio/one-GiB output) are not universal performance guarantees. Only the recorded sixty-second owned-source export workload is performance-qualified. Arbitrary camera/HDR/long/4K output, other browsers and physical device timing remain unqualified. Browser storage is evictable; backups/relink remain necessary. Container media results are separate from host/GPU/audio performance. [M4 evidence](MILESTONE_4_STATUS.md), [developer troubleshooting](../development/TROUBLESHOOTING.md).

No AI model/backend/paid dependency is adopted. Future model weights need separate license/privacy/resource/quality approval. No automatic media uploads or incompatible-file conversion.

## Approved next action and approval gates

M4.1 qualification passes locally, including both full Docker browser suites and shutdown/cache recovery. Present the locally committed changes and qualification evidence for owner review; the local feature tip is available through the Git command above. If its baseline or a critical requirement fails, record the blocker; do not claim completion. Owner approval is required before pushing/creating its PR or merging. Later owner instructions may explicitly authorize those actions; do not request the same permission twice.

After M4.1 review/merge and explicit **M5 implementation authorization**, audit fresh main and run the full baseline, then plan a bounded text/image/manual-caption slice with schema/font/preview-export parity. Approved development order is **M5, M6, M7, M8, M9, M10, M13, M11, M12, M14**; consult [Creator-First roadmap](../roadmap/CREATOR_FIRST.md) for dependencies/DoD/estimates. Order approval alone does not authorize implementation or publication.

## Session handoff checklist

Read this file, AGENTS, relevant contracts/ADRs and current STATUS; inspect branch/worktrees/dirty state and remote main. Preserve unrelated active sessions; use an isolated worktree when needed. Run actual pinned native gates and applicable Docker checks. Never weaken media assertions, hide failures with skips/retries, reset/rebase/force-push active branches, automatically stash another session or begin a later milestone without authorization. Record exact tested commit/environment, unresolved blockers, local changes, completed checks and the next gate. Keep secrets/private media/machine credentials out of docs and commits.
