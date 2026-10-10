# Testing and qualification strategy

M1 supplies Vitest/RTL, Playwright, strict type checking, ESLint, Prettier, boundary checks and CI. The strategy below includes future domain/rendering suites; do not confuse those plans with executed foundation tests. Each milestone's evidence belongs in STATUS.

## Layers and tools

- Unit, Vitest: rational arithmetic, schema/reference validation, interval queries, commands/inverses, snapping, render plans and gain envelopes. Prefer plain domain tests over UI mocks.
- Component, React Testing Library: keyboard/focus, empty states, command dispatch, supported/disabled controls and actionable errors.
- Integration: command → document → persistence → reload; import → metadata → decode; revision → composed frame/audio → encoder/muxer. Exercise real browser APIs when required.
- E2E, Playwright: user-owned fixture import, timeline edits, keyboard alternatives, save/reload/relink, preview/seek, export/download/cancel and failure recovery. Pure headless Chromium results do not prove hardware codec support; record real headed-browser qualification separately.
- Rendering, FFmpeg/ffprobe plus image/PCM analysis: independently parse/decode exports and inspect frames/audio rather than validating output using only the producing library.
- Performance: repeatable import, seek, preview, long timeline and export workloads with actual hardware/browser details; collect dropped frames, long tasks, queue/cache sizes and throughput.

## Deterministic fixture suite

Generate small original assets with pinned native FFmpeg commands when M3 is approved; commit a generation recipe, content hashes, tool/build versions and fixture provenance/license. No copyrighted reference-product media or private footage. Keep routine binaries small; large benchmarks can be generated locally.

Include a numbered/color-coded CFR clip at 30 FPS; rational 30000/1001 FPS; known VFR timestamps; nonzero source offset and A/V stream offset; B-frames/keyframe seeking; rotated portrait footage; alpha PNG and checkerboard image; stereo pulses at known sample positions; mono and 44.1 kHz audio; AAC priming; overlapping audio/clipping; truncated/unsupported files and missing assets. Use synthetic pulse audio for sync and a tiny licensed font for text metrics. Fixtures must have expected metadata/sample times stored independently of editor output.

## Required assertions

Timeline: exact interval boundaries, no out-of-source reads, no same-track collisions, linked A/V consistency, no drift after repeated splits, undo/redo document equivalence, and transactional rollback of invalid commands. Property tests generate valid operations and assert invariants after every step.

Persistence: failed/interrupt saves keep prior snapshot, staged bytes recover, manifests survive round trips, unknown versions do not mutate, relink verifies hashes, quota errors preserve dirty state, and multi-tab writes detect revision conflicts.

Preview: latest seek wins, decoded identity matches exact source mapping, orientation/crop/layers/text are correct, muted/hidden state matches output, suspensions/underruns pause clearly and cleanup closes resources.

Export: playable MP4/WebM when qualified; codec/container/config, dimensions and expected frame count N; timestamps monotonically presented with correct mux decode order; duration within one output frame plus documented audio padding; correct first/cut/last frame identities. Sample representative transforms/gaps/text against uncompressed composition references. Initial lossy visual target is mean absolute channel error <=8/255 for flat-color regions, calibrated by profile and recorded rather than universally asserted. Text/geometry pixel checks use the uncompressed compositor; lossy edges use tolerances.

Audio: exact planned sample positions before encoding, gains/fades within numeric tolerance, independently decoded pulse alignment within one output frame and no growing drift. Require no unexpected duplicated embedded audio or abrupt chunk-boundary discontinuities. Cancellation must leave no success download, active job, orphan frame or partial durable output.

## Proposed performance budgets

Qualification workload is defined in PRODUCT: 60 s, 1080p30, two visual sources plus text, four audio sources, 500 clips, 8 GB desktop. Start targets: p95 gesture-to-state update <=50 ms, p95 warm seek <=200 ms, preview at project FPS with <5% dropped frames, steady A/V skew <=one frame, and no monotonic retained-memory growth across ten open/seek/export/cancel cycles. Cold decode seek and import have separate measured metrics. The 128 MiB decoded-cache target excludes browser/GPU internal memory and is not a total process-memory promise.

Report CPU/RAM/GPU, OS, browser version, codec profile, source bytes, viewport/preview size, repeats, medians and p95; retain baseline artifacts. Do not gate CI on wall-clock timing from unstable shared runners. Establish thresholds after M3 measurements and owner review; optimization cannot weaken fidelity checks. Export has no initial faster-than-real-time guarantee.

## Workflow and CI gates

M1 adds pinned tools, root scripts and a CI workflow for clean install, typecheck, lint, unit/component tests and build. M2 adds core/persistence integration; M3 adds fixture/decode/preview suites; M4 adds real export verification and cancellation; M5 adds effect parity. Run appropriate checks before commits/PRs and include commands/results or precise environment blockers.

Cross-browser qualification tests actual API configurations rather than inferring from user-agent. Skip only with an explicit reason and mark profile unqualified. Maintain tests for unsupported states in browsers without codecs. E2E flakiness is investigated; retries do not turn an unobserved failure into proof of correctness. CI logs and artifacts omit private media/paths.

## Documentation-only validation

For M0, check all required documents and ADRs exist, Markdown relative links resolve, Git whitespace checks pass, paths and status distinguish plans from implementations, and no app/framework/dependency files were introduced. Review contracts for contradictions between product scope, time mapping, persistence and export. Application tests are not applicable until a runtime is created.

## Implemented M1 suites

`npm run test` covers state boundaries, normalization, actual empty workspace, all tool tabs, rename/escape, keyboard tab/resize behavior, preview settings, zoom and properties visibility. Playwright covers startup/no page errors, session reset on reload, pointer and keyboard resize, actual preview/zoom geometry, viewports 390/768/1024/1440, worker frame/pixel/cleanup validation, corrupt/oversized media, fixture generation/native playback, H.264 qualification and cancellation with real retry. The cancellation-only branch uses an explicitly stalled test worker; decode/encode/pixel suites use actual APIs. Run `npm run test:e2e:production` after build to exercise emitted worker/page assets, and `npm run test:e2e:headed` for visible-browser qualification. CI runs both dev and production suites.

M1 does not claim project persistence, timeline correctness, audio synchronization, full export validation, hardware acceleration or performance budgets are tested. Those suites await M2–M4 implementations.
