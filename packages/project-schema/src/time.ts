export interface Rational {
  num: string;
  den: string;
}
const gcd = (a: bigint, b: bigint): bigint => (b === 0n ? (a < 0n ? -a : a) : gcd(b, a % b));
export function rational(
  num: bigint | number | string,
  den: bigint | number | string = 1,
): Rational {
  let n = BigInt(num);
  let d = BigInt(den);
  if (d === 0n) throw new Error('Zero rational denominator.');
  if (d < 0n) {
    n = -n;
    d = -d;
  }
  const g = gcd(n, d);
  n /= g;
  d /= g;
  if (n.toString().replace('-', '').length > 64 || d.toString().length > 64)
    throw new Error('Rational overflow.');
  return { num: String(n), den: String(d) };
}
export const ZERO = rational(0);
export const ONE = rational(1);
export const add = (a: Rational, b: Rational) =>
  rational(
    BigInt(a.num) * BigInt(b.den) + BigInt(b.num) * BigInt(a.den),
    BigInt(a.den) * BigInt(b.den),
  );
export const sub = (a: Rational, b: Rational) => add(a, rational(-BigInt(b.num), b.den));
export const mul = (a: Rational, b: Rational) =>
  rational(BigInt(a.num) * BigInt(b.num), BigInt(a.den) * BigInt(b.den));
export const compare = (a: Rational, b: Rational) => {
  const d = BigInt(a.num) * BigInt(b.den) - BigInt(b.num) * BigInt(a.den);
  return d < 0n ? -1 : d > 0n ? 1 : 0;
};
export const frameTime = (frame: number, fps: Rational) =>
  mul(rational(frame), rational(fps.den, fps.num));
export function floorFrames(time: Rational, fps: Rational): number {
  const r = mul(time, fps);
  const n = BigInt(r.num) / BigInt(r.den);
  const result = Number(n);
  if (!Number.isSafeInteger(result)) throw new Error('Frame overflow.');
  return result;
}
export function toMicroseconds(time: Rational): number {
  const r = mul(time, rational(1000000));
  if (BigInt(r.num) < 0n) throw new Error('Negative media timestamp.');
  const n = (BigInt(r.num) * 2n + BigInt(r.den)) / (2n * BigInt(r.den));
  const v = Number(n);
  if (!Number.isSafeInteger(v)) throw new Error('Timestamp overflow.');
  return v;
}
/** One adapter conversion of a finite media-library timestamp; never accumulated deltas. */
export function decimalTime(value: number): Rational {
  if (!Number.isFinite(value)) throw new Error('Invalid media timestamp.');
  const [coefficient, exponent = '0'] = String(value).toLowerCase().split('e');
  const [whole = '0', fraction = ''] = (coefficient ?? '').split('.');
  const power = Number(exponent) - fraction.length;
  const digits = BigInt(whole + fraction);
  return power >= 0
    ? rational(digits * 10n ** BigInt(power))
    : rational(digits, 10n ** BigInt(-power));
}
