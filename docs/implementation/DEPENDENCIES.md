# Foundation dependencies and notices

Versions are exact in package manifests; transitive resolution is pinned by package-lock. Node 24.13.1/npm 11.8.0 form the verified local toolchain. TypeScript 6.0.3 fits typescript-eslint 8.71.1's `<6.1.0` peer range; jsdom 29.1.1 fits the installed Node version. Neither engine checks nor peer checks were bypassed.

## Direct runtime and qualification dependencies

- React/react-dom 19.3.0 — MIT; UI composition and DOM rendering.
- Zustand 5.0.15 — MIT; document-reference and transient workspace adaptation.
- Mediabunny 1.61.3 — MPL-2.0; pinned runtime media-engine metadata adapter plus isolated qualification worker. No covered source modifications and no optional codec/server extensions.
- @noble/hashes 2.4.0 — MIT; incremental SHA-256 in import workers, avoiding whole-file buffers. Exact version and upstream license were inspected; no source modifications.
- Four private ClipCraft workspaces — original domain/storage code, project distribution license still undecided.

## Build/test dependencies

Vite 8.3.4 and React plugin 6.1.2; Tailwind/Vite plugin 4.3.3; TypeScript 6.0.3; Vitest 5.0.3; React Testing Library 16.3.3, user-event 14.6.7 and jest-dom 7.0.1; Playwright 1.64.0; jsdom 29.1.1; ESLint 10.12.0/@eslint/js 10.0.1/typescript-eslint 8.71.1/hooks plugin 7.1.1/refresh plugin 0.5.7; Prettier 3.9.10; React/DOM types 19.3.0 and Node types 24.19.2. Declared licenses are recorded in the generated inventory rather than inferred from package purpose.

[DEPENDENCY_LICENSES.json](DEPENDENCY_LICENSES.json) records all 307 lockfile dependency entries, including duplicated/nested and optional native platform packages. It includes version, declared SPDX/license value, development/runtime flag and lockfile path. It is an inventory, not a legal opinion or full upstream license-text bundle. `npm run licenses` regenerates it deterministically.

There are no undeclared licenses in the current lockfile. Most dependencies declare permissive licenses; specifically track MPL-2.0 for Mediabunny/Lightning CSS and CC-BY-4.0 for caniuse-lite. Preserve upstream attribution/license notices and review any covered-source modifications and redistributed assets before release. Full distribution notices remain an M7 gate, along with the owner's application-license selection. No paid dependency, API, model weight, or telemetry service was introduced. `npm install` reported zero known audit vulnerabilities at installation; that result is time-specific, not a security guarantee.

M3.1 fixture generation used temporary Ubuntu FFmpeg 6.1.1 with its GPL-enabled build and libx264/libmp3lame; no binaries/libraries enter the application or repository. This tool creates original CC0 fixtures and validates decoded reference audio. FFmpeg is optional development tooling, not a runtime service/dependency.

## M4.1 developer-only system tooling

No npm/runtime dependency is added. Docker/Compose are optional developer tools, not app infrastructure. The digest-pinned official Node image is a development build input; GNU Make (GPL-3.0-or-later) and Debian CA certificates support tooling validation. The optional browser-test target adds the existing Playwright-managed Chromium/Chrome for Testing distribution and Debian FFmpeg, with their own third-party notices/licenses. Debian FFmpeg includes GPL-enabled codec libraries; it remains a development-only oracle and never enters web assets. Audit image/system/browser notices separately from the npm license inventory when redistributing developer images. No model/weight or paid API is adopted. [ADR 0013](../decisions/0013-developer-containers-and-handoff.md).

M5 adds no npm/library/service/model dependency. Two unmodified Noto Sans TTF faces (regular/bold) are bundled under SIL Open Font License 1.1; copyright, full license, immutable upstream revision and SHA-256 identities accompany the files in [font provenance](../../apps/web/src/assets/fonts/README.md). They are self-hosted app assets, verified before worker loading; no remote font API is required. Development-only FFmpeg also regenerates owned JPEG fixtures; it remains absent from editor runtime.
