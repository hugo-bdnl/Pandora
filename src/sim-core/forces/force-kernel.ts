/**
 * Force kernel: Newtonian N-body accelerations and the solar 1PN correction.
 *
 * Authority: docs/physics/modele-dynamique.md (equations, pair order, 1PN term, reaction on the Sun).
 *
 * Conventions
 * - SI, float64. Positions in m (positionM), velocities in m/s (velocityMPerS), GM in m^3/s^2
 *   (gmM3PerS2), accelerations in m/s^2. Vectors are interleaved [x0, y0, z0, x1, y1, z1, ...].
 * - `n` / `count` arguments allow oversized buffers; only the first `n` bodies are read or written.
 * - No softening (modele-dynamique.md): coincident bodies give Infinity/NaN; collisions are the
 *   caller's responsibility.
 * - Determinism: fixed loop order (index ascending, pairs i < j), only + - * / and Math.sqrt,
 *   no reductions in other orders.
 *
 * Hot-loop mutation (rule 5): every function writes into the caller-provided `acceleration*Out`
 * array in place to avoid allocation per force evaluation. Inputs are never modified.
 *
 * "Interaction" = one evaluated pair (one 1/|d|^3). Massive bodies: n(n-1)/2 per evaluation
 * (each pair updates both bodies). Test particles: particleCount x massiveCount.
 */
import {
  PN_COEFF_MU_OVER_R,
  PN_COEFF_RDOTV,
  PN_COEFF_V2,
  SPEED_OF_LIGHT_M_PER_S,
} from "../constants/constants.ts";

const INV_C2_S2_PER_M2 = 1 / (SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S);

/**
 * Newtonian accelerations of massive bodies, direct O(n^2) sum over pairs i < j:
 * d = r_j - r_i, s = 1/|d|^3, a_i += mu_j s d, a_j -= mu_i s d.
 * `accelerationOut` is zeroed then filled (first 3n entries).
 */
export function computeMassiveNewtonAccelerations(
  positionM: Float64Array,
  gmM3PerS2: Float64Array,
  n: number,
  accelerationOut: Float64Array,
): void {
  accelerationOut.fill(0, 0, 3 * n);
  for (let i = 0; i < n; i++) {
    const i3 = 3 * i;
    const xi = positionM[i3]!;
    const yi = positionM[i3 + 1]!;
    const zi = positionM[i3 + 2]!;
    const gi = gmM3PerS2[i]!;
    let ax = accelerationOut[i3]!;
    let ay = accelerationOut[i3 + 1]!;
    let az = accelerationOut[i3 + 2]!;
    for (let j = i + 1; j < n; j++) {
      const j3 = 3 * j;
      const dx = positionM[j3]! - xi;
      const dy = positionM[j3 + 1]! - yi;
      const dz = positionM[j3 + 2]! - zi;
      const r2 = dx * dx + dy * dy + dz * dz;
      const s = 1 / (r2 * Math.sqrt(r2));
      const fj = gmM3PerS2[j]! * s;
      ax += fj * dx;
      ay += fj * dy;
      az += fj * dz;
      const fi = gi * s;
      accelerationOut[j3] = accelerationOut[j3]! - fi * dx;
      accelerationOut[j3 + 1] = accelerationOut[j3 + 1]! - fi * dy;
      accelerationOut[j3 + 2] = accelerationOut[j3 + 2]! - fi * dz;
    }
    accelerationOut[i3] = ax;
    accelerationOut[i3 + 1] = ay;
    accelerationOut[i3 + 2] = az;
  }
}

/**
 * Newtonian accelerations of test particles under the massive bodies (no back-reaction,
 * no particle-particle interaction): a_k = sum_j mu_j (r_j - r_k) / |r_j - r_k|^3, j ascending.
 * `accelerationOut` is overwritten (first 3 x particleCount entries).
 */
export function computeParticleNewtonAccelerations(
  particlePositionM: Float64Array,
  particleCount: number,
  massivePositionM: Float64Array,
  massiveGmM3PerS2: Float64Array,
  massiveCount: number,
  accelerationOut: Float64Array,
): void {
  for (let k = 0; k < particleCount; k++) {
    const k3 = 3 * k;
    const xk = particlePositionM[k3]!;
    const yk = particlePositionM[k3 + 1]!;
    const zk = particlePositionM[k3 + 2]!;
    let ax = 0;
    let ay = 0;
    let az = 0;
    for (let j = 0; j < massiveCount; j++) {
      const j3 = 3 * j;
      const dx = massivePositionM[j3]! - xk;
      const dy = massivePositionM[j3 + 1]! - yk;
      const dz = massivePositionM[j3 + 2]! - zk;
      const r2 = dx * dx + dy * dy + dz * dz;
      const f = massiveGmM3PerS2[j]! / (r2 * Math.sqrt(r2));
      ax += f * dx;
      ay += f * dy;
      az += f * dz;
    }
    accelerationOut[k3] = ax;
    accelerationOut[k3 + 1] = ay;
    accelerationOut[k3 + 2] = az;
  }
}

/**
 * 1PN Schwarzschild term of the primary (Sun), IERS TN36 eq. 10.12, beta = gamma = 1:
 *   da = mu / (c^2 r^3) * [ (2(beta+gamma) mu / r - gamma v^2) r + 2(1+gamma) (r.v) v ],  r, v heliocentric
 * (coefficients 4, 1, 4 for beta = gamma = 1, derived in constants.ts).
 * Writes the three components into `out3`; returns nothing. Shared by massive and particle paths.
 */
