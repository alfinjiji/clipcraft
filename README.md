# ClipCraft

ClipCraft is an independently built, local-first browser video editor for creators. The long-term goal is reliable multi-track editing, synchronized preview, durable local projects, and faithful downloadable video without mandatory paid services.

**Current feature branch: M6 transitions, filters and effects, locally qualified and awaiting PR/CI/owner review. M5 is merged on main.** The branch implements schema v3, non-destructive effects and cut transitions through a shared preview/export renderer. Mandatory native/Docker validation passes; CI/owner review remain required before release; see [current application evidence](docs/implementation/MILESTONE_6_APPLICATION_STATUS.md). Previous milestone measurements retain their original environment and scope.

## Implemented functionality

- Create/rename projects, add/remove/reorder visual/audio tracks, lock, hide/show and mute/unmute tracks.
- Chunked import of qualified VP8/Opus WebM, H.264/AAC MP4, MP3 and signed 16-bit PCM WAV: primary stream metadata, actual decoder checks, SHA-256 identity, verified OPFS bytes with IndexedDB Blob fallback when OPFS is absent. No uploads. Unsupported optional audio offers an explicit video-only choice; no audio is silently discarded.
- Place imported assets at the playhead, with automatic compatible tracks where needed. Video with audio creates linked clips; source offsets remain intact. Empty projects contain no examples or fabricated media.
- Select, move across compatible tracks, trim start/end, split, duplicate, delete, enable/disable and explicitly unlink clips. Numeric, keyboard and pointer edits use one pure engine, reject overlap/invalid source bounds, and preserve originals.
- Snapping to valid clip boundaries/playhead/origin (Alt disables), cancellable gesture previews, seek by frame, and view-only zoom anchored at the playhead. A gesture commits once on release.
- Undo/redo of committed content changes, grouped linked edits and asset placement; stable IDs; 100-transaction/8 MiB history. Selection, zoom and seeking are not content history.
- Transactional current/prior IndexedDB snapshots, 500 ms autosave, visible unsaved/saving/saved/error status, compare-and-swap tab conflicts, explicit prior recovery, project switching, manifest backup/restore and hash/metadata relink. Restore creates a new project copy; manifests exclude media.
- Original responsive workspace, accessible navigation/resizers, exact clip properties, strict version-3 manifests with validated version-1/version-2 migration and BigInt-backed rational source mapping. A separately built M1 media lab remains available.
- Real seek/play/pause/stop, previous/next frame, elapsed timecode and exclusive timeline end. Actual presentation timestamps select frames; gaps show the sequence background. Seeks/edits/switches cancel stale decode generations and audio sources.
- Two simultaneous video layers in track order; position, independent scale, rotation, crop, fit and opacity. Project landscape/portrait/square output shape is undoable and saved; preview size remains a view setting with letterboxing.
- Four simultaneous audio sources, embedded audio through linked audio clips exactly once, mono/stereo to 48 kHz stereo, volume, clip/track mute and linear fades. AudioContext is the master clock; Play unlocks audio. Hidden tabs, suspended audio and underruns pause visibly. Diagnostics report real decoding, clipping and scheduling counters.

Start with **Import media**, then **Add [file] at playhead**, or add empty tracks. Select a clip to edit its numeric boundaries in Properties. In the timeline: arrows move one frame (Shift: ten); S splits at the seek frame; Delete removes; Ctrl/⌘ D duplicates; Ctrl/⌘ Z undoes (Shift Z/Y redoes); Ctrl/⌘ S saves. Input fields retain normal typing behavior. **Projects** contains create/save/open/recover/backup/restore actions. Download your unsaved manifest before confirmed discard/reopen after a tab conflict.

## Visual effects on the M6 branch

Video, image, title and caption clips support brightness, contrast, saturation, tent
blur, Warm/Cool/Mono/Vivid presets, visual fades and adjacent-cut Crossfade/Dissolve/Fade
to black. Edits are undoable and saved; original media and audio intervals are preserved.
See [editing instructions](docs/development/M6_EDITING.md) for handles, timing, resets
and migration. Effects require supported worker Canvas2D and codecs. Enabled pixel
effects are bounded to 1920 pixels per axis and 2,073,600 sequence pixels.

Auto/Quality/Performance playback uses an explicitly labelled approximate spatial grid;
full-quality paused inspection and export use original inputs and the sequence grid.
Initial calibration can take several seconds. On the recorded EPYC software cloud
host, a heavily effected sixty-second Full-HD sequence exports in about 21.8 minutes;
export speed and mobile/browser support are not universal guarantees. Basic editing
has no account, upload, paid dependency or mandatory GPU requirement.

