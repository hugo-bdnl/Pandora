/**
 * Two-body Kepler propagation for the FAKE Worker (spec 001 L2: the real Worker is written in parallel).
 * Not physics of record: it only has to produce smooth, self-consistent positions and velocities so the
 * bridge and the renderer can be exercised. Positions are ICRF-aligned (J2000 equatorial axes).
 */

/** Mean obliquity of the ecliptic at J2000, 84381.406 arcsec (IAU 2006), rad. */
export const OBLIQUITY_J2000_RAD = (84381.406 / 3600) * (Math.PI / 180);

/** Astronomical unit, m (IAU 2012 B2, exact). */
export const AU_M = 149_597_870_700;

/** Orbit with its orientation baked into the perifocal axes (J2000 equatorial frame). */
export interface KeplerOrbit {
  readonly aM: number;
  readonly e: number;
  /** Mean anomaly at `tEpochTdbS`, rad. */
  readonly meanAnomalyAtEpochRad: number;
  readonly tEpochTdbS: number;
  /** Mean motion, rad/s. */
  readonly meanMotionRadPerS: number;
  /** Unit vector toward periapsis (x_p axis), equatorial frame. */
  readonly px: number;
  readonly py: number;
  readonly pz: number;
  /** Unit vector 90 degrees ahead in the orbital plane (y_p axis), equatorial frame. */
  readonly qx: number;
  readonly qy: number;
  readonly qz: number;
}

/** Solves Kepler's equation M = E - e sin E for E (Newton, e < 1). */
export function solveKepler(meanAnomalyRad: number, e: number): number {
  const twoPi = 2 * Math.PI;
  let m = meanAnomalyRad % twoPi;
  if (m > Math.PI) m -= twoPi;
  else if (m < -Math.PI) m += twoPi;
  let big = e < 0.8 ? m : Math.PI * Math.sign(m || 1);
  for (let i = 0; i < 12; i++) {
    const f = big - e * Math.sin(big) - m;
    const d = 1 - e * Math.cos(big);
    const step = f / d;
    big -= step;
    if (Math.abs(step) < 1e-14) break;
  }
  return big;
}

/**
 * Builds an orbit from classical elements referred to the J2000 ecliptic (Standish / SBDB convention).
 * Angles in rad. `meanMotionRadPerS` is given by the caller (table rate or sqrt(GM/a^3)).
 */
export function orbitFromEclipticElements(args: {
  readonly aM: number;
  readonly e: number;
  readonly inclinationRad: number;
  readonly ascendingNodeRad: number;
  readonly argPeriapsisRad: number;
  readonly meanAnomalyAtEpochRad: number;
  readonly tEpochTdbS: number;
  readonly meanMotionRadPerS: number;
}): KeplerOrbit {
  const { inclinationRad: i, ascendingNodeRad: node, argPeriapsisRad: w } = args;
  const cO = Math.cos(node);
  const sO = Math.sin(node);
  const cI = Math.cos(i);
  const sI = Math.sin(i);
  const cW = Math.cos(w);
  const sW = Math.sin(w);
  // Perifocal unit vectors in the ecliptic frame: R3(-node) R1(-i) R3(-w).
  const pxE = cO * cW - sO * sW * cI;
  const pyE = sO * cW + cO * sW * cI;
  const pzE = sW * sI;
  const qxE = -cO * sW - sO * cW * cI;
  const qyE = -sO * sW + cO * cW * cI;
  const qzE = cW * sI;
  // Ecliptic -> equatorial: rotation about x by the obliquity.
  const ce = Math.cos(OBLIQUITY_J2000_RAD);
  const se = Math.sin(OBLIQUITY_J2000_RAD);
  return {
    aM: args.aM,
    e: args.e,
    meanAnomalyAtEpochRad: args.meanAnomalyAtEpochRad,
    tEpochTdbS: args.tEpochTdbS,
    meanMotionRadPerS: args.meanMotionRadPerS,
    px: pxE,
    py: ce * pyE - se * pzE,
    pz: se * pyE + ce * pzE,
    qx: qxE,
    qy: ce * qyE - se * qzE,
    qz: se * qyE + ce * qzE,
  };
}

/**
 * Writes position (m) at `out[o..o+2]` and, when `velocityOffset >= 0`, velocity (m/s) at
 * `out[velocityOffset..+2]`. Position is relative to the orbit focus. Allocation free.
 */
export function keplerState(orbit: KeplerOrbit, tTdbS: number, out: Float64Array, o: number, velocityOffset: number): void {
  const { aM, e } = orbit;
  const meanAnomaly = orbit.meanAnomalyAtEpochRad + orbit.meanMotionRadPerS * (tTdbS - orbit.tEpochTdbS);
  const big = solveKepler(meanAnomaly, e);
  const cosE = Math.cos(big);
  const sinE = Math.sin(big);
  const b = aM * Math.sqrt(1 - e * e);
  const xp = aM * (cosE - e);
  const yp = b * sinE;
  out[o] = xp * orbit.px + yp * orbit.qx;
  out[o + 1] = xp * orbit.py + yp * orbit.qy;
  out[o + 2] = xp * orbit.pz + yp * orbit.qz;
  if (velocityOffset >= 0) {
    const eDot = orbit.meanMotionRadPerS / (1 - e * cosE);
    const vxp = -aM * sinE * eDot;
    const vyp = b * cosE * eDot;
    out[velocityOffset] = vxp * orbit.px + vyp * orbit.qx;
    out[velocityOffset + 1] = vxp * orbit.py + vyp * orbit.qy;
    out[velocityOffset + 2] = vxp * orbit.pz + vyp * orbit.qz;
  }
}