function solarPostNewtonian(
  rx: number,
  ry: number,
  rz: number,
  vx: number,
  vy: number,
  vz: number,
  gmPrimaryM3PerS2: number,
  out3: Float64Array,
): void {
  const r2 = rx * rx + ry * ry + rz * rz;
  const r = Math.sqrt(r2);
  const v2 = vx * vx + vy * vy + vz * vz;
  const rv = rx * vx + ry * vy + rz * vz;
  const k = (gmPrimaryM3PerS2 * INV_C2_S2_PER_M2) / (r2 * r);
  const radial = (PN_COEFF_MU_OVER_R * gmPrimaryM3PerS2) / r - PN_COEFF_V2 * v2;
  out3[0] = k * (radial * rx + PN_COEFF_RDOTV * rv * vx);
  out3[1] = k * (radial * ry + PN_COEFF_RDOTV * rv * vy);
  out3[2] = k * (radial * rz + PN_COEFF_RDOTV * rv * vz);
}

/** Scratch for the 1PN term (module-private, single-threaded hot loop; each Worker has its own module instance). */
const scratch3 = new Float64Array(3);

/**
 * Adds the solar 1PN term to every massive body except the primary, and the reaction on the
 * primary: a_primary -= sum_i (mu_i / mu_primary) da_i (conserves sum mu_i v_i; modele-dynamique.md).
 * `primaryIndex < 0` (Sun removed) is a no-op. `accelerationInOut` is accumulated into.
 */
export function addSolarPostNewtonianToMassive(
  positionM: Float64Array,
  velocityMPerS: Float64Array,
  gmM3PerS2: Float64Array,
  n: number,
  primaryIndex: number,
  accelerationInOut: Float64Array,
): void {
  if (primaryIndex < 0) return;
  const p3 = 3 * primaryIndex;
  const gmPrimary = gmM3PerS2[primaryIndex]!;
  const px = positionM[p3]!;
  const py = positionM[p3 + 1]!;
  const pz = positionM[p3 + 2]!;
  const pvx = velocityMPerS[p3]!;
  const pvy = velocityMPerS[p3 + 1]!;
  const pvz = velocityMPerS[p3 + 2]!;
  let rax = 0;
  let ray = 0;
  let raz = 0;
  for (let i = 0; i < n; i++) {
    if (i === primaryIndex) continue;
    const i3 = 3 * i;
    solarPostNewtonian(
      positionM[i3]! - px,
      positionM[i3 + 1]! - py,
      positionM[i3 + 2]! - pz,
      velocityMPerS[i3]! - pvx,
      velocityMPerS[i3 + 1]! - pvy,
      velocityMPerS[i3 + 2]! - pvz,
      gmPrimary,
      scratch3,
    );
    accelerationInOut[i3] = accelerationInOut[i3]! + scratch3[0]!;
    accelerationInOut[i3 + 1] = accelerationInOut[i3 + 1]! + scratch3[1]!;
    accelerationInOut[i3 + 2] = accelerationInOut[i3 + 2]! + scratch3[2]!;
    const ratio = gmM3PerS2[i]! / gmPrimary;
    rax += ratio * scratch3[0]!;
    ray += ratio * scratch3[1]!;
    raz += ratio * scratch3[2]!;
  }
  accelerationInOut[p3] = accelerationInOut[p3]! - rax;
  accelerationInOut[p3 + 1] = accelerationInOut[p3 + 1]! - ray;
  accelerationInOut[p3 + 2] = accelerationInOut[p3 + 2]! - raz;
}

/**
 * Adds the solar 1PN term to test particles (heliocentric r, v from the massive state; primary GM read
 * from `massiveGmM3PerS2[primaryIndex]`), no reaction.
 * `primaryIndex < 0` is a no-op. `accelerationInOut` is accumulated into.
 */
export function addSolarPostNewtonianToParticles(
  particlePositionM: Float64Array,
  particleVelocityMPerS: Float64Array,
  particleCount: number,
  massivePositionM: Float64Array,
  massiveVelocityMPerS: Float64Array,
  massiveGmM3PerS2: Float64Array,
  primaryIndex: number,
  accelerationInOut: Float64Array,
): void {
  if (primaryIndex < 0) return;
  const gmPrimaryM3PerS2 = massiveGmM3PerS2[primaryIndex]!;
  const p3 = 3 * primaryIndex;
  const px = massivePositionM[p3]!;
  const py = massivePositionM[p3 + 1]!;
  const pz = massivePositionM[p3 + 2]!;
  const pvx = massiveVelocityMPerS[p3]!;
  const pvy = massiveVelocityMPerS[p3 + 1]!;
  const pvz = massiveVelocityMPerS[p3 + 2]!;
  for (let k = 0; k < particleCount; k++) {
    const k3 = 3 * k;
    solarPostNewtonian(
      particlePositionM[k3]! - px,
      particlePositionM[k3 + 1]! - py,
      particlePositionM[k3 + 2]! - pz,
      particleVelocityMPerS[k3]! - pvx,
      particleVelocityMPerS[k3 + 1]! - pvy,
      particleVelocityMPerS[k3 + 2]! - pvz,
      gmPrimaryM3PerS2,
      scratch3,
    );
    accelerationInOut[k3] = accelerationInOut[k3]! + scratch3[0]!;
    accelerationInOut[k3 + 1] = accelerationInOut[k3 + 1]! + scratch3[1]!;
    accelerationInOut[k3 + 2] = accelerationInOut[k3 + 2]! + scratch3[2]!;
  }
}