## Video/audio export foundation

After adding media to the timeline, **Export** opens a snapshot-based job. Select a qualified 720p/1080p landscape, portrait or square configuration at 30 FPS. Runtime probes encode and decode the actual selected configuration. In the recorded Chrome environment, VP9/Opus WebM preserves audio; H.264 MP4 is available only for video-only projects because AAC encoding is unavailable. VP8 is excluded after a mixed-color parity failure. No silent format/audio substitution.

Jobs use original-resolution decoding and the same transforms/crop/rotation/fit/opacity/layer order and volume/mute/fades as preview. Progress distinguishes rendered and encoded frames; finalizing/checking precede actual completion. Download and play the validated file, or cancel and wait for cleanup. Output goes to local OPFS, with Web Locks protecting active stages. Close Export to release its temporary output; save the download first. Interrupted/crashed stages are recovered when opening Export again. No original media or project edits are overwritten.

Safety bounds: ten minutes, 500 clips, two concurrent video layers/four audio sources, one-GiB output. Only a sixty-second owned-source workload is performance-qualified; the safety ceiling is not a long/4K/browser guarantee. OPFS and Web Locks are required. Exact endpoints round up to a complete output frame; the remaining audio tail is silence. Images/text are blocked rather than omitted. [Evidence, limits and verification](docs/implementation/MILESTONE_4_STATUS.md), [media compatibility](docs/implementation/MILESTONE_4_MEDIA.md).

Independent export tests require development-only FFmpeg/ffprobe on PATH (or `CLIPCRAFT_FFMPEG`/`CLIPCRAFT_FFPROBE`). No FFmpeg binary enters the browser runtime. The isolated M4 editor is served from its feature worktree; an older server may still serve an earlier branch.

## Developer workflows

Native development remains available. [Beginner Linux/Docker setup and Make command reference](docs/development/SETUP.md), [troubleshooting](docs/development/TROUBLESHOOTING.md), [M4.1 audit/results](docs/implementation/MILESTONE_4_1_STATUS.md). Use `make help`; native `make setup` / `make dev`, or optional `make docker-build` / `make docker-up`. Docker publishes only localhost and keeps dependencies in separate volumes; browser projects/media remain in your browser. `make docker-down` retains volumes and `make clean` preserves every file.

[Creator-First master plan](docs/roadmap/CREATOR_FIRST.md) is the approved future order, and [AI handoff](docs/implementation/AI_HANDOFF.md) records the current authorized action. M5 is owner-authorized; [plan](docs/implementation/MILESTONE_5_PLAN.md) and [qualification status](docs/implementation/MILESTONE_5_STATUS.md) distinguish feature-branch work from merged/release-qualified behavior.

## Prerequisites and local setup

Use Node.js **24.13.1** (or a compatible Node 24 release) and npm **11.8.0**. Engines are enforced; TypeScript 6.0.3 and jsdom 29.1.1 were chosen for the current parser/Node compatibility. Use a current desktop browser. No PHP, Laravel, Docker, backend, paid API, or runtime FFmpeg is needed.

```sh
git clone https://github.com/alfinjiji/clipcraft.git
cd clipcraft
# Check out the approved feature branch if it has been published separately.
nvm use                 # optional if you use nvm
npm ci
npm run dev
```

Open the URL Vite prints (normally `http://127.0.0.1:5173`).

When running an isolated feature worktree beside an older checkout, use the feature server’s printed URL. M3.1 validation uses dev port 4373 and production preview port 4374; port 5173 may still serve the older M3 checkout. Browser projects/media storage are separate per origin, so changing ports does not automatically migrate projects. The timeline ruler currently displays integer frames: its empty 300-frame minimum is ten seconds at 30 FPS and extends to placed clips’ end plus 60 frames. This is a view extent, not a media duration cap.

The server binds to loopback. Nothing uploads project media. Projects reopen from validated local storage; selection and view settings reset. Browser storage can be cleared or evicted: back up manifests and original media separately. Cold-start offline/PWA support is not implemented.

## Commands

