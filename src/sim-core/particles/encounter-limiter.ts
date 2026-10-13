/**
 * Generalised encounter limiter of the test-particle sub-steps (docs/physics/masses-tests-pas-decouples.md
 * section 2.5; mandatory since sub-steps reach 32 d and a flyby shorter than the node spacing escapes both the
 * 8 force evaluations and the PRS23 criterion). Pure functions on numbers and arrays.
 *
 * Rule, at the start of each sub-step, for every massive body j other than the primary:
 *  1. j is a candidate if the heliocentric osculating shells overlap:
 *     [q_p - m_j, Q_p + m_j] meets [q_j, Q_j], with m_j = 3 R_H,j + 0.01 au and R_H,j = a_j (mu_j / 3 mu_sun)^(1/3)
 *     (classical Hill formula; the primary source was not re-read: NOT VERIFIED, as in the physics document);
 *  2. for a candidate, dt <= eta (|d_j| - R_j) / |v_rel,j|, eta = 0.5.
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { ENCOUNTER_ETA, ENCOUNTER_HILL_MULTIPLE, ENCOUNTER_MARGIN_M } from "../constants/constants.ts";

/**
 * A test particle is at or inside the surface of a massive body (limit 0). Impacts are outside the prototype
 * (spec 001 section 11): the step limiter would otherwise shrink the step to the deepest level for ever.
 */
export class ParticleInsideBodyError extends Error {
  readonly particleIndex: number;
  readonly bodyIndex: number;
  readonly tTdbS: number;
  constructor(particleIndex: number, bodyIndex: number, tTdbS: number) {
    super(`test particle ${particleIndex} is at or inside the surface of massive body ${bodyIndex} at t=${tTdbS} s TDB (impacts are out of scope)`);
    this.name = "ParticleInsideBodyError";
    this.particleIndex = particleIndex;
    this.bodyIndex = bodyIndex;
    this.tTdbS = tTdbS;
  }
}

/**
 * Perihelion q and aphelion Q (m) of the osculating conic of the relative state (r, v) around a body of
 * gravitational parameter `muM3PerS2`: `out[0] = q`, `out[1] = Q` (Infinity if the orbit is not bound).
 * q = h^2 / (mu (1 + e)), Q = h^2 / (mu (1 - e)) with the eccentricity from the energy: no loss of precision for a
 * near-circular orbit and valid for any conic.
 */
export function osculatingShell(
  muM3PerS2: number,
  rx: number,
  ry: number,
  rz: number,
  vx: number,
  vy: number,
  vz: number,
  out: Float64Array,
): void {
  const r = Math.sqrt(rx * rx + ry * ry + rz * rz);
  const hx = ry * vz - rz * vy;
  const hy = rz * vx - rx * vz;
  const hz = rx * vy - ry * vx;
  const h2 = hx * hx + hy * hy + hz * hz;
  const energy = 0.5 * (vx * vx + vy * vy + vz * vz) - muM3PerS2 / r;
  const e = Math.sqrt(Math.max(0, 1 + (2 * energy * h2) / (muM3PerS2 * muM3PerS2)));
  out[0] = h2 / (muM3PerS2 * (1 + e));
  out[1] = e < 1 && energy < 0 ? h2 / (muM3PerS2 * (1 - e)) : Number.POSITIVE_INFINITY;
}

/** True if [qP - margin, QP + margin] and [qJ, QJ] have a point in common. */
export function shellsOverlap(qP: number, QP: number, qJ: number, QJ: number, marginM: number): boolean {
  return qP - marginM <= QJ && QP + marginM >= qJ;
}

/** Step limit `eta (d - R) / v` in s; 0 at or below the surface, Infinity for a zero relative speed. */
export function encounterStepLimitS(distanceM: number, radiusM: number, relativeSpeedMPerS: number, eta: number = ENCOUNTER_ETA): number {
  const gap = distanceM - radiusM;
  if (!(gap > 0)) return 0;
  if (!(relativeSpeedMPerS > 0)) return Number.POSITIVE_INFINITY;
  return (eta * gap) / relativeSpeedMPerS;
}

/**
 * Shells of the massive bodies from the state at the start of a step polynomial: 3 per body,
 * `out[3j] = q_j`, `out[3j+1] = Q_j`, `out[3j+2] = m_j` (margin, m). The primary and the massless bodies get
 * (+Infinity, -Infinity, 0): they are never candidates. Body j orbits the primary with mu = mu_p + mu_j
 * (schema 2.5). No-op marking everything as non-candidate when `primaryIndex` is -1 (no Sun).
 */
export function computeBodyShells(poly: MassiveStepPolynomial, gmM3PerS2: Float64Array, primaryIndex: number, out: Float64Array): void {
  const n = poly.bodyCount;
  const shell = new Float64Array(2);
  for (let j = 0; j < n; j++) {
    out[3 * j] = Number.POSITIVE_INFINITY;
    out[3 * j + 1] = Number.NEGATIVE_INFINITY;
    out[3 * j + 2] = 0;
    if (primaryIndex < 0 || j === primaryIndex || !(gmM3PerS2[j]! > 0)) continue;
    const p = 3 * primaryIndex;
    const i = 3 * j;
    const mu = gmM3PerS2[primaryIndex]! + gmM3PerS2[j]!;
    osculatingShell(
      mu,
      poly.positionM[i]! - poly.positionM[p]!,
      poly.positionM[i + 1]! - poly.positionM[p + 1]!,
      poly.positionM[i + 2]! - poly.positionM[p + 2]!,
      poly.velocityMPerS[i]! - poly.velocityMPerS[p]!,
      poly.velocityMPerS[i + 1]! - poly.velocityMPerS[p + 1]!,
      poly.velocityMPerS[i + 2]! - poly.velocityMPerS[p + 2]!,
      shell,
    );
    const q = shell[0]!;
    const Q = shell[1]!;
    const a = Number.isFinite(Q) ? 0.5 * (q + Q) : q;
    const hill = a * Math.cbrt(gmM3PerS2[j]! / (3 * gmM3PerS2[primaryIndex]!));
    out[3 * j] = q;
    out[3 * j + 1] = Q;
    out[3 * j + 2] = ENCOUNTER_HILL_MULTIPLE * hill + ENCOUNTER_MARGIN_M;
  }
}
