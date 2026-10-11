# M3.2 playback timing stabilization

Status: focused timing fix qualified locally; awaiting owner review and merge approval. Branch `feature/milestone-3.2-playback-timing`, isolated from the protected M3 checkout, based on verified merged main `ae932b9b49359c0089270fb46f5115572ae72218`. No export/M4 implementation, push or merge.

## Root cause and measurement

The original offset is `abs(anchor + max(0, AudioContext.currentTime - clockOrigin) - frameTime(presentedFrame)) * 1000`, sampled after Canvas drawing. It measures software frame-start identity against the audio render clock, including within-frame phase and synchronous scheduling cost. It is not speaker/display latency. It does not measure continuously held content during missing compositions; the separate maximum excess-hold and dropped-frame diagnostics must also be reviewed.

Tick's earlier frame selection could become stale across synchronous state publication/Canvas acquisition/clearing. The frame was not revalidated before drawing. Exact rational source/frame mapping remains correct; decode-worker FIFO pressure determines which compositions are ready, but does not authorize drawing a stale ready identity. The clock anchor is unchanged and timestamps derive from the master clock rather than accumulated deltas.

Baseline production was 59/60, failing at 41.33 ms. A preliminary development original-test run reported threshold failures at 41.33 and 44 ms. Its initial repetitions overlapped the tail of production tracing and a candidate edit occurred near the end; the passing repetitions are excluded from before/after qualification. These failures are load-sensitive reproduction evidence, not isolated performance claims. Six isolated dev tracing runs and six prod tracing runs completed naturally without underruns. Eight additional two-context development traces captured frame 85 at selection time 2.8626667 s and draw time 2.8733333 s, beyond its exclusive endpoint 2.8666667 s. The clock advanced 10.6667 ms over 1.1 ms main-thread time. A separate controlled synchronous Canvas cost fails the baseline at 60 ms.

A first candidate recheck still had one 42.67 ms failure in twelve repeated tests. That candidate still left rational conversion after its final clock read; the remaining critical section was narrowed before accepting another result. Final candidate converts boundaries/acquires Canvas before the last clock read, rejects expired compositions, omits redundant clearing and publishes cursor state afterward. The post-draw metric and strict <40 ms assertion remain unchanged. The dataset now records the identical post-draw clock sample instead of taking another later sample. [ADR 0011](../decisions/0011-playback-presentation-freshness.md).

## Validation

Type checking, ESLint/package boundaries/Prettier, all 56 unit/component/integration tests across eleven files and the build pass on the final controller. The focused pair of tests passes ten repetitions each in development (20 tests, 2.9 minutes) and production (20 tests, 1.8 minutes), two workers with zero retries/skips. The original transient-stall test is unchanged.

Eight final development plus eight production trace runs also pass with two concurrent contexts per batch; build cohorts ran sequentially, without other suites. Maximum native post-draw offsets: development 28 ms, production 21.33 ms. Per-run P95 ranges: development 10.67–21.33 ms, production 10.67–21.33 ms. Zero underruns and zero live workers in all sixteen runs; every sequence reaches six-second natural end. Actual injected stall lengths are 1200.1–1214 ms. The forced 80 ms/request video delay intentionally limits cadence: 120–129 dropped sequence frames and substantial held-image time are retained in the report, not reclassified as smooth playback. [Before traces](MILESTONE_3_2_BEFORE.json), [final frame/audio/rAF timestamps](MILESTONE_3_2_TIMING.json).

Complete development browser suite: **61 passed in 4.8 minutes**, two workers, zero retries/skips. Covers seeking/steps, pause/resume, real PCM, multiple layers/audio sources, edits, persisted aspect, stall recovery, repeated playback, native/worker cleanup, import/storage and responsive UI. Complete production browser suite: **61 passed in 2.2 minutes**, two workers, zero retries/skips. All automated gates are green. Headed Linux Chrome 154.0.8037.97 qualification is complete on the recorded i5-9300H, eight-logical-CPU, 7.59-GiB laptop, viewport 1440×900. Node 24.13.1/npm 11.8.0. [Anonymized supplied-media and comparisons](MILESTONE_3_2_MEDIA.json), [owned overlap/audio/native cleanup](MILESTONE_3_2_OVERLAP.json).