```sh
npm run dev                         # development workspace
npm run dev -- --port 4173           # explicit port, also used by fixture regeneration
npm run typecheck                   # strict TS across app, contracts, lab and tests
npm run lint                        # ESLint, package boundaries, Prettier check
npm run format                      # format source/config/test files
npm run test                        # unit, component and cross-package integration tests
npm run build                       # production editor and separate qualification entry
npm run preview                     # serve built artifacts locally
npx playwright install chromium     # one-time default E2E browser installation
npm run test:e2e                     # development-server browser suite
npm run test:e2e:production          # built-artifact suite, after npm run build
npm run test:e2e:headed              # visible browser checks
npm run check                       # typecheck, lint, tests, build, development E2E
npm run licenses                    # regenerate lockfile dependency/license inventory
node scripts/qualify-export-codecs.mjs # dev-server encoder/mux/decode matrix
node scripts/qualify-export.mjs        # isolated headed export benchmark
```

On Linux, Playwright may also require `npx playwright install --with-deps chromium`; this installs system browser prerequisites. If Chrome is already installed, use `PLAYWRIGHT_CHANNEL=chrome npm run test:e2e` in a POSIX shell instead of downloading Chromium. In PowerShell set `$env:PLAYWRIGHT_CHANNEL='chrome'` before the command. CI installs Playwright Chromium explicitly. Browser suites start their own loopback servers on 4173 (dev) or 4174 (production), reusing an existing server locally. Set `CLIPCRAFT_E2E_PORT` to isolate a concurrent checkout (4373/4374 were used for M3.1).

## Media qualification

Open `/qualification.html` on the dev/preview server. The lab remains isolated from editor projects. [M1 findings](docs/implementation/MEDIA_QUALIFICATION.md), [M3 qualification and limits](docs/implementation/MILESTONE_3_MEDIA.md), [fixture provenance/regeneration](tests/fixtures/README.md). Reproduce M3 fixture qualification with `PLAYWRIGHT_CHANNEL=chrome node scripts/qualify-preview.mjs` against dev port 4173; run `PLAYWRIGHT_CHANNEL=chrome node scripts/benchmark-preview.mjs` for the short-project benchmark. Set `CLIPCRAFT_BASE_URL` for another server or `CLIPCRAFT_HEADED=1` for visible Chrome.

Actual Linux Chrome 154 samples cover VP8/Opus video+audio, H.264 video, VFR MP4, mono 44.1 kHz and stereo 48 kHz PCM WAV, 10/24/30 FPS and 160×90/320×180. Ambiguous terminal WebM durations are rejected. M3.1 adds actual native AAC-LC and MP3 decoding, a 19.95 MiB encoded H.264 file, 2 GiB padded MP4 I/O, 3840×2160 H.264 and a 601-second source. [Current compatibility and limits](docs/implementation/MILESTONE_3_1_MEDIA.md). VP9 input, HDR/wide gamut, unusual camera timing and other browsers remain unqualified; AAC encoding is unavailable here. These historical import/preview results do not qualify video export or universal performance. M4 separately qualifies VP9 output and the stated export workload in [M4 evidence](docs/implementation/MILESTONE_4_STATUS.md).

## Architecture and repository

React 19.3.0, strict TypeScript 6.0.3, Vite 8.3.4, Tailwind 4.3.3, Zustand 5.0.15; npm workspaces and pinned lockfile. Vitest, React Testing Library, Playwright, ESLint and Prettier validate the editor. Mediabunny 1.61.3 stays behind media-engine. App-owned workers decode, rendering evaluates/composes/mixes, and a controller outside React owns Web Audio playback. [ADR 0008](docs/decisions/0008-synchronized-preview.md).

```text
apps/web/src/               feature components, workspace state, composition root
apps/web/qualification/     isolated media exercise and worker, separate HTML entry
packages/project-schema/   version-1 document, validators, exact rational time
packages/editor-core/      pure commands, queries/snapping, bounded inverse history
packages/media-engine/     stream/sample decoding, bounded frame/PCM caches, asset/storage adapters
packages/rendering/        shared visual/audio evaluator, Canvas composition, transport clock
scripts/                   boundary, formatter/qualification/notice tooling
tests/                     component setup, E2E journeys, tiny original fixture
docs/                      product, architecture, decisions, evidence and roadmap
.github/workflows/ci.yml    clean install, checks, build, dev/production browser suites
```

Zustand holds one immutable document reference plus transient UI state. Byte resources, workers and storage controllers stay outside the serialized model. The domain engine has no React/browser/codec dependencies. No backend, AI or deployment infrastructure is scaffolded.

