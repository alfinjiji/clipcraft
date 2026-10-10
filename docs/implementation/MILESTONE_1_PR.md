# PR draft: Establish the ClipCraft frontend foundation

## Summary

ClipCraft previously had architecture documentation only. This change makes a genuine empty local editor workspace runnable, with working navigation, session naming, workspace geometry and accessible controls. Editing, persistence, playback and export remain explicitly unavailable. A separate media lab verifies actual tiny-file processing without putting experimental codecs into the editor.

## Implementation and files

- Root package.json/package-lock, Node/npm pins, TypeScript, ESLint, Vitest and Playwright configurations, Prettier rules and ignore files establish reproducible npm-workspace tooling.
- `apps/web/src` contains the composition root, independent toolbar/navigation/library/player/properties/timeline components, accessible controls/resizers and per-provider state. `apps/web/vite.config.ts` builds editor and isolated qualification pages separately.
- Four `packages/*` workspaces contain identity/name normalization and availability ports only; `scripts/check-boundaries.mjs` enforces package direction, public imports and lab separation.
- `apps/web/qualification` contains bounded metadata/decode worker, bitmap display/cleanup, cancellation/retry and ten-frame video-only fixture generator. `tests/fixtures` supplies original redistributable media, metadata/hash and regeneration instructions.
- Tests cover pure state boundaries, components, startup, keyboard/pointer interactions, responsive geometry and actual media behavior. `.github/workflows/ci.yml` runs clean install/checks/build/dev and production browser suites.
- README, AGENTS, product/system/rendering/risks/testing/roadmap/status and ADR statuses reflect M1 authorization and actual scope. ADR 0006 explains the foundation boundary. Qualification reports/screenshots and dependency/license notes provide review evidence.

## Architecture impact

Preserves the approved local-first design and package dependencies. Adds contracts and transient UI state without a duplicated timeline model. Identity is session-only, not a version-1 saved project. Preview aspect/size and timeline zoom affect view geometry only. The lab's imports/worker/encoder remain outside production-editor imports; it is a separate local build artifact, not editor preview/export functionality.

## Tests performed

Clean npm ci; strict typecheck; ESLint/import-boundary/Prettier checks; 10 Vitest unit/component tests; production build; 13 development Playwright tests; 13 built-artifact tests; two headed actual-media checks. All local final checks pass without skipped cases in Linux Chrome 154.0.8037.97. Visual inspection covers 1440px desktop and 390px narrow layouts; automated responsive checks also cover 768/1024px. No remote CI execution is claimed.

## Risks and known limitations

No editing, full project/timeline model, persistence, real editor playback, audio pipeline, advanced effects or export engine. Changes clear on reload. Actual tiny VP8/WebM and H.264/MP4 video-only paths work; AAC encoder probing is false, Opus probing true, and actual audio output is unqualified. Other browsers/codecs, hardware acceleration, large-project performance and offline cold start remain future gates. Fixture generation is bounded but is not a general cancellable export service.

All dependencies are pinned and notices inventoried; project code licensing remains an owner decision. The media lab is included as a separate multi-page artifact and can be excluded from future public deployment. No push, merge, public PR or deployment was performed. Stop at M1 pending owner review; M2 needs separate authorization.
