# Shared ClipCraft engineering handoff

Update this small document at each gate or task completion. Record facts and the **next authorized action**, not an inferred permission. Detailed evidence belongs in milestone status reports; future scope belongs in the master roadmap.

## Product vision and contracts

An original, free/open-source, local-first browser editor for creators: import → non-destructive edit → synchronized preview → faithful local export/download. Basic editing requires no account/backend/paid API/GPU service. Browser-only remains the owner's preference; ask before converting each incompatible file. React presents state, pure core owns commands/history, schema owns exact frames/rationals, media-engine owns native resources/storage/codecs, rendering shares preview/export evaluation. [AGENTS](../../AGENTS.md), [product](../PRODUCT.md), [system](../architecture/SYSTEM.md), [ADRs](../decisions/README.md).

## Current state

- Current milestone: **M5 text/images/manual captions**, published in [PR #10](https://github.com/alfinjiji/clipcraft/pull/10). Implementation and the preview-resize CI correction pass complete native/container local gates. Verify current required checks and obtain owner review. No M6.
- Latest verified main: **`316d3efda3543012847e1d0bb830b5e187b4d51f`**, M4.1 PR #9 merge; native and Docker GitHub checks passed. Fresh pre-M5 native baseline passed install/static/build, 58 unit/integration and 73 development + 73 production browser tests, no skips/retries.
- Active branch: **`feature/milestone-5-text-images-captions`**, isolated checkout. Preserve original main and historical worktrees. Determine current local tip with `git log -1 --format=%H`; do not confuse a local feature commit with verified merged main.
- M0 architecture, M1 original workspace/qualification, M2 exact timeline/history/local snapshots, M3 native media/Canvas/Web Audio preview, M3.1 compatibility/large local I/O/playback fixes, M3.2 strict presentation freshness, and M4 immutable offline video/audio export are merged.
- M4.1 adds pinned Docker development/validation/browser-test targets, actual-script Make wrappers, developer tooling tests, native/Docker instructions, this handoff and the approved future order. [Current qualification and remaining gate](MILESTONE_4_1_STATUS.md), [pre-change audit](MILESTONE_4_1_AUDIT.md).

## Known limitations and blockers

Qualified host output: VP9/Opus WebM at 720p/1080p, 30 FPS, landscape/portrait/square. AAC encoding absent here means audible MP4 is unavailable; video-only H.264 MP4 is probed. VP8 export fails independent color fidelity and is blocked. Images/static text/fonts/manual captions are implemented on the M5 feature branch, with 69 unit/integration and 84 development +84 production browser tests passing natively and in Docker; they are not yet merged. Warm-seek P95 is 209.7 ms versus proposed 200 ms; one earlier cleanup-seek timeout remains a disclosed intermittent-load risk. OPFS/Web Locks and runtime per-profile codec probes remain requirements. [M4 compatibility](MILESTONE_4_MEDIA.md).

Safety ceilings (ten minutes/500 clips/two video/four audio/one-GiB output) are not universal performance guarantees. Only the recorded sixty-second owned-source export workload is performance-qualified. Arbitrary camera/HDR/long/4K output, other browsers and physical device timing remain unqualified. Browser storage is evictable; backups/relink remain necessary. Container media results are separate from host/GPU/audio performance. [M4 evidence](MILESTONE_4_STATUS.md), [developer troubleshooting](../development/TROUBLESHOOTING.md).

No AI model/backend/paid dependency is adopted. Future model weights need separate license/privacy/resource/quality approval. No automatic media uploads or incompatible-file conversion.

## Approved next action and approval gates

The owner-approved [M5 plan](MILESTONE_5_PLAN.md) and mandatory native/container/real-media validation are complete. [M5 evidence, CI correction and risks](MILESTONE_5_STATUS.md), [PR description](MILESTONE_5_PR.md). PR #10 is open against main. Its initial native production check failed when a delayed preview resize cleared the audio-suspension explanation. The correction retains that explanation during redraw and adds deterministic real-browser coverage; all 69 unit/integration and 84 development + 84 production browser tests pass natively and in Docker. The owner authorized normal commits/pushes to update this PR and verify CI. Inspect the current head's GitHub checks and present the result for owner review; local evidence is distinct from remote success. Owner review and required checks remain necessary before merging. Never merge automatically.

M6 requires M5 approval/merge plus explicit implementation authorization. Future approved order remains M5, M6, M7, M8, M9, M10, M13, M11, M12, M14; see the master roadmap. Order alone is not implementation permission.

## Session handoff checklist

Read this file, AGENTS, relevant contracts/ADRs and current STATUS; inspect branch/worktrees/dirty state and remote main. Preserve unrelated active sessions; use an isolated worktree when needed. Run actual pinned native gates and applicable Docker checks. Never weaken media assertions, hide failures with skips/retries, reset/rebase/force-push active branches, automatically stash another session or begin a later milestone without authorization. Record exact tested commit/environment, unresolved blockers, local changes, completed checks and the next gate. Keep secrets/private media/machine credentials out of docs and commits.
