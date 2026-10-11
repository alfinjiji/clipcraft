# build(devex): add Docker, Make workflows and Creator-First plan

Local PR draft: `feature/milestone-4.1-devex-master-plan` → `main`, based on verified post-M4 `f68187e`. No publication/merge is authorized yet.

## Resulting behavior

Developers can keep the native workflow or start a pinned, non-root Docker Vite environment published on host loopback. Source updates propagate through real HMR; dependency, workspace Vite and npm download caches remain separate from native caches and browser project/media storage. Changed dependency inputs trigger locked installation before startup. Make exposes real existing scripts, sequential complete media gates, health-checked container startup, isolated validation/testing, failure propagation and conservative cleanup.

The approved Creator-First master plan and small shared handoff now identify the actual post-M4 foundation, future schema/parity/feasibility gates and the next authorized action. No M5/editor/export feature or backend is introduced.

## Architecture and files

Dockerfile has cached dependencies, developer base/source, development, production-build validation and optional browser-dependency/test targets. Node 24.13.1 is digest-pinned and npm 11.8.0 matches native tooling. Development uses UID 1000, init/signal forwarding, dropped capabilities and no-new-privileges. Browser testing uses private shared memory and the pinned Playwright-managed browser plus development-only FFmpeg, with no host IPC/GPU/privileged service.

Root Makefile/Compose/.dockerignore and small scripts implement cache fingerprints, process ownership, empty-directory cleanup and exclusive temporary-module HMR smoke. Six Node tooling tests exercise real-script mappings/failures, cache invalidation, cleanup/symlinks, signal forwarding and pin agreement. Existing native CI gates remain; a separate job validates Docker startup/HMR/unit/build/full-browser/shutdown. ADR 0013 explains alternatives, safety and environment limits. Setup/troubleshooting, status, dependency notes, roadmap, handoff and AGENTS are updated. Package lock, app/runtime/source schema and historical branches are unchanged.

## Validation evidence

- Fresh merged-main baseline: install/typecheck/lint/format/build, 58 unit/integration, 73 native dev and 73 native production browser tests; no skips/retries. Actual native Make dev startup/HMR/OPFS smoke passes.
- Native/Docker tooling: six tests pass, including real group-signal shutdown and safe cleanup. Source/config formatting and type/boundary checks pass. Docker units: 58 pass. Production-validation image passes static checks, tooling, units and build without a server.
- Full Docker browser suites: **73 dev (7.3 min), 73 production (3.8 min)**, two workers, zero skips/retries, unchanged strict timing/pixel/PCM/export assertions. All twelve real export tests pass with independent FFmpeg decode, plus existing import/persistence/preview/recovery cases.
- Healthy non-root loopback startup; actual `npm ci` cache refresh and HMR after refresh; separate node-owned caches; image credential/Git paths absent. Graceful stop: **0.569 s**, exit 143, no OOM/SIGKILL. `docker-down` removes only this project's containers/network and retains all three volumes; unrelated services are preserved.

Host Chrome 154.0.8037.97/FFmpeg 6.1.1; container Debian 12/x64, Chrome for Testing 156.0.8078.4/FFmpeg 5.1.9. [Exact evidence/limitations](MILESTONE_4_1_STATUS.md), [qualification JSON](MILESTONE_4_1_QUALIFICATION.json), [pre-change audit](MILESTONE_4_1_AUDIT.md). An execution-sandbox signal restriction and initial lint issue are recorded; the unchanged signal assertion passes natively/in Docker.

## Planning scope

Approved future order: M5 text/images/manual captions → M6 transitions/filters/effects → M7 keyframes → M8 advanced audio → M9 auto captions → M10 smart-edit suggestions → M13 templates → M11 generation feasibility → M12 performance/scale → M14 public beta. All ten sections cover objective, user features, technical/packages/schema design, dependencies, parity, performance, tests/DoD, exclusions/risks and provisional effort. Planning/order approval is not implementation/model/service/publication approval. Existing ADR rationale/history is retained.

## Risks and known limits

No broad MVP completion claim: images/titles/fonts/manual captions are still M5 work. Native/container codecs are separately qualified; AAC encoding remains absent and VP8 output remains blocked by M4 color failure. Headless container success does not qualify host GPU/speaker/physical timing, other browsers, ARM/Docker Desktop/other UID setups or long/4K throughput. Apt/system security updates are not permanently byte-identical despite pinned core tools. First installs need network/disk. Playwright disables its test browser sandbox: use owned loopback fixtures only. Source bind mounts provide ordinary developer access; image filtering does not isolate host secrets in a runtime source mount. Cleanup preserves every file/volume rather than guessing ownership.

## Verification

Follow [native Linux/Docker setup and Make reference](../development/SETUP.md). Use a distinct Compose project/port around active sessions. Run `make test-tooling`, `make format-check`, native full gates, `make docker-build`, `make docker-up`, HMR smoke, `make docker-test`, `make docker-build-production`, `make docker-test-e2e`, then `make docker-down`. Confirm host-loopback health, cache isolation, actual output decoding, nonzero failures and retained browser projects/media/volumes. [Troubleshooting](../development/TROUBLESHOOTING.md). GitHub CI has not run for this unpublished branch.

## Complete changed-file inventory

```text
.dockerignore
.github/workflows/ci.yml
AGENTS.md
Dockerfile
Makefile
README.md
compose.yaml
docs/PRODUCT.md
docs/architecture/SYSTEM.md
docs/decisions/0013-developer-containers-and-handoff.md
docs/decisions/README.md
docs/development/SETUP.md
docs/development/TROUBLESHOOTING.md
docs/implementation/AI_HANDOFF.md
docs/implementation/DEPENDENCIES.md
docs/implementation/MILESTONE_4_1_AUDIT.md
docs/implementation/MILESTONE_4_1_PR.md
docs/implementation/MILESTONE_4_1_QUALIFICATION.json
docs/implementation/MILESTONE_4_1_STATUS.md
docs/implementation/ROADMAP.md
docs/implementation/STATUS.md
docs/implementation/TESTING.md
docs/roadmap/CREATOR_FIRST.md
scripts/clean.mjs
scripts/docker-deps.mjs
scripts/docker-entrypoint.mjs
scripts/smoke-dev.mjs
tests/fixtures/README.md
tests/tooling/devex.test.mjs
```
