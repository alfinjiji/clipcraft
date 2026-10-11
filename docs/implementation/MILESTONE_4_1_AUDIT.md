# M4.1 pre-implementation audit

Recorded before infrastructure changes, 2026-10-11. Latest main `f68187ec380155ac0c970cb5c48094a26bdad777` merges M4 PR #8; both GitHub check runs passed. The owner requested this post-merge follow-up. GitHub records no separate formal review object. Main and historical worktrees are preserved; work proceeds on `feature/milestone-4.1-devex-master-plan` from a clean isolated checkout.

## Mandatory baseline

Fresh `npm ci`, typecheck, ESLint/boundaries/Prettier, **58 unit/integration tests**, and production build pass. Full native Chrome development suite: **73 passed, 8.0 min**; production: **73 passed, 3.9 min**. Both use two workers, no retries/skips and isolated loopback ports. All twelve real export scenarios and unchanged strict playback timing tests pass. Existing owned fixtures and independent FFmpeg decoding establish actual video/audio export; image/title/font functionality remains the approved later creator-first scope, not a completed broad MVP claim.

## Actual repository

- npm workspaces: `apps/*`, `packages/*`; one Vite application and schema/core/media-engine/rendering packages. Only `package-lock.json`; no pnpm/Yarn orchestration. Node 24.13.1, npm 11.8.0, `.npmrc` engine-strict/save-exact. Use `npm ci`; do not bypass engines.
- Existing scripts cover dev, build, preview, typecheck, lint, formatting, Vitest, development/production Playwright and aggregate check. Aggregate `check` omits production Playwright; the Make wrapper must include it explicitly. No Makefile, Docker setup or shared AI handoff exists.
- Vite scripts bind loopback. Docker requires a command-line internal `0.0.0.0` override, with published host port still restricted to `127.0.0.1`; native defaults need no change.
- Actual codec/container work is in media-engine/app workers, shared visual/audio rules in rendering, and AudioContext remains the preview master clock. M4 exports immutable snapshots to bounded streaming OPFS. No backend service is required.
- Browser manifests use schema v1; IndexedDB storage v2 plus OPFS contains originals/stages. Browser storage belongs to the browser origin/profile, not the Vite process or Docker volume. Changing ports creates a different origin, not data migration. No cleanup may remove browser projects/media or arbitrary repository files.
- Real-media fixtures are owned/CC0; tests include H.264/AAC, VP8/Opus, PCM, MP3, portrait, >10 MiB sources, independent FFmpeg exports and fault cleanup. FFmpeg is a development-only oracle, never shipped in the app. The fixtures README's older “CI needs no FFmpeg” sentence is historical and requires correction for M4 export tests.
- Playwright 1.64.0 uses Chromium by default or a selected installed Chrome channel; no test retries. CI already runs native install/static/unit/build and both complete browser suites with independent FFmpeg. The unit runner caps jsdom workers at two.

## Environment and proposed tooling boundary

Host: Linux x86_64, Node/npm as above, Docker 29.8.2, Compose 5.6.0, GNU Make 4.3; daemon accessible. Another unrelated Compose project is running and will not be touched. Native Chrome 154.0.8037.97 and FFmpeg 6.1.1 supply the baseline. Docker Node tag `24.13.1-bookworm-slim` resolves to immutable index digest `sha256:a81a03dd965b4052269a57fac857004022b522a4bf06e7a739e25e18bce45af2`.

Container-reliable candidates: locked dependency installation, typecheck, lint/formatting, units, production build and serving Vite to a host browser. Browser/media support is **not inferred** from the Node base or host. A separate browser-test target will install the pinned Playwright Chromium plus FFmpeg, run owned loopback fixtures and report real results. Headless container codecs/audio/software rendering do not qualify host GPU/speaker performance; retain the host-browser gate even if every container assertion passes. No privileged mode, Docker socket mount, host IPC or GPU dependency is needed for ordinary development.

Docker adds development tooling only. Preserve ADRs 0001/0003/0004/0005/0012: modular local-first app, capability-qualified shared export, durable original bytes and optional later AI/services. Creator-First planning changes future sequence only; it authorizes no M5 implementation or model/service adoption.