Supplied 360p and 720p sources both complete 30.033 seconds with 902 compositions (~30.03 sequence FPS), zero drops/underruns and maximum offsets 21.33/22.67 ms. The first 360p case briefly overlapped the final static lint check and is not an isolated performance claim. Production portrait completes 60.367 seconds, ~29.12 FPS, 54 drops, maximum offset 32 ms, maximum excess hold 685.33 ms, one rejected composition and zero underruns. Every supplied-media run preserves project revision, balances four created/terminated workers and suspends its AudioContext.

Portrait performance is materially variable: the earlier M3.1 report had 20 drops and 137.33 ms excess hold, so the new production result prompted matched comparison instead of a no-regression claim. An initial development pair records baseline/fixed 51/87 drops, ~29.17/28.58 FPS. A balanced fixed–baseline–baseline–fixed cohort in one browser records 79/155/17/160 drops; the third (baseline) run pauses with one underrun at 21.615 seconds and is retained as a failed full-duration comparison. Both fixed runs end at 60.367 seconds with zero underruns, ~28.71/27.37 FPS and maximum offsets 32/37.33 ms. Their excess holds reach 613.33/938.67 ms. One-minute OS load rises 1.88→7.32; the baseline also has 706.67 ms excess hold and a 3248 ms hold in the failed run. These observations show shared load-sensitive throughput, not a consistent new cadence defect or universal performance equivalence. **Portrait stutter remains a practical limitation**, despite stable qualified draw offsets. Do not hide the baseline underrun or the fixed dropped frames.

Two-video/four-audio owned overlap completes three cycles at 30/29/30 FPS, 0/3/0 drops, zero underruns and maximum offset 21.33 ms. Seek median/P95: 110.70/131 ms. All 35 workers terminate; five native video decoders, two audio decoders, 60 consumed samples, three cached bitmaps and three retained iterators close. Native PCM onset/chunk/gain/mute parity checks pass. The reused AudioContext is suspended. This is software qualification, not calibrated physical audio/display latency.

The original 40 ms test, all existing assertions, deadlines and zero-retry policy are preserved. No new underruns occur in final fixed-code repetitions/traces/supplied-media cases. No assertion is weakened and no failed run is removed from evidence.

## Verification

Use pinned Node/npm and `npm ci`; `npm run typecheck`, `npm run lint`, `npm run test`, `npm run build`. In an isolated server checkout:

```sh
CLIPCRAFT_E2E_PORT=4473 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e -- --grep 'bounded audio headroom survives|frame expiring during Canvas' --repeat-each=10 --workers=2
CLIPCRAFT_E2E_PORT=4474 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production -- --grep 'bounded audio headroom survives|frame expiring during Canvas' --repeat-each=10 --workers=2
CLIPCRAFT_E2E_PORT=4473 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e -- --workers=2
CLIPCRAFT_E2E_PORT=4474 PLAYWRIGHT_CHANNEL=chrome npm run test:e2e:production -- --workers=2
```

Run tracing separately from suites: `CLIPCRAFT_BASE_URL=http://127.0.0.1:4473 CLIPCRAFT_TIMING_REPEATS=8 CLIPCRAFT_TIMING_WORKERS=2 CLIPCRAFT_TIMING_REPORT=/tmp/timing.json node scripts/qualify-playback-timing.mjs`. Use 4474 and `CLIPCRAFT_TIMING_BUILD=production` for built artifacts, `CLIPCRAFT_HEADED=1` for headed Chrome. Native PCM/decoding remain real; test-only worker fault injection is FIFO 80 ms video requests and a single 1200 ms stall. Record all runs rather than retrying failures away. The controlled Canvas test performs one finite 50 ms CPU fault, never an application playback sleep.

## Limits and next gate

No universal browser/hardware or physical output-latency guarantee. Main-thread stalls can still hold old pixels/drop frames; these metrics remain visible. Existing 4K/headless/long-project limits remain. No conversion, proxy or export is introduced. Owner review and merge approval are required. After M3.2 is approved and merged, rerun the complete M4 baseline; do not proceed to export before that gate passes.


## Reproduce the overlap qualification

With the production server running, use `CLIPCRAFT_BASE_URL=http://127.0.0.1:4474 CLIPCRAFT_HEADED=1 CLIPCRAFT_BENCHMARK_COMPATIBILITY=1 CLIPCRAFT_BENCHMARK_REPORT=/tmp/m32-overlap.json PLAYWRIGHT_CHANNEL=chrome node scripts/benchmark-preview.mjs`. The explicit destination preserves historical reports. Supplied-media comparison used a local full-duration harness outside Git, with isolated contexts and identical UI import/play/diagnostic flows; private originals/names/paths/hashes remain outside Git. Results retain all measured cases and source hashes for the controller.
