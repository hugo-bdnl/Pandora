/** Small statistics helpers for the performance harness (pure, unit-tested). */

export function sortedCopy(values: readonly number[]): number[] {
  return [...values].sort((a, b) => a - b);
}

/** Linear-interpolated percentile (type 7, as numpy default), q in [0, 100]. NaN on empty input. */
export function percentile(values: readonly number[], q: number): number {
  if (values.length === 0) return Number.NaN;
  if (q < 0 || q > 100) throw new RangeError(`percentile q must be in [0, 100], got ${q}`);
  const s = sortedCopy(values);
  const pos = ((s.length - 1) * q) / 100;
  const lo = Math.floor(pos);
  const hi = Math.ceil(pos);
  return s[lo]! + (s[hi]! - s[lo]!) * (pos - lo);
}

export function median(values: readonly number[]): number {
  return percentile(values, 50);
}

export function mean(values: readonly number[]): number {
  return values.length === 0 ? Number.NaN : values.reduce((a, b) => a + b, 0) / values.length;
}

export function max(values: readonly number[]): number {
  return values.length === 0 ? Number.NaN : values.reduce((a, b) => (b > a ? b : a), -Infinity);
}

export function min(values: readonly number[]): number {
  return values.length === 0 ? Number.NaN : values.reduce((a, b) => (b < a ? b : a), Infinity);
}

/** Share of values strictly above `threshold`. NaN on empty input. */
export function shareAbove(values: readonly number[], threshold: number): number {
  return values.length === 0 ? Number.NaN : values.filter((v) => v > threshold).length / values.length;
}

/** Keeps finite numbers only (probe fields may be null, e.g. gpuMs without timer query). */
export function finiteNumbers(values: readonly unknown[]): number[] {
  return values.filter((v): v is number => typeof v === "number" && Number.isFinite(v));
}
