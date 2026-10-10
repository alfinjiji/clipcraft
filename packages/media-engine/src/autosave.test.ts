import { describe, it, expect, vi } from 'vitest';
import { createProject } from '@clipcraft/project-schema';
import { Autosaver } from './repository';
const p = createProject('p', 's', '2026-10-10T00:00:00.000Z');
describe('autosave queue', () => {
  it('debounces committed edits and saves only the newest revision', async () => {
    vi.useFakeTimers();
    const save = vi.fn().mockResolvedValue(undefined),
      saved = vi.fn();
    const a = new Autosaver({ save }, null, saved, vi.fn());
    a.queue({ ...p, revision: 1 });
    a.queue({ ...p, revision: 2 });
    await vi.advanceTimersByTimeAsync(499);
    expect(save).not.toHaveBeenCalled();
    await vi.advanceTimersByTimeAsync(1);
    expect(save).toHaveBeenCalledExactlyOnceWith({ ...p, revision: 2 }, null);
    expect(saved).toHaveBeenCalledWith(2);
    vi.useRealTimers();
  });
  it('permits one write in flight and one latest pending slot with CAS chaining', async () => {
    let release: () => void = () => {};
    const gate = new Promise<void>((resolve) => (release = resolve));
    const save = vi
      .fn()
      .mockImplementationOnce(() => gate)
      .mockResolvedValue(undefined);
    const a = new Autosaver({ save }, 0, vi.fn(), vi.fn(), 10000);
    a.queue({ ...p, revision: 1 });
    const flush = a.flush();
    a.queue({ ...p, revision: 2 });
    a.queue({ ...p, revision: 3 });
    expect(save).toHaveBeenCalledTimes(1);
    release();
    await flush;
    expect(save).toHaveBeenCalledTimes(2);
    expect(save.mock.calls[1]).toEqual([{ ...p, revision: 3 }, 1]);
    a.discard();
  });
  it('stops retry on quota/conflict errors; explicit retry retains unsaved revision', async () => {
    const error = new Error('quota'),
      save = vi.fn().mockRejectedValueOnce(error).mockResolvedValue(undefined),
      onError = vi.fn(),
      saved = vi.fn();
    const a = new Autosaver({ save }, null, saved, onError, 1);
    a.queue({ ...p, revision: 1 });
    await a.flush();
    expect(onError).toHaveBeenCalledWith(error);
    expect(saved).not.toHaveBeenCalled();
    await new Promise((r) => setTimeout(r, 10));
    expect(save).toHaveBeenCalledTimes(1);
    await a.flush();
    expect(saved).toHaveBeenCalledWith(1);
    a.discard();
  });
});
