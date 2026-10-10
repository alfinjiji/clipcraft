# ClipCraft

ClipCraft is an independently built, local-first browser video editor for creators. The long-term goal is reliable multi-track editing, synchronized preview, durable local projects, and faithful downloadable video without mandatory paid services.

**Current release: Milestone 1 frontend foundation.** The workspace runs locally. Editing, project persistence, media import into projects, playback, and video export are not implemented. The media qualification page is a separate engineering exercise.

## Implemented functionality

- Original dark workspace with toolbar, seven navigable tool libraries, preview canvas, contextual properties shell, timeline ruler/track guides, and origin playhead.
- Session project-name editing: Enter/blur commits, Escape restores; normalization and length limits prevent empty names. Names are not saved and clear on reload.
- Keyboard-accessible tool navigation, skip link, visible focus, labeled controls, pointer/keyboard panel resizing, properties visibility, and reset layout.
- Actual preview shape/size changes and timeline-guide zoom. These change workspace views, not sequence/output settings or timeline content.
- Desktop panels and stacked narrow layouts; later capabilities stay disabled with explanations. Track guides are layout placeholders, not created tracks.
- Separate document-identity, settings, layout, tool/selection, and unavailable transport state; contract-only domain/media/rendering packages with automated import boundaries.
- Isolated real-file worker decode/display and tiny fixture encode/mux qualification, bounded inputs, cleanup, error handling, and cancellation/retry.

## Prerequisites and local setup

Use Node.js **24.13.1** (or a compatible Node 24 release) and npm **11.8.0**. Engines are enforced; TypeScript 6.0.3 and jsdom 29.1.1 were chosen for the current parser/Node compatibility. Use a current desktop browser. No PHP, Laravel, Docker, backend, paid API, or runtime FFmpeg is needed.

```sh
git clone https://github.com/alfinjiji/clipcraft.git
cd clipcraft
# Check out the foundation branch if it has been published separately.
nvm use                 # optional if you use nvm
npm ci
npm run dev
```

Open the URL Vite prints (normally `http://127.0.0.1:5173`). The server binds to loopback. Nothing uploads project media. The current editor has no persistent data; a refresh resets the session. Cold-start offline/PWA support is not implemented.

## Commands

```sh
npm run dev                         # development workspace
npm run dev -- --port 4173           # explicit port, also used by fixture regeneration
npm run typecheck                   # strict TS across app, contracts, lab and tests
npm run lint                        # ESLint, package boundaries, Prettier check
npm run format                      # format source/config/test files
npm run test                        # Vitest unit + React component tests
npm run build                       # production editor and separate qualification entry
npm run preview                     # serve built artifacts locally
npx playwright install chromium     # one-time default E2E browser installation
npm run test:e2e                     # development-server browser suite
npm run test:e2e:production          # built-artifact suite, after npm run build
npm run test:e2e:headed              # visible browser checks
npm run check                       # typecheck, lint, tests, build, development E2E
npm run licenses                    # regenerate lockfile dependency/license inventory
```

On Linux, Playwright may also require `npx playwright install --with-deps chromium`; this installs system browser prerequisites. If Chrome is already installed, use `PLAYWRIGHT_CHANNEL=chrome npm run test:e2e` in a POSIX shell instead of downloading Chromium. In PowerShell set `$env:PLAYWRIGHT_CHANNEL='chrome'` before the command. CI installs Playwright Chromium explicitly. Browser suites start their own loopback servers on 4173 (dev) or 4174 (production), reusing an existing server locally.

## Media qualification

Open `/qualification.html` on the dev/preview server. Select the committed [synthetic VP8 fixture](tests/fixtures/blue-vp8.webm), provide a bounded local video, or generate a one-second fixture using a supported encoder. It never enters the editor project. [Findings and limitations](docs/implementation/MEDIA_QUALIFICATION.md), [fixture provenance/regeneration](tests/fixtures/README.md).

Actual Linux Chrome 154 tests decoded VP8/WebM and H.264/MP4 video-only samples. AAC encoder probing returned unsupported; Opus probing returned supported but audio output was not exercised. These results do not qualify full video/audio export, performance, all codecs, or all browsers.

## Architecture and repository

React 19.3.0, strict TypeScript 6.0.3, Vite 8.3.4, Tailwind 4.3.3, Zustand 5.0.15; npm workspaces and pinned lockfile. Vitest, React Testing Library, Playwright, ESLint and Prettier validate the foundation. The isolated lab uses Mediabunny 1.61.3/WebCodecs/OffscreenCanvas; it is not imported into the editor bundle.

```text
apps/web/src/               feature components, workspace state, composition root
apps/web/qualification/     isolated media exercise and worker, separate HTML entry
packages/project-schema/   identity contract and name normalization only in M1
packages/editor-core/      command-availability port only in M1
packages/media-engine/     asset/save-availability ports only in M1
packages/rendering/        transport/export-availability port only in M1
scripts/                   boundary, formatter/qualification/notice tooling
tests/                     component setup, E2E journeys, tiny original fixture
docs/                      product, architecture, decisions, evidence and roadmap
.github/workflows/ci.yml    clean install, checks, build, dev/production browser suites
```

No timeline arrays, version-1 project schema, commands/history, codecs or runtime resource registries are hidden inside Zustand. Those are future milestones. Backend, AI, and deployment infrastructure are not scaffolded.

## Documentation and development status

- [AGENTS](AGENTS.md), [PRODUCT](docs/PRODUCT.md), [SYSTEM](docs/architecture/SYSTEM.md).
- [TIMELINE](docs/architecture/TIMELINE.md), [RENDERING](docs/architecture/RENDERING.md), [PROJECT_FORMAT](docs/architecture/PROJECT_FORMAT.md).
- [ROADMAP](docs/implementation/ROADMAP.md), [TESTING](docs/implementation/TESTING.md), [STATUS](docs/implementation/STATUS.md), [RISKS](docs/architecture/RISKS.md).
- [ADRs](docs/decisions/README.md), [public research](docs/research/REFERENCE_AND_TECHNOLOGY.md), [dependency/license inventory](docs/implementation/DEPENDENCIES.md).

Milestone 0 was approved for this foundation task; Milestone 2 has not been authorized. Next: exact project/time model, timeline commands/history and persistence after owner review. Advanced effects, AI and cloud services remain later work. Use feature branches/conventional commits; do not push or merge without approval.

The project code license remains an owner decision before public distribution. The tiny synthetic fixture is CC0-1.0. Third-party notices and MPL-covered source remain separately licensed; no Mediabunny source was modified.
