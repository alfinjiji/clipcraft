# ADR 0013 — Optional developer containers and Creator-First handoff

Status: owner-authorized M4.1, 2026-10-11. Preserves ADRs 0001/0003/0004/0005/0012; changes developer tooling and future planning, not the editor architecture.

## Context

M4 is merged at f68187e and passes a fresh full native baseline. The owner requests reproducible Docker/Make workflows and a permanent creator-first plan. The app needs no API/service; browser media/storage/codec capabilities cannot be supplied by a Node container. Existing image/title/font MVP prerequisites remain undelivered.

## Decision

Pin the existing Node 24.13.1 image by immutable digest and npm 11.8.0. Cache locked workspace installation before source copy. Run development non-root, bind source for HMR, mask root node_modules and the workspace-local Vite cache in separate volumes and retain a separate npm cache. Make prepares the workspace-cache mount directory as the host user, avoiding root-owned directory creation on a fresh Linux checkout. Fingerprint lock/config/workspace inputs to refresh changed dependencies without bypassing engine checks. An init process and entrypoint forward signals to the command group. Publish Vite only on host loopback; use the required internal wildcard bind via command arguments, leaving native defaults unchanged.

Separate development, build-validation and browser-test stages. Validation produces static artifacts without a new production server. Browser tests use the lockfile's Playwright Chromium, private shared memory and development-only FFmpeg; no privileged mode, host IPC, socket mount or mandatory GPU. Keep host media gates even when container tests pass, and report unsupported container capabilities without relaxing assertions. The normal Playwright test browser sandbox is disabled; only owned local fixtures are permitted. Credentials/Git/environment files are excluded from build context.

Make invokes existing scripts and propagates failures, with sequential two-worker dev/production browser gates. Cleanup removes only empty generated directories and preserves every file, symlink, dependency volume and browser storage. Recursive cleanup cannot prove ownership of arbitrary untracked files, so it is rejected. Docker shutdown retains volumes.

The approved future order lives in CREATOR_FIRST.md, including M13 before M11/M12. This supersedes the historical future grouping without renumbering evidence or discarding ADR rationale. A small AI_HANDOFF.md records verified main, active branch, actual limitations and the next authorized action; AGENTS links to it rather than duplicating the plan. No M5 implementation or model/service adoption is authorized.

## Alternatives and consequences

A backend/production server adds no value to local Vite development. Sharing host node_modules breaks platform isolation. Running as root fixes permissions at the cost of unnecessary access; alternate host UIDs instead need explicit limited permission handling. Whole-tree cleanup or volume pruning risks user work. A single Docker image with Chromium/FFmpeg makes every developer pay a larger download/storage cost; separate targets keep them optional. Container codecs/hardware cannot stand in for native/GPU/physical audio qualification.

Pinned image/npm plus package-lock fixes the core toolchain; Debian/browser system packages and apt security updates are not byte-identical forever. Rebuild/requalify intentionally. First installs need network and cached dependencies consume disk. Linux UID 1000 is measured; Docker Desktop/other ownership and ARM media behavior require separate qualification. Significant runtime/toolchain/schema changes still need the normal owner and evidence gates.

References: [official Node image](https://hub.docker.com/_/node), [Compose networking](https://docs.docker.com/compose/how-tos/networking/), [Playwright Docker](https://playwright.dev/docs/docker), [audit](../implementation/MILESTONE_4_1_AUDIT.md), [qualification](../implementation/MILESTONE_4_1_STATUS.md).
