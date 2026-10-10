import { it, expect, describe } from 'vitest';
import { createProject } from './model';
import { validateProject, parseProject, serializeProject } from './validation';
import { rational, frameTime, toMicroseconds, decimalTime, floorFrames, add } from './time';
const p = () => createProject('p', 's', '2026-10-10T00:00:00.000Z');
describe('exact rational time', () => {
  it('normalizes, preserves rational FPS and rounds only at the media boundary', () => {
    expect(rational(10, 20)).toEqual({ num: '1', den: '2' });
    expect(frameTime(60, rational(30000, 1001))).toEqual(rational(1001, 500));
    expect(toMicroseconds(rational(1, 2000000))).toBe(1);
    expect(toMicroseconds(frameTime(30000, rational(30000, 1001)))).toBe(1001000000);
    expect(floorFrames(rational(1), rational(30000, 1001))).toBe(29);
    expect(decimalTime(1e-7)).toEqual(rational(1, 10000000));
    expect(decimalTime(-0.125)).toEqual(rational(-1, 8));
    expect(() => rational(1, 0)).toThrow();
    expect(() => rational('9'.repeat(65))).toThrow();
    expect(add(rational(1, 3), rational(2, 3))).toEqual(rational(1));
  });
});
describe('bounded version 1 validation', () => {
  it('accepts empty projects and serializes only portable data', () => {
    expect(parseProject(serializeProject(p()))).toEqual(p());
  });
  it.each([
    '{',
    '{"format":"clipcraft","schemaVersion":2}',
    '{"__proto__":{}}',
    '{"constructor":{}}',
  ])('rejects malformed/unknown/unsafe envelope %s', (text) =>
    expect(() => parseProject(text)).toThrow(),
  );
  it('rejects noncanonical/oversized rationals, unsafe frames and missing active sequence', () => {
    const a = p();
    a.sequences[0]!.fps = { num: '60', den: '2' };
    expect(() => validateProject(a)).toThrow('canonical');
    a.sequences[0]!.fps = { num: '9'.repeat(65), den: '1' };
    expect(() => validateProject(a)).toThrow();
    a.sequences[0]!.fps = rational(30);
    a.activeSequenceId = 'missing';
    expect(() => validateProject(a)).toThrow('Missing active');
    a.activeSequenceId = 's';
    a.revision = Number.MAX_SAFE_INTEGER + 1;
    expect(() => validateProject(a)).toThrow();
  });
  it('rejects extra native/arbitrary fields, future effects and dangling graph references', () => {
    expect(() => validateProject({ ...p(), blob: new Blob() })).toThrow('unknown field');
    const a = p();
    a.sequences[0]!.trackOrder = ['missing'];
    expect(() => validateProject(a)).toThrow('trackOrder');
    expect(() => validateProject({ ...p(), effects: [] })).toThrow();
  });
  it('limits byte count, array count and nesting before deep validation', () => {
    expect(() => parseProject(' '.repeat(10 * 1024 * 1024 + 1))).toThrow('10 MiB');
    expect(() => parseProject('['.repeat(33) + '0' + ']'.repeat(33))).toThrow('nesting');
    expect(() =>
      validateProject({ ...p(), assets: Array.from({ length: 1001 }, () => ({})) }),
    ).toThrow('1000');
  });
});
