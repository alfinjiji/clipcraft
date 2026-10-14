import { describe, it, expect } from 'vitest';
import { FrameLane } from './frame-lane';
type Image = { frame: number; bytes: number; closed: number };
function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}
function lane(decode: (frame: number, generation: number) => Promise<Image>) {
  return new FrameLane(
    decode,
    (value) => {
      value.closed++;
    },
    (value) => value.bytes,
    16,
  );
}
const image = (frame: number, bytes = 16): Image => ({ frame, bytes, closed: 0 });
describe('bounded decode lane', () => {
  it('uses full timeline frame identities beyond the isolated ninety-frame fixture', async () => {
    const port = lane(async (frame) => image(frame));
    const lease = await port.acquire(1800);
    expect(lease.value.frame).toBe(1800);
    lease.release();
    await expect(port.acquire(86400 * 240 + 1)).rejects.toThrow('Invalid');
    await port.dispose();
    expect(port.stats.opened).toBe(port.stats.closed);
  });
  it('applies backpressure while a frame is in flight and releases every lease once', async () => {
    const pending = deferred<Image>(),
      decoded = image(1);
    const port = lane(() => pending.promise);
    port.prefetch(1);
    port.prefetch(1);
    expect(() => port.prefetch(2)).toThrow('backpressure');
    const task = port.acquire(1);
    await expect(port.acquire(1)).rejects.toThrow('active');
    pending.resolve(decoded);
    const lease = await task;
    expect(lease.value.frame).toBe(1);
    lease.release();
    lease.release();
    await port.dispose();
    expect(decoded.closed).toBe(1);
    expect(port.stats.opened).toBe(port.stats.closed);
    expect(port.stats.inFlight + port.stats.ready + port.stats.active).toBe(0);
  });
  it('invalidates an old in-flight reply before seeking to a new frame', async () => {
    const stale = image(1),
      fresh = image(8),
      old = deferred<Image>();
    const port = lane((frame) => (frame === 1 ? old.promise : Promise.resolve(fresh)));
    port.prefetch(1);
    const seeking = port.acquire(8);
    old.resolve(stale);
    const lease = await seeking;
    expect(lease.value.frame).toBe(8);
    expect(stale.closed).toBe(1);
    expect(port.stats.stale).toBe(1);
    lease.release();
    await port.dispose();
    expect(port.stats.opened).toBe(port.stats.closed);
  });
  it('rejects a cancelled consumer and closes its late bitmap', async () => {
    const old = deferred<Image>(),
      bitmap = image(4),
      port = lane(() => old.promise);
    const consumer = port.acquire(4);
    port.invalidate();
    old.resolve(bitmap);
    await expect(consumer).rejects.toThrow('Stale');
    await port.dispose();
    expect(bitmap.closed).toBe(1);
  });
  it('closes prefetched and active frames when disposed, including a late reply', async () => {
    const next = deferred<Image>(),
      a = image(0),
      b = image(1);
    const port = lane((frame) => (frame ? next.promise : Promise.resolve(a)));
    const lease = await port.acquire(0);
    port.prefetch(1);
    const disposing = port.dispose();
    next.resolve(b);
    await disposing;
    lease.release();
    expect(a.closed).toBe(1);
    expect(b.closed).toBe(1);
    expect(port.stats.ownedBytes).toBe(0);
    await expect(port.acquire(2)).rejects.toThrow('disposed');
  });
  it('rejects an over-budget bitmap without retaining ownership', async () => {
    const tooLarge = image(0, 20),
      port = lane(async () => tooLarge);
    await expect(port.acquire(0)).rejects.toThrow('reserved bound');
    await port.dispose();
    expect(tooLarge.closed).toBe(1);
    expect(port.stats.ownedBytes).toBe(0);
  });
  it('preserves a failed prefetch error instead of returning another frame', async () => {
    const port = lane(async () => {
      throw new Error('Native decoder failed');
    });
    port.prefetch(3);
    await expect(port.acquire(3)).rejects.toThrow('Native decoder failed');
    await port.dispose();
    expect(port.stats.opened).toBe(0);
  });
  it('bounds a long forward sequence without an accumulating processed-frame queue', async () => {
    const port = lane(async (frame) => image(frame));
    for (let frame = 0; frame < 60; frame++) {
      const lease = await port.acquire(frame);
      expect(lease.value.frame).toBe(frame);
      if (frame < 59) port.prefetch(frame + 1);
      await Promise.resolve();
      lease.release();
    }
    await port.dispose();
    expect(port.stats.opened).toBe(60);
    expect(port.stats.closed).toBe(60);
    expect(port.stats.peakOwnedBytes).toBeLessThanOrEqual(32);
    expect(port.stats.peakReady).toBe(1);
    expect(port.stats.peakInFlight).toBe(1);
  });
});