OPFS imports allow up to the verified 2 GiB byte boundary with quota reserve; absent OPFS, the IndexedDB Blob fallback stays at 10 MiB. The 2 GiB qualification file uses legal padding, so it proves I/O rather than arbitrary camera footage. Source dimensions allow 3840×2160 pixels (portrait allowed); the longest actual tested source is 601 seconds, with a 24-hour schema ceiling. Mono/stereo 44.1/48 kHz audio remains required. Creation uses 30 FPS; validated manifests can specify rational timebases. Only normal-rate editing is enabled. Metadata crosses the library's finite-seconds boundary once; subsequent edits are exact. Preview has a 960-pixel-per-axis cap, a 64 MiB/12-image video cache, an eight-MiB PCM cache and a small composition lookahead queue; native/browser/GPU memory is not covered by those cache budgets. Thumbnails, waveforms, images/text, proxy transcoding and video export remain unimplemented. Forward preview now reuses at most two native video iterators, converts only requested source frames, reuses drawing surfaces and prepares ahead based on measured latency. Two-second bounded audio headroom protects short decode stalls; actual underruns still pause visibly. The 500-clip benchmark is a core diagnostic, not a UI performance promise. Failed/interrupted uncommitted imports have journaled cleanup protected by Web Locks; committed original bytes remain conservatively retained. IndexedDB upgrades to version 2 without changing version-1 project manifests; close older application tabs before upgrading. Back up originals separately. See [measured performance](docs/implementation/MILESTONE_3_1_MEDIA.md) for current owner-media playback and historical 4K/high-bitrate measurements; those workloads do not imply universal smooth playback.

## Documentation and development status

- [AGENTS](AGENTS.md), [PRODUCT](docs/PRODUCT.md), [SYSTEM](docs/architecture/SYSTEM.md).
- [TIMELINE](docs/architecture/TIMELINE.md), [RENDERING](docs/architecture/RENDERING.md), [MEDIA_ENGINE](docs/architecture/MEDIA_ENGINE.md), [PROJECT_FORMAT](docs/architecture/PROJECT_FORMAT.md).
- [ROADMAP](docs/implementation/ROADMAP.md), [TESTING](docs/implementation/TESTING.md), [STATUS](docs/implementation/STATUS.md), [M2 report](docs/implementation/MILESTONE_2_PR.md), [RISKS](docs/architecture/RISKS.md).
- [ADRs](docs/decisions/README.md), [public research](docs/research/REFERENCE_AND_TECHNOLOGY.md), [dependency/license inventory](docs/implementation/DEPENDENCIES.md).

Historical M3.1 gate (superseded by the current M5 gate above): Milestones 0–2 were approved; M3 was explicitly authorized from c0d12106592922b88f4df5b1b028aa8d7f799fec. The owner authorized M3.1 from completed M3 commit b09e1fb0fffe8220033b30ecff27b4b0fe43161f; work is on `feature/milestone-3.1-media-import-fixes` in an isolated worktree. M4 is not authorized or started. Export requires separate approval, shared-evaluator parity, encoder/mux validation and the remaining full-MVP image/text work. Advanced effects, AI and cloud services remain later work. The owner authorized feature-branch pushes and a reviewable milestone PR stack after verification. Merging still requires separate approval.

The project code license remains an owner decision before public distribution. The tiny synthetic fixture is CC0-1.0. Third-party notices and MPL-covered source remain separately licensed; no Mediabunny source was modified.


## Historical M3.2 timing follow-up

The merged-main M4 baseline exposed an intermittent stale-frame timing race. Owner-authorized M3.2 validates freshness at the Canvas write while retaining AudioContext and the strict <40 ms post-draw test. [Current timing report](docs/implementation/MILESTONE_3_2_STATUS.md). M4 remains blocked until this focused fix is approved/merged and its full baseline passes.

## M5 creator essentials (feature branch)

Import static PNG/JPEG in Media and add it at the playhead (default five seconds). Text creates an explicit user-authored three-second title. Captions creates manual cues or imports plain UTF-8 SRT/WebVTT after showing frame quantization; Download SRT/WebVTT exports visible enabled cues separately from burned-in video. Select the timeline clip to edit timing/text, regular/bold bundled font, size, box/alignment/colors/outline/background and composition. Caption styles apply to their group. Keyboard/timeline/history/save/relink actions stay non-destructive.

Opening version-1 projects migrates only in memory; explicit Save or a content edit writes version 2 with prior snapshots retained. Older app versions cannot open v2; back up manifests and originals. Images are bounded to 32 MiB/8192-axis/16 megapixels and qualified eight-bit static formats. Font support is initially Latin/Latin-1/common punctuation; unsupported glyphs, profiles and layout overflow produce actionable errors rather than fallback or truncation. [Full limits/evidence](docs/implementation/MILESTONE_5_STATUS.md), [font license](apps/web/src/assets/fonts/OFL.txt). M6 effects/AI/custom fonts/animated images remain unavailable.
