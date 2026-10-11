/**
 * Body orientation from IAU rotation elements (pole right ascension / declination and prime meridian W
 * at J2000, in deg and deg/day), as tabulated in NAIF `pck00011.tpc` (IAU WGCCRE, Archinal et al. 2018),
 * https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc, retrieved 2026-10-11.
 *
 * Pole and W rates per century (precession, libration) are ignored: sub-degree over the prototype span.
 *
 * Three.js sphere frame: +Y is the pole, +X is longitude 0 (u = 0.5 of an equirectangular map) and
 * longitude increases toward -Z. Mapping to ICRF: R_z(alpha + 90) R_x(90 - delta) R_z(W) R_x(+90).
 */
import { Quaternion, Vector3 } from "three";

const DEG = Math.PI / 180;
const SECONDS_PER_DAY = 86_400;

export interface RotationElements {
  readonly poleRaDeg: number;
  readonly poleDecDeg: number;
  /** Prime meridian angle at J2000, deg. */
  readonly w0Deg: number;
  /** Prime meridian rate, deg/day (negative = retrograde). */
  readonly wRateDegPerDay: number;
}

const X_AXIS = new Vector3(1, 0, 0);
const Z_AXIS = new Vector3(0, 0, 1);

const SPHERE_TO_BODY = new Quaternion().setFromAxisAngle(X_AXIS, Math.PI / 2);

/** Unit spin axis in ICRF. */
export function poleDirection(el: RotationElements): [number, number, number] {
  const ra = el.poleRaDeg * DEG;
  const dec = el.poleDecDeg * DEG;
  return [Math.cos(dec) * Math.cos(ra), Math.cos(dec) * Math.sin(ra), Math.sin(dec)];
}

/** Prime meridian angle W (rad, in [0, 2 pi)) at `tTdbS` seconds since J2000 TDB. */
export function primeMeridianRad(el: RotationElements, tTdbS: number): number {
  const days = tTdbS / SECONDS_PER_DAY;
  const wDeg = (el.w0Deg + el.wRateDegPerDay * days) % 360;
  return (wDeg < 0 ? wDeg + 360 : wDeg) * DEG;
}

const qa = new Quaternion();
const qb = new Quaternion();

/**
 * Writes into `out` the rotation taking Three sphere-local coordinates to ICRF, with the prime meridian
 * angle `wRad` (pass 0 for a body-fixed frame without spin, e.g. a ring plane). Not thread safe
 * (module scratch quaternions); allocation free.
 */
export function sphereToIcrf(out: Quaternion, el: RotationElements, wRad: number): Quaternion {
  out.setFromAxisAngle(Z_AXIS, (el.poleRaDeg + 90) * DEG);
  qa.setFromAxisAngle(X_AXIS, (90 - el.poleDecDeg) * DEG);
  out.multiply(qa);
  qb.setFromAxisAngle(Z_AXIS, wRad);
  out.multiply(qb);
  out.multiply(SPHERE_TO_BODY);
  return out;
}

/** IAU rotation elements, NAIF pck00011.tpc. Keys match `body-catalog.ts`. */
export const ROTATION_ELEMENTS: Readonly<Record<string, RotationElements>> = {
  sun: { poleRaDeg: 286.13, poleDecDeg: 63.87, w0Deg: 84.176, wRateDegPerDay: 14.1844 },
  mercury: { poleRaDeg: 281.0103, poleDecDeg: 61.4155, w0Deg: 329.5988, wRateDegPerDay: 6.1385108 },
  venus: { poleRaDeg: 272.76, poleDecDeg: 67.16, w0Deg: 160.2, wRateDegPerDay: -1.4813688 },
  earth: { poleRaDeg: 0, poleDecDeg: 90, w0Deg: 190.147, wRateDegPerDay: 360.9856235 },
  moon: { poleRaDeg: 269.9949, poleDecDeg: 66.5392, w0Deg: 38.3213, wRateDegPerDay: 13.17635815 },
  mars: { poleRaDeg: 317.269202, poleDecDeg: 54.432516, w0Deg: 176.049863, wRateDegPerDay: 350.891982443297 },
  jupiter: { poleRaDeg: 268.056595, poleDecDeg: 64.495303, w0Deg: 284.95, wRateDegPerDay: 870.536 },
  saturn: { poleRaDeg: 40.589, poleDecDeg: 83.537, w0Deg: 38.9, wRateDegPerDay: 810.7939024 },
  uranus: { poleRaDeg: 257.311, poleDecDeg: -15.175, w0Deg: 203.81, wRateDegPerDay: -501.1600928 },
  neptune: { poleRaDeg: 299.36, poleDecDeg: 43.46, w0Deg: 249.978, wRateDegPerDay: 541.1397757 },
  pluto: { poleRaDeg: 132.993, poleDecDeg: -6.163, w0Deg: 302.695, wRateDegPerDay: 56.3625225 },
};
