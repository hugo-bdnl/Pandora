/**
 * Compensated-summation helpers shared by `Ias15Integrator` and `ParticleShard`
 * (Rein & Spiegel 2015 section 3.2; Kahan 1965; Dekker 1971).
 *
 * Hot-loop mutation (rule 5): `kahanAdd` updates its array arguments in place.
 */

/** Kahan step: `sum[i] += inc`, the lost low-order part being carried in `comp[i]` (true value = sum - comp). */
export function kahanAdd(sum: Float64Array, comp: Float64Array, i: number, inc: number): void {
  const y = inc - comp[i]!;
  const s = sum[i]! + y;
  comp[i] = s - sum[i]! - y;
  sum[i] = s;
}

/** Veltkamp splitter 2^27 + 1 for float64. */
const VELTKAMP_SPLITTER = 134217729;

/**
 * Exact rounding error `e` of the product `p = fl(a * b)`, so that a * b = p + e (Dekker 1971).
 * JavaScript has no fused multiply-add. Valid when no overflow occurs in the split.
 */
export function twoProductError(a: number, b: number, p: number): number {
  let t = VELTKAMP_SPLITTER * a;
  const aHi = t - (t - a);
  const aLo = a - aHi;
  t = VELTKAMP_SPLITTER * b;
  const bHi = t - (t - b);
  const bLo = b - bHi;
  return aHi * bHi - p + aHi * bLo + aLo * bHi + aLo * bLo;
}
