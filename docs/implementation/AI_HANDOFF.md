# Shared ClipCraft engineering handoff

## Current authorized work (2026-10-14)

Continue full M6 on `feature/milestone-6-effects-transitions`. Latest verified main is
`81fd34049fda6970ca49cdac505785ab4ff30388`, merged M5 PR10 including its CI correction.
Implementation commit `3594d089b498da7da6895565d10351705e34e4b6` is committed and pushed.
[PR11](https://github.com/alfinjiji/clipcraft/pull/11) now has title
`feat: M6 transitions, filters and effects` and targets main. It remains draft while
latest GitHub CI runs; inspect actual PR head/checks rather than assuming their outcome.
Later documentation commits may update this handoff without changing the qualified
runtime source hashes.
GitHub API access now succeeds; do not assume the earlier authentication failure persists.

The owner approved the original M6 plan and subsequent WebGL/adaptive/source-overlap/
source-raster amendments. All four repeated initial source-raster native/Docker matrices
pass; full implementation is authorized. Do not ask again for these approvals. Preserve
all earlier raw failures and historical source hashes. CPU evidence SHA-256 remains
`129bdd0f2695779f8affaac7842aeb9c8c6f40b6a27522be08529a0537e28acd`.

Current local scope: schema 3 with strict v1/v2 migration; exact adjacent crossfade,
smooth dissolve/fade-to-black and phase-preserving clip fades; brightness/contrast/
saturation/tent blur/four presets; inspector/library/timeline controls; history and
save/reopen; transient live intent with cancellation/one commit; one shared CPU renderer
for adaptive preview and original-grid export; bounded source workers/leases/generations.
M4/M5 no-effect rendering and independent audio behavior remain supported.

## Evidence and remaining gate

Read [application status](MILESTONE_6_APPLICATION_STATUS.md) before any completion claim.
Latest native units: 143 in 28 files; typecheck passes. Four actual three-second
landscape/portrait 720p/1080p effect exports pass full-grid preview hashes, independent
FFmpeg pixels/PCM and exact frame/audio metadata. Full native sixty-second HD preview,
concurrent preview/export, two 1800-frame exports and ten lifecycle cycles pass in
`MILESTONE_6_APPLICATION_NATIVE_FULL.json`. Drops: 0.2778% ordinary/4.7778% concurrent;
no underruns; export-control ping P95 17.1 ms. Each sixty-second export takes about
21.8 minutes on the EPYC software host. Tracked ownership/release/byte ledgers pass;
post-GC heap falls 553836 bytes across ten cycles, sampled aggregate RSS rises 32.6 MiB.
Do not substitute RSS or JavaScript heap for private native-memory leak proof.

Both native/Docker long studies complete two 1800-frame outputs and ten lifecycle
cycles. Later cleanup/identity/idle-context fixes preserve effect math and exact sampling;
source/provenance differences are recorded. Current native/Docker four-geometry
changing-transition runs pass (0.2778–1.0% /0.5556–1.1111% drops), zero underruns and
<40 ms offset. Current ten-cycle warm-context audits release all idle/active resources,
retain at most two contexts, and record warm-up heap steps followed by plateaus rather
than claiming private/native leak freedom.

Final Docker development/build/HMR/OPFS/unit/static and browser gates pass: 6 tooling,
143 units in 28 files, 99 development +99 production browser tests (6.3/4.0 minutes).
Only verified unused task-owned Docker caches/images were removed to recover vfs ENOSPC;
user/PR10 images and persistent volumes stay intact. The same disk exhaustion invalidated a concurrent native run; its complete recovery
now passes 6 tooling, 143 units in28 files, 99 development +99 production browsers
(6.1/4.0 minutes), type/lint/format/import boundaries/build. Final source hashes and
measured stage distinctions are in APPLICATION_FINAL_PROVENANCE and LONG_PROVENANCE.
Local review finds no dependency/Make/Docker/CI changes, credentials or generated media.
Commit/push/PR11 update are complete. The next authorized action is verifying current
GitHub CI and fixing actual failures on this same branch. Initial implementation runs
are38550732407 (PR) and38550726493 (push); both reached browser gates without an earlier
failure. Later documentation commits trigger new CI; validate the actual latest head.

All mandatory local gates pass. The feature branch is pushed and existing PR11 is
updated to `feat: M6 transitions, filters and effects`, targeting main; verify CI
and fix failures on the same branch. Never merge automatically or begin M7. A passing
isolated capacity study or green historical CI does not establish full M6 completion.

## Environment and commands

Use the existing `/workspace/clipcraft` checkout; no worktree is needed. Preserve all
local source and evidence. Activate retained Node24.13.1/npm11.8.0 in each shell:
`PATH=/workspace/.toolchains/node-v24.13.1-linux-x64/bin:$PATH`,
`npm_config_cache=/workspace/.npm-cache`,
`PLAYWRIGHT_BROWSERS_PATH=/workspace/.cache/ms-playwright`.
Use `make format-check check` for native gates. Vite owned port5273 serves performance
studies; Playwright dev/production uses4173/4174. Performance cohorts run without
concurrent builds/tests. Keep logs/encoded media outside Git; preserve exit statuses.

Docker uses retained `/workspace/clipcraft-m6-docker` proxy/CA helpers, supported Make
`DOCKER` override, task-scoped Compose names, 4 GiB browser-test memory and 1 GiB shm.
Inspect capacity before vfs builds (32 GiB root disk); remove only verified unused
task-owned artifacts and retain volumes. Current-source read-only mounts must cover
app source/qualification, all package source, tests and relevant runner scripts.
Read AGENTS, current architecture/ADRs, Makefile and setup/runtime instructions.

## Product contracts and limitations

Local-first/free editing needs no login, upload, backend, paid API or GPU service.
React presents; pure schema/core own exact rational/frame commands; media-engine owns
codecs/resources/storage; rendering shares evaluation. No CSS effect or second export
algorithm. Preview approximation is labelled; full still/export use original inputs.
Effects allow <=1920 axis/2073600 sequence pixels, two video/four static contributions.
Native codecs, worker Canvas2D, OPFS/Web Locks and per-profile probes remain requirements.

VP9/Opus WebM is qualified in the recorded Chrome environment. AAC encoding is absent
there; audible MP4 is unavailable, and VP8 export remains blocked by fidelity evidence.
Heavy full-grid effects export slowly. SwiftShader is the GL probe result, not proof of
codec acceleration. Physical Android/iPhone, other browsers, GPU/thermal/battery/display
and arbitrary camera/4K/HDR/long-project performance remain unqualified. Backups/relink
remain necessary because browser storage is evictable. Optional cloud export is future
scope only. All prior evidence remains linked from the milestone status reports.
