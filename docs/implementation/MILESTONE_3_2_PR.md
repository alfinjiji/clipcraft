# Fix stale frame submission at playback boundaries

A composition selected from the audio clock could expire during synchronous cursor publication or Canvas work. The merged-main production baseline drew stale identity and reported 41.33 ms, exceeding the unchanged strict <40 ms requirement. Playback now checks its converted half-open frame interval immediately before writing, closes expired compositions, and publishes cursor state after drawing. AudioContext remains the master clock; source mapping, mixing, queues, caches and saved project data are unchanged.

## Architecture and file inventory

- `packages/rendering/src/playback.ts`: final freshness guard, scalar expiry diagnostic, opaque composition replacement and consistent post-draw clock sample for metrics/dataset.
- `tests/e2e/preview.spec.ts`: controlled 50 ms synchronous Canvas fault, observed rejection, strict timing, real audio continuity and resource/end-pixel assertions. Original stall test remains intact.
- `scripts/qualify-playback-timing.mjs`: separate real-media frame/rAF/audio-clock/P95/load tracing with FIFO faults, no production import.
- `scripts/benchmark-preview.mjs`: optional report destination so new benchmarks preserve historical evidence.
- `AGENTS.md`, README, PRODUCT, RENDERING, RISKS, TESTING, ROADMAP, STATUS: current owner gate, measurement meaning and limitations.
- ADR 0011 plus index: decision and alternatives.
- M3.2 status, before/timing/real-media evidence and this local PR draft: reproducible results and review notes.

## Validation and verification

See [current exact results and commands](MILESTONE_3_2_STATUS.md). Baseline and intermediate failures remain recorded. The final focused tests pass 20 development and 20 production repetitions; final tracing has maximum offsets of 28/21.33 ms respectively, P95 ≤21.33 ms and zero underruns across sixteen runs. Full dev/production suites each pass 61 tests. Headed supplied media completes naturally with zero fixed-code underruns; loaded portrait offset reaches 37.33 ms. Portrait cadence/hold variability and a failed baseline comparison remain explicitly recorded.

## Risks and limits

Canvas draw completion against AudioContext is a software metric, not calibrated speaker/display latency. Held-image excess/drops remain distinct. Arbitrary OS/browser/GPU stalls, unqualified browsers and long/high-resolution projects retain their prior limits. No export, proxy/conversion, new dependency, saved schema change or source-media rewrite.

Local review only. No push or merge. After owner review/merge, rerun M4's mandatory complete baseline before export work.
