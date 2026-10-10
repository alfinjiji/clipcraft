Historical M1 delivery record; current progress is in [STATUS](STATUS.md).

# Development status — Milestone 1

Date: 2026-10-10 (Asia/Kolkata). Milestone 0 was approved and M1 explicitly authorized. Base: `4bfc48e`. Branch: `feature/milestone-1-foundation`. No push, merge, PR publication or deployment is authorized or performed. Milestone 2 is not authorized.

## Delivered functionality and boundaries

The local application starts with a genuine empty workspace: original dark toolbar/branding, editable session name, truthful unsaved status, unavailable undo/redo/export, seven navigable tool libraries, empty canvas/player controls, properties shell, timeline ruler/track guides and origin playhead. Pointer/keyboard panel resizing, responsive navigation, preview ratio/size, guide zoom, properties visibility and reset layout work. Settings and names reset on reload; no saved project is claimed.

React/strict TypeScript/Vite/Tailwind/Zustand run in npm workspaces. Four domain/media/rendering packages export small identity/availability contracts; they do not contain the M2 timeline model or M3/M4 processing engines. UI state has no clip/track arrays or native media objects. Import boundary checks keep the separately built media exercise out of editor source imports. [ADR 0006](../decisions/0006-foundation-scope-and-state.md).

The separate lab performs actual metadata/decode/display in a worker, explicit cleanup, errors/byte limits and decode cancellation/retry, plus bounded video-only fixture generation. [Findings](MEDIA_QUALIFICATION.md). No backend, AI service, paid dependency, fake project media, simulated rendering or fake save state was added.

## Verification evidence

- Clean `npm ci` using Node 24.13.1/npm 11.8.0 passed; the lockfile installed without engine/peer bypass. Audit reported zero known vulnerabilities at this execution.
- `npm run typecheck` passed across application, packages, lab and tests.
- `npm run lint` passed ESLint, package/lab import boundaries and Prettier checks.
- `npm run test` passed 10 tests across three files: state/schema helper unit tests and React component behavior.
- `npm run build` passed, emitting separate editor/qualification HTML, JS/CSS and decode-worker assets.
- `PLAYWRIGHT_CHANNEL=chrome npm run test:e2e` passed all 13 tests with no skipped cases.
- `PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production` passed all 13 tests with no skipped cases against built artifacts.
- `PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:headed -- --grep 'real VP8|H.264' --workers=1` passed both actual headed media checks.
- Visual inspection of desktop 1440×900 and narrow 390px screenshots passed; responsive tests also cover 768 and 1024px, no document overflow, accessibility orientation, keyboard focus, actual resize and preview/zoom geometry.
- Generated exact license inventory records 300 lockfile entries, including optional platform binaries, with no undeclared license entries.

Browser/media evidence applies to Linux Chrome 154.0.8037.97, not every runtime. CI configuration is added but has not run remotely because nothing was pushed. All stated local checks were executed. Final documentation links/whitespace and staged scope are checked before commit; the tree must be clean after it.

## Review artifacts and limitations

[Desktop workspace](screenshots/workspace-desktop.png), [narrow workspace](screenshots/workspace-narrow.png), [media report](MEDIA_QUALIFICATION.json), [local PR description](MILESTONE_1_PR.md), [dependency/license notes](DEPENDENCIES.md).

Actual VP8/WebM and H.264/MP4 video-only paths pass; AAC encoding probe is false and Opus true, with no actual audio export qualified. Representative media performance, other browsers/platforms, full timeline/project schema, editing/history, persistence/recovery, synchronization, effects and editor export remain unimplemented. Preview controls are view settings, not output settings. Track rows are guides, not project tracks. The owner still needs to select the project code license before public distribution.

## Next gate

M1 delivery is ready for owner review. Recommend M2's canonical exact-time helpers and executable version-1 schema/validation as the first approved domain slice, then transactional commands/history and persistence. **Stop here; do not begin M2 until authorized.**

M0 history: initial repository contained only README on main at `2d1acfd`; documentation was delivered as 18 Markdown files/five ADRs at `4bfc48e`, with all 33 local links and whitespace validated. The present changes implement the approved foundation without replacing the architecture.
