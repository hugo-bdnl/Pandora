/**
 * Evaluation of a `MassiveStepPolynomial` (dense output of one accepted step).
 * Rein & Spiegel 2015 eq. 6-7; formulas documented in contracts/step-polynomial.ts.
 * Pure and allocation-free: writes into caller-provided arrays (hot-loop mutation, rule 5).
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";

/**
 * Writes position (m) and velocity (m/s) of the first `3 x bodyCount` entries of the outputs at
 * `tTdbS`. Throws RangeError if `tTdbS` is outside [t0, t0 + dt] or arrays are too short.
 */
export function evaluateStepPolynomial(
  p: MassiveStepPolynomial,
  tTdbS: number,
  positionOutM: Float64Array,
  velocityOutMPerS: Float64Array,
): void {
  const m = 3 * p.bodyCount;
  if (!(tTdbS >= p.t0TdbS && tTdbS <= p.t0TdbS + p.dtS)) {
    throw new RangeError(`t=${tTdbS} outside step [${p.t0TdbS}, ${p.t0TdbS + p.dtS}]`);
  }
  if (positionOutM.length < m || velocityOutMPerS.length < m) throw new RangeError("output arrays too short");
  if (p.b.length < 7 * m || p.positionM.length < m || p.velocityMPerS.length < m || p.accelerationMPerS2.length < m) {
    throw new RangeError("polynomial arrays inconsistent with bodyCount");
  }
  const h = (tTdbS - p.t0TdbS) / p.dtS;
  const dth = p.dtS * h;
  const b = p.b;
  for (let i = 0; i < m; i++) {
    const a0 = p.accelerationMPerS2[i]!;
    const b0 = b[i]!;
    const b1 = b[m + i]!;
    const b2 = b[2 * m + i]!;
    const b3 = b[3 * m + i]!;
    const b4 = b[4 * m + i]!;
    const b5 = b[5 * m + i]!;
    const b6 = b[6 * m + i]!;
    const vSeries = a0 + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
    const xSeries =
      a0 / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
    velocityOutMPerS[i] = p.velocityMPerS[i]! + dth * vSeries;
    positionOutM[i] = p.positionM[i]! + dth * (p.velocityMPerS[i]! + dth * xSeries);
  }
}
