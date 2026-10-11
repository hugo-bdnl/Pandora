/** Descriptive statistics over float64 samples. NaN samples (not measured) are ignored. */

export interface Distribution {
  readonly count: number;
  readonly mean: number | null;
  readonly median: number | null;
  readonly p95: number | null;
  readonly p99: number | null;
  readonly min: number | null;
  readonly max: number | null;
}

/** Linear-interpolated percentile (p in [0, 100]) of an ascending-sorted array; null when empty. */
export function percentileSorted(sorted: Float64Array, p: number): number | null {
  const n = sorted.length;
  if (n === 0) return null;
  if (n === 1) return sorted[0];
  const rank = (Math.min(100, Math.max(0, p)) / 100) * (n - 1);
  const lo = Math.floor(rank);
  const hi = Math.ceil(rank);
  return sorted[lo] + (sorted[hi] - sorted[lo]) * (rank - lo);
}

/** Distribution of the finite values of `values[from, to)`. */
export function distribution(values: ArrayLike<number>, from = 0, to = values.length): Distribution {
  let count = 0;
  const tmp = new Float64Array(Math.max(0, to - from));
  let sum = 0;
  for (let i = from; i < to; i++) {
    const v = values[i];
    if (Number.isFinite(v)) {
      tmp[count++] = v;
      sum += v;
    }
  }
  const sorted = tmp.subarray(0, count).sort();
  return {
    count,
    mean: count === 0 ? null : sum / count,
    median: percentileSorted(sorted, 50),
    p95: percentileSorted(sorted, 95),
    p99: percentileSorted(sorted, 99),
    min: count === 0 ? null : sorted[0],
    max: count === 0 ? null : sorted[count - 1],
  };
}
