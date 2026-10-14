/** One-ready/one-in-flight decoder lane with explicit ownership and generations. */
export class FrameLane<T> {
  private generation = 0;
  private ready: { frame: number; value: T } | null = null;
  private flight: { frame: number; generation: number; promise: Promise<void> } | null = null;
  private failure: unknown = null;
  private acquiring = false;
  private active: { value: T; closed: boolean } | null = null;
  private disposed = false;
  readonly stats = {
    opened: 0,
    closed: 0,
    stale: 0,
    generations: 0,
    ready: 0,
    inFlight: 0,
    active: 0,
    peakReady: 0,
    peakInFlight: 0,
    ownedBytes: 0,
    peakOwnedBytes: 0,
  };
  constructor(
    private decode: (frame: number, generation: number) => Promise<T>,
    private closeValue: (value: T) => void,
    private bytes: (value: T) => number,
    readonly reservationBytes: number,
    private reset: (generation: number) => void = () => {},
  ) {
    if (
      !Number.isSafeInteger(reservationBytes) ||
      reservationBytes < 1 ||
      reservationBytes > 4 * 1024 ** 2
    )
      throw new Error('Invalid decode reservation.');
  }
  private check() {
    if (this.disposed) throw new Error('Decode lane disposed.');
  }
  private close(value: T) {
    this.closeValue(value);
    this.stats.closed++;
    this.stats.ownedBytes -= this.bytes(value);
  }
  private start(frame: number) {
    this.check();
    if (this.ready || this.flight) throw new Error('Decode lane backpressure.');
    const generation = this.generation;
    const flight = { frame, generation, promise: Promise.resolve() };
    this.flight = flight;
    this.stats.inFlight = 1;
    this.stats.peakInFlight = 1;
    flight.promise = Promise.resolve()
      .then(() => this.decode(frame, generation))
      .then((value) => {
        this.stats.opened++;
        this.stats.ownedBytes += this.bytes(value);
        this.stats.peakOwnedBytes = Math.max(this.stats.peakOwnedBytes, this.stats.ownedBytes);
        if (this.bytes(value) > this.reservationBytes) {
          this.close(value);
          throw new Error('Decoded bitmap exceeds its reserved bound.');
        }
        if (this.disposed || generation !== this.generation) {
          this.stats.stale++;
          this.close(value);
        } else {
          this.ready = { frame, value };
          this.stats.ready = 1;
          this.stats.peakReady = 1;
        }
      })
      .catch((error) => {
        if (generation === this.generation) this.failure = error;
      })
      .finally(() => {
        this.flight = null;
        this.stats.inFlight = 0;
      });
  }
  invalidate() {
    this.generation++;
    this.stats.generations++;
    this.failure = null;
    if (this.ready) this.close(this.ready.value);
    this.ready = null;
    this.stats.ready = 0;
    if (this.active && !this.active.closed) {
      this.close(this.active.value);
      this.active.closed = true;
    }
    this.active = null;
    this.stats.active = 0;
    this.reset(this.generation);
  }
  async acquire(frame: number) {
    this.check();
    if (!Number.isSafeInteger(frame) || frame < 0 || frame > 86400 * 240)
      throw new Error('Invalid source frame.');
    if (this.acquiring || this.active) throw new Error('One active decode consumer is permitted.');
    this.acquiring = true;
    if ((this.ready && this.ready.frame !== frame) || (this.flight && this.flight.frame !== frame))
      this.invalidate();
    const generation = this.generation;
    try {
      if (this.flight) await this.flight.promise;
      if (generation !== this.generation || this.disposed)
        throw new Error('Stale decode generation.');
      if (this.failure) throw this.failure;
      if (!this.ready) {
        this.start(frame);
        await this.flight!.promise;
      }
      if (generation !== this.generation || this.disposed)
        throw new Error('Stale decode generation.');
      if (this.failure) throw this.failure;
      const ready = this.ready as { frame: number; value: T } | null;
      if (!ready || ready.frame !== frame) throw new Error('Decoded frame identity mismatch.');
      this.ready = null;
      this.stats.ready = 0;
      const lease = { value: ready.value, closed: false };
      this.active = lease;
      this.stats.active = 1;
      return {
        value: lease.value,
        release: () => {
          if (lease.closed) return;
          this.close(lease.value);
          lease.closed = true;
          if (this.active === lease) {
            this.active = null;
            this.stats.active = 0;
          }
        },
      };
    } finally {
      this.acquiring = false;
    }
  }
  prefetch(frame: number) {
    this.check();
    if (!Number.isSafeInteger(frame) || frame < 0 || frame > 86400 * 240)
      throw new Error('Invalid prefetch frame.');
    if (this.failure) throw this.failure;
    if (this.ready || this.flight) {
      if ((this.ready?.frame ?? this.flight?.frame) !== frame)
        throw new Error('Decode lane backpressure.');
      return;
    }
    this.start(frame);
  }
  async dispose() {
    if (this.disposed) return;
    this.disposed = true;
    this.invalidate();
    if (this.flight) await this.flight.promise;
  }
}
