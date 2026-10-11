/**
 * Serialisable polynomial of one accepted massive integrator step (interface I1/I2).
 *
 * Feeds test-particle Workers in mode C of ADR-0008 (structured-cloneable plain data, buffers may be
 * transferred). Rein & Spiegel 2015 (IAS15) form, with h = (t - t0TdbS) / dtS in [0, 1]:
 *
 *   acceleration(h) = a0 + b0 h + b1 h^2 + ... + b6 h^7
 *   velocity(h)     = v0 + dt h (a0 + h (b0/2 + h (b1/3 + ... + h b6/8)))
 *   position(h)     = x0 + dt h (v0 + dt h (a0/2 + h (b0/6 + h (b1/12 + ... + h b6/72))))
 *
 * Integrators with a lower-order dense output fill the unused `b` entries with zeros.
 * Vectors are interleaved by body: component c of body i is at index 3*i + c.
 */

/** Number of `b` coefficient sets of the step polynomial. */
export const STEP_POLYNOMIAL_B_COUNT = 7;

export interface MassiveStepPolynomial {
  /** Start of the step, s TDB since J2000. */
  readonly t0TdbS: number;
  /** Duration of the step, s (> 0). */
  readonly dtS: number;
  /** Number of massive bodies n. */
  readonly bodyCount: number;
  /** Positions at t0, m, length 3n. */
  readonly positionM: Float64Array;
  /** Velocities at t0, m/s, length 3n. */
  readonly velocityMPerS: Float64Array;
  /** Accelerations at t0, m/s^2, length 3n. */
  readonly accelerationMPerS2: Float64Array;
  /** Coefficients b0..b6 in m/s^2, length 7 * 3n; b_k occupies [k*3n, (k+1)*3n). */
  readonly b: Float64Array;
}
