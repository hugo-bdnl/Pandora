/**
 * Independent analytic two-body reference (Kepler equation), used for CA-10..12. Written from
 * the textbook formulas, not from the simulator. mu = GM in m^3/s^2.
 */
export type Vec3 = readonly [number, number, number];

/** Solves E - e sin E = M by Newton iteration, stop at |dE| < 1e-15 (docs/physics/validation.md). */
export function solveKeplerEquation(meanAnomalyRad: number, e: number): number {
  const twoPi = 2 * Math.PI;
  let m = meanAnomalyRad % twoPi;
  if (m < 0) m += twoPi;
  let ecc = e < 0.8 ? m : Math.PI;
  for (let it = 0; it < 100; it++) {
    const d = (ecc - e * Math.sin(ecc) - m) / (1 - e * Math.cos(ecc));
    ecc -= d;
    if (Math.abs(d) < 1e-15) return ecc;
  }
  throw new Error("Kepler equation did not converge");
}

export interface KeplerOrbit {
  readonly mu: number;
  readonly a: number;
  readonly e: number;
  /** Mean anomaly at t = 0 of the orbit clock, rad. */
  readonly meanAnomalyAtEpochRad: number;
  /** Rotation perifocal -> inertial, row-major 3x3. */
  readonly rotation: readonly number[];
}

/** Rotation Rz(raan) Rx(inc) Rz(argPeri), row-major. */
export function rotationFromAngles(raanRad: number, incRad: number, argPeriRad: number): number[] {
  const cO = Math.cos(raanRad);
  const sO = Math.sin(raanRad);
  const ci = Math.cos(incRad);
  const si = Math.sin(incRad);
  const cw = Math.cos(argPeriRad);
  const sw = Math.sin(argPeriRad);
  return [
    cO * cw - sO * sw * ci, -cO * sw - sO * cw * ci, sO * si,
    sO * cw + cO * sw * ci, -sO * sw + cO * cw * ci, -cO * si,
    sw * si, cw * si, ci,
  ];
}

function rotate(m: readonly number[], v: Vec3): [number, number, number] {
  return [
    m[0]! * v[0] + m[1]! * v[1] + m[2]! * v[2],
    m[3]! * v[0] + m[4]! * v[1] + m[5]! * v[2],
    m[6]! * v[0] + m[7]! * v[1] + m[8]! * v[2],
  ];
}

export function orbitalPeriodS(mu: number, a: number): number {
  return 2 * Math.PI * Math.sqrt((a * a * a) / mu);
}

/** Position and velocity (inertial, relative to the primary) at time `tS` since the orbit epoch. */
export function keplerState(orbit: KeplerOrbit, tS: number): { position: [number, number, number]; velocity: [number, number, number] } {
  const { mu, a, e } = orbit;
  const period = orbitalPeriodS(mu, a);
  // Reduce the phase modulo one period before converting to an angle (keeps ~1e-16 absolute phase accuracy).
  const cycles = tS / period;
  const phase = cycles - Math.floor(cycles);
  const m = orbit.meanAnomalyAtEpochRad + 2 * Math.PI * phase;
  const ecc = solveKeplerEquation(m, e);
  const cosE = Math.cos(ecc);
  const sinE = Math.sin(ecc);
  const b = a * Math.sqrt(1 - e * e);
  const n = Math.sqrt(mu / (a * a * a));
  const edot = n / (1 - e * cosE);
  const pPeri: Vec3 = [a * (cosE - e), b * sinE, 0];
  const vPeri: Vec3 = [-a * sinE * edot, b * cosE * edot, 0];
  return { position: rotate(orbit.rotation, pPeri), velocity: rotate(orbit.rotation, vPeri) };
}

/** Euclidean distance between two triples stored in flat arrays. */
export function distance3(a: ArrayLike<number>, b: ArrayLike<number>, offsetA = 0, offsetB = 0): number {
  const dx = a[offsetA]! - b[offsetB]!;
  const dy = a[offsetA + 1]! - b[offsetB + 1]!;
  const dz = a[offsetA + 2]! - b[offsetB + 2]!;
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

/**
 * Inertial state at the epoch (t = 0) of the orbit, relative to the primary. Periapsis start when
 * `meanAnomalyAtEpochRad` = 0, apoapsis start when pi.
 */
export function initialKeplerState(orbit: KeplerOrbit): { position: [number, number, number]; velocity: [number, number, number] } {
  return keplerState(orbit, 0);
}
