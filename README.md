# ClipCraft

ClipCraft is a planned local-first browser video editor for YouTube videos, Shorts, Reels, and personal projects. It takes workflow inspiration from CapCut Web while using independently developed code, original branding, and open technologies.

**Current status: Milestone 0 architecture and documentation delivered for owner review. No application, editing features, development server, or test runner exists yet. Milestone 1 requires separate approval.**

## Vision and planned features

Build a reliable non-destructive editor with a media browser, accurate multi-track timeline, synchronized preview, durable local projects, and actual downloadable video. The MVP ends at Milestone 4 and includes import, move/trim/split/delete/duplicate, undo/redo, overlays, static text, basic transforms, volume/fades, and capability-dependent export. Advanced effects, keyframes, transitions, and AI follow later. See [PRODUCT](docs/PRODUCT.md) for scope and acceptance criteria.

## Selected technology stack

- React, strict TypeScript, Vite, Tailwind CSS, Zustand; npm workspaces without an additional build orchestrator initially.
- Pure TypeScript command/history engine; exact rational source time and integer sequence frames.
- WebCodecs and Web Workers with Mediabunny behind a container/codec adapter; Canvas 2D composition first, OffscreenCanvas where available, Web Audio for synchronized playback and offline audio evaluation.
- IndexedDB project snapshots and OPFS media storage, with an IndexedDB Blob fallback and explicit quota/recovery handling.
- Vitest, React Testing Library, Playwright, and deterministic media fixtures; native FFmpeg/ffprobe for development-time output validation.
- WebGL2 effects, FFmpeg.wasm compatibility tasks, Laravel synchronization, and local AI are optional future additions. WebGPU is an experiment, not a requirement.

This is an architecture selection, not a claim that browser codecs are universally available. See [RENDERING](docs/architecture/RENDERING.md) and [research](docs/research/REFERENCE_AND_TECHNOLOGY.md).

## Prerequisites and local setup

For the current documentation milestone, only Git and a Markdown reader are required. Clone the [repository](https://github.com/alfinjiji/clipcraft) and read the documents. There are no packages to install and no app to run.

For Milestone 1, plan an actively supported Node.js LTS satisfying Vite's current requirements, npm, and a current desktop browser; pin exact tool versions when scaffolding is approved. Media development later adds a native FFmpeg/ffprobe installation and browser test binaries. PHP, Laravel, Docker, cloud accounts, and paid APIs are not MVP prerequisites. [Vite prerequisites](https://vite.dev/guide/).

## Development commands and testing

Available now:

```sh
git status --short --branch
git diff --check
```

Planned root scripts after approved foundation work: `npm run dev`, `npm run build`, `npm run typecheck`, `npm run lint`, `npm run test`, and `npm run test:e2e`. **These scripts do not exist yet.** Installation and script instructions must be replaced with verified commands in Milestone 1. Current validation covers documentation consistency and links; no application tests can run. [Testing strategy](docs/implementation/TESTING.md).

## Architecture and repository

The intended monorepo contains `apps/web`, `packages/project-schema`, `packages/editor-core`, `packages/media-engine`, and `packages/rendering`. Timeline components initially live in the web app. API, AI, infrastructure, and additional packages are added only when justified. These are planned paths, not scaffolded directories. [System design and dependency diagram](docs/architecture/SYSTEM.md).

Documentation entry points:

- [AGENTS](AGENTS.md): persistent engineering instructions.
- [PRODUCT](docs/PRODUCT.md): users, scope, requirements, and MVP acceptance.
- [SYSTEM](docs/architecture/SYSTEM.md), [TIMELINE](docs/architecture/TIMELINE.md), [RENDERING](docs/architecture/RENDERING.md), [PROJECT_FORMAT](docs/architecture/PROJECT_FORMAT.md): implementation contracts.
- [ROADMAP](docs/implementation/ROADMAP.md): dependency-aware milestones and exit gates.
- [TESTING](docs/implementation/TESTING.md), [RISKS](docs/architecture/RISKS.md), [STATUS](docs/implementation/STATUS.md): verification, uncertainties, and completion evidence.
- [Architecture decisions](docs/decisions/README.md) and [public reference research](docs/research/REFERENCE_AND_TECHNOLOGY.md).

## Roadmap and contribution workflow

M0 documentation → M1 foundation → M2 timeline and persistence → M3 media preview → M4 playable export → M5 advanced editing → M6 optional AI → M7 production hardening. Compatibility research begins before the media engine is built; persistence is introduced with the project model rather than deferred until production.

Use feature branches, conventional commits, and focused PRs. Do not merge without owner approval. Read AGENTS before changes. No project license has been selected; open-source-oriented intent does not grant a license. The owner must choose a project license before public distribution. Third-party licenses and model weights require independent review.
