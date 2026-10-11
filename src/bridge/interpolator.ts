/**
 * Interpolation of StateFrames (sequences.md section 2): cubic Hermite for massive bodies (positions
 * and velocities are in the frame), linear for test particles (positions only). Purely visual: the
 * physics never depends on it.
 *
 * Hot path: `interpolateFrames` allocates nothing and writes into a caller-owned `InterpolatedState`.
 */
import { FLOATS_PER_MASSIVE_BODY } from "../contracts/index.ts";

/** Result of an interpolation, reused from frame to frame. Arrays are float64, SI units. */
export interface InterpolatedState {
  tTdbS: number;
  readonly massiveCount: number;
  readonly particleCount: number;
  /** x, y, z per massive body, m, ICRF barycentric. Length 3 x massiveCount. */
  readonly bodyPositionM: Float64Array;
  /** vx, vy, vz per massive body, m/s (derivative of the Hermite interpolant). Length 3 x massiveCount. */
  readonly bodyVelocityMPerS: Float64Array;
  /** x, y, z per particle, m. Length 3 x particleCount. */
  readonly particlePositionM: Float64Array;
}

export function createInterpolatedState(massiveCount: number, particleCount: number): InterpolatedState {
  return {
    tTdbS: 0,
    massiveCount,
    particleCount,
    bodyPositionM: new Float64Array(3 * massiveCount),
    bodyVelocityMPerS: new Float64Array(3 * massiveCount),
    particlePositionM: new Float64Array(3 * particleCount),
  };
}

/**
 * Cubic Hermite value for one coordinate. `s` in [0,1] is the normalised time, `hS` the interval in s.
 * Exact for polynomials up to degree 3 in time.
 */
export function hermiteValue(p0: number, v0: number, p1: number, v1: number, hS: number, s: number): number {
  const s2 = s * s;
  const s3 = s2 * s;
  return (2 * s3 - 3 * s2 + 1) * p0 + (s3 - 2 * s2 + s) * hS * v0 + (-2 * s3 + 3 * s2) * p1 + (s3 - s2) * hS * v1;
}

/** Derivative (m/s) of `hermiteValue` with respect to time. */
export function hermiteDerivative(p0: number, v0: number, p1: number, v1: number, hS: number, s: number): number {
  const s2 = s * s;
  return ((6 * s2 - 6 * s) * (p0 - p1)) / hS + (3 * s2 - 4 * s + 1) * v0 + (3 * s2 - 2 * s) * v1;
}

/**
 * Interpolates the frame pair (`a` at `tAS`, `b` at `tBS`) at `tS` into `out`.
 * `tS` outside [tAS, tBS] is clamped (no extrapolation). Spacing may be non uniform.
 * `a` and `b` must both be laid out for `out.massiveCount` / `out.particleCount`.
 */
export function interpolateFrames(
  out: InterpolatedState,
  a: Float64Array,
  tAS: number,
  b: Float64Array,
  tBS: number,
  tS: number,
): void {
  const m = out.massiveCount;
  const hS = tBS - tAS;
  const degenerate = !(hS > 0);
  const s = degenerate ? 0 : Math.min(1, Math.max(0, (tS - tAS) / hS));
  out.tTdbS = degenerate ? tAS : tAS + s * hS;

  const bp = out.bodyPositionM;
  const bv = out.bodyVelocityMPerS;
  for (let i = 0; i < m; i++) {
    const f = FLOATS_PER_MASSIVE_BODY * i;
    const o = 3 * i;
    for (let c = 0; c < 3; c++) {
      const p0 = a[f + c];
      const v0 = a[f + 3 + c];
      if (degenerate) {
        bp[o + c] = p0;
        bv[o + c] = v0;
      } else {
        const p1 = b[f + c];
        const v1 = b[f + 3 + c];
        bp[o + c] = hermiteValue(p0, v0, p1, v1, hS, s);
        bv[o + c] = hermiteDerivative(p0, v0, p1, v1, hS, s);
      }
    }
  }

  const base = FLOATS_PER_MASSIVE_BODY * m;
  const pp = out.particlePositionM;
  const n = 3 * out.particleCount;
  if (degenerate) {
    for (let j = 0; j < n; j++) pp[j] = a[base + j];
  } else {
    for (let j = 0; j < n; j++) {
      const q0 = a[base + j];
      pp[j] = q0 + s * (b[base + j] - q0);
    }
  }
}
