import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';

// Audit completed real operations; this cannot turn a partial study into a pass.
const path = process.argv[2];
assert(path, 'Provide a completed M6 application report path.');
const report = JSON.parse(await readFile(path, 'utf8'));
const lifecycleOnly = process.argv.includes('--lifecycle-only');
const mib = 1024 ** 2;
function decoder(d) {
  assert.equal(d.inputs, 0);
  assert.equal(d.activeOperations, 0);
  assert.equal(d.videoCursors, 0);
  assert.equal(d.cachedVideoBytes, 0);
  assert.equal(d.openedInputs, d.disposedInputs);
  assert.equal(d.openedSamples, d.closedSamples);
  assert.equal(d.cacheBitmapsOpened, d.cacheBitmapsClosed);
  assert.equal(d.videoCursorStarts, d.videoCursorCloses);
  assert(d.peakCachedVideoBytes <= 64 * mib);
}
function renderer(r, released) {
  assert(r.ledger.scratchBytes <= (r.grid.approximate ? 48 : 96) * mib);
  assert(r.stats.peakInputBytes <= 128 * mib);
  assert.equal(r.stats.imagesOpened, r.stats.imagesReleased);
  if (released) {
    assert.equal(r.cpu.disposed, true);
    assert.equal(r.cpu.cacheBytes, 0);
    assert.equal(r.cpu.cacheEntries, 0);
    assert.equal(r.cpu.portsOpened, 2);
    assert.equal(r.cpu.portsClosed, 2);
  }
}
function release(r) {
  renderer(r.renderer, true);
  const m = r.media;
  assert(m.stats.peakTransferReservationBytes <= 16 * mib);
  if (m.stats.peakSourceContexts !== undefined) assert(m.stats.peakSourceContexts <= 2);
  if (m.idleSourceContexts !== undefined) assert.equal(m.idleSourceContexts, 0);
  assert.equal(m.stats.releasedSources, m.stats.balancedReleases);
  assert.equal(m.aggregateCachedVideoBytes, 0);
  assert.deepEqual(m.ports, []);
  assert.equal(m.static.cachedBytes, 0);
  assert.equal(m.static.fontFaces, 0);
  assert.equal(m.static.opened, m.static.closed);
  m.decoders.forEach(decoder);
  for (const source of m.released) {
    const l = source.lane,
      w = source.worker;
    assert.equal(l.opened, l.closed);
    for (const k of ['ready', 'inFlight', 'active', 'ownedBytes']) assert.equal(l[k], 0);
    assert(l.peakReady <= 1 && l.peakInFlight <= 1);
    assert.equal(w.produced, w.transferred + w.closed);
    if (w.decoder) decoder(w.decoder);
  }
  assert.equal(r.outputs.produced, r.outputs.transferred + r.outputs.closed);
}
if (lifecycleOnly) {
  assert.equal(report.outcome, 'PASS_M6_LIFECYCLE_QUALIFICATION');
  assert.equal(report.scope, 'lifecycle-only resource qualification');
} else {
  assert.equal(report.outcome, 'PASS_M6_APPLICATION_QUALIFICATION');
  assert.equal(report.scope, 'complete application qualification');
  assert(report.preview.dropPercentage < 5);
  assert(report.preview.after.maxAvOffsetMs < 40);
  assert.equal(report.preview.before.underruns, report.preview.after.underruns);
  assert(report.concurrent.dropPercentage < 5);
  assert(report.concurrent.after.maxAvOffsetMs < 40);
  assert.equal(report.concurrent.before.underruns, report.concurrent.after.underruns);
  assert(report.concurrent.exportFramesAfter > report.concurrent.exportFramesBefore);
  assert(report.concurrent.pingSamples > 0 && report.concurrent.pingP95Ms <= 50);
  assert.deepEqual(
    report.cases.map((c) => c.size),
    [720, 1080],
  );
  for (const c of report.cases) {
    assert.equal(c.frames, 1800);
    assert.equal(c.independentDecode, true);
    assert.deepEqual(c.stagesAfterClose, []);
    assert(c.cleanupLatencyMs <= 10000);
    const result = c.audit.result;
    assert.equal(result.kind, 'complete');
    assert.equal(result.result.frames, 1800);
    assert.equal(result.result.samples, 2880000);
    assert.equal(result.encoding.encodedFrames, 1800);
    assert.equal(result.encoding.submittedFrames, 1800);
    assert(result.encoding.peakPendingVideoFrames <= 1);
    renderer(result.result.effects, true);
    decoder(result.decoder);
  }
}
assert.equal(report.cleanupCycles.length, 10);
assert(report.contextReleases.length >= 10);
report.contextReleases.forEach(release);
for (const c of report.cleanupCycles) {
  const e = c.emptyDiagnostics;
  assert.equal(e.sources, 0);
  assert.equal(e.bitmapsHeld, 0);
  assert.equal(e.bitmapsOpened, e.bitmapsClosed);
  assert.equal(e.compositionsOpened, e.compositionsClosed);
  assert.equal(e.media.workers, 0);
  assert.equal(e.media.pending, 0);
  assert.equal(e.media.effects.workers, 0);
  assert.equal(e.media.effects.pending, 0);
  assert.equal(e.media.effects.outputs.forcedReleases, 0);
  release(e.media.effects.released);
}
const first = report.cleanupCycles[0],
  last = report.cleanupCycles.at(-1);
console.log(
  JSON.stringify(
    {
      outcome: lifecycleOnly
        ? 'PASS_COMPLETED_LIFECYCLE_RESOURCE_AUDIT'
        : 'PASS_COMPLETED_APPLICATION_RESOURCE_AUDIT',
      cycles: 10,
      releasedContexts: report.contextReleases.length,
      postGcHeapFirstBytes: first.heap.usedSize,
      postGcHeapLastBytes: last.heap.usedSize,
      heapChangeBytes: last.heap.usedSize - first.heap.usedSize,
      sampledRssChangeBytes: last.rssBytes - first.rssBytes,
      memoryLimit:
        'Explicit ownership/byte ledgers pass; sampled aggregate RSS is not private native memory or a universal leak guarantee.',
    },
    null,
    2,
  ),
);
