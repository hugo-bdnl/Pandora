/**
 * Close-encounter test particles for D3/D4 (CA-20, CA-21) and an INDEPENDENT reference integrator that
 * verifies, outside the code under test, that each encounter really has a periapsis < 0.01 au and no impact
 * ("conditions consignees", spec 001 CA-21). Reference = fixed-step RK4 (dt = 300 s), Newtonian, 14 bodies +
 * 1 massless particle; accurate to ~1e-3 relative on the periapsis distance, which is all the check needs.
 */
import type { SceneBody } from "../../../src/contracts/index.ts";
import { AU_M } from "../../../src/sim-core/constants/constants.ts";
import { makeRng } from "./scene.ts";

export const ENCOUNTER_LIMIT_M = 0.01 * AU_M;
const REFERENCE_DT_S = 300;
const REFERENCE_DURATION_S = 90 * 86400;

export interface EncounterSpec {
  readonly targetId: string;
  readonly desiredPeriapsisM: number;
  readonly relativeSpeedMPerS: number;
  /** Unit vector of the relative velocity (particle w.r.t. target). */
  readonly directionUnit: readonly [number, number, number];
  /** Unit vector orthogonal to `directionUnit` (offset direction of the impact parameter). */
  readonly offsetUnit: readonly [number, number, number];
  readonly startDistanceM: number;
}

export interface ParticleState {
  readonly positionM: readonly [number, number, number];
  readonly velocityMPerS: readonly [number, number, number];
}

/** Hyperbolic flyby geometry: impact parameter b giving periapsis rp for speed v at infinity (two-body). */
export function impactParameterM(muTarget: number, relSpeed: number, rpM: number): number {
  const l = muTarget / (relSpeed * relSpeed);
  const q = 1 + rpM / l;
  return l * Math.sqrt(q * q - 1);
}

export function buildEncounterParticle(bodies: readonly SceneBody[], spec: EncounterSpec): ParticleState {
  const target = bodies.find((b) => b.id === spec.targetId);
  if (target === undefined) throw new Error(`unknown target ${spec.targetId}`);
  const b = impactParameterM(target.gmM3PerS2, spec.relativeSpeedMPerS, spec.desiredPeriapsisM);
  const along = Math.sqrt(Math.max(spec.startDistanceM ** 2 - b * b, 0));
  const u = spec.directionUnit;
  const o = spec.offsetUnit;
  return {
    positionM: [
      target.positionM[0] - along * u[0] + b * o[0],
      target.positionM[1] - along * u[1] + b * o[1],
      target.positionM[2] - along * u[2] + b * o[2],
    ],
    velocityMPerS: [
      target.velocityMPerS[0] + spec.relativeSpeedMPerS * u[0],
      target.velocityMPerS[1] + spec.relativeSpeedMPerS * u[1],
      target.velocityMPerS[2] + spec.relativeSpeedMPerS * u[2],
    ],
  };
}

export interface EncounterAnalysis {
  /** Minimum particle-body distance over the reference run, per body (same order as `bodies`), m. */
  readonly minDistanceM: readonly number[];
  /** Time of that minimum, s since the start of the run, per body. */
  readonly timeOfMinS: readonly number[];
}

/** Independent RK4 reference run: particle among the massive bodies, returns the minimum distance to each. */
export function analyseEncounterWithReference(bodies: readonly SceneBody[], particle: ParticleState): EncounterAnalysis {
  const n = bodies.length;
  const gm = bodies.map((b) => b.gmM3PerS2);
  // y = [r(3n), v(3n), rp(3), vp(3)]
  const dim = 6 * n + 6;
  let y = new Float64Array(dim);
  bodies.forEach((b, i) => {
    y.set(b.positionM, 3 * i);
    y.set(b.velocityMPerS, 3 * n + 3 * i);
  });
  y.set(particle.positionM, 6 * n);
  y.set(particle.velocityMPerS, 6 * n + 3);

  const deriv = (s: Float64Array, out: Float64Array): void => {
    out.fill(0);
    for (let i = 0; i < 3 * n; i++) out[i] = s[3 * n + i]!;
    out[6 * n] = s[6 * n + 3]!;
    out[6 * n + 1] = s[6 * n + 4]!;
    out[6 * n + 2] = s[6 * n + 5]!;
    for (let i = 0; i < n; i++) {
      for (let j = i + 1; j < n; j++) {
        const dx = s[3 * j]! - s[3 * i]!;
        const dy = s[3 * j + 1]! - s[3 * i + 1]!;
        const dz = s[3 * j + 2]! - s[3 * i + 2]!;
        const r2 = dx * dx + dy * dy + dz * dz;
        const f = 1 / (r2 * Math.sqrt(r2));
        out[3 * n + 3 * i] += gm[j]! * f * dx;
        out[3 * n + 3 * i + 1] += gm[j]! * f * dy;
        out[3 * n + 3 * i + 2] += gm[j]! * f * dz;
        out[3 * n + 3 * j] -= gm[i]! * f * dx;
        out[3 * n + 3 * j + 1] -= gm[i]! * f * dy;
        out[3 * n + 3 * j + 2] -= gm[i]! * f * dz;
      }
      const dx = s[3 * i]! - s[6 * n]!;
      const dy = s[3 * i + 1]! - s[6 * n + 1]!;
      const dz = s[3 * i + 2]! - s[6 * n + 2]!;
      const r2 = dx * dx + dy * dy + dz * dz;
      const f = (gm[i]! / (r2 * Math.sqrt(r2)));
      out[6 * n + 3] += f * dx;
      out[6 * n + 4] += f * dy;
      out[6 * n + 5] += f * dz;
    }
  };

  const k1 = new Float64Array(dim);
  const k2 = new Float64Array(dim);
  const k3 = new Float64Array(dim);
  const k4 = new Float64Array(dim);
  const tmp = new Float64Array(dim);
  const h = REFERENCE_DT_S;
  const steps = Math.round(REFERENCE_DURATION_S / h);
  const dist = (s: Float64Array, i: number): number => Math.hypot(s[3 * i]! - s[6 * n]!, s[3 * i + 1]! - s[6 * n + 1]!, s[3 * i + 2]! - s[6 * n + 2]!);
  const minD = bodies.map((_, i) => dist(y, i));
  const tMin = bodies.map(() => 0);
  let dPrev2 = bodies.map((_, i) => minD[i]!);
  let dPrev = [...dPrev2];
  for (let step = 1; step <= steps; step++) {
    deriv(y, k1);
    for (let i = 0; i < dim; i++) tmp[i] = y[i]! + 0.5 * h * k1[i]!;
    deriv(tmp, k2);
    for (let i = 0; i < dim; i++) tmp[i] = y[i]! + 0.5 * h * k2[i]!;
    deriv(tmp, k3);
    for (let i = 0; i < dim; i++) tmp[i] = y[i]! + h * k3[i]!;
    deriv(tmp, k4);
    const next = new Float64Array(dim);
    for (let i = 0; i < dim; i++) next[i] = y[i]! + (h / 6) * (k1[i]! + 2 * k2[i]! + 2 * k3[i]! + k4[i]!);
    y = next;
    const dNow = bodies.map((_, i) => dist(y, i));
    for (let i = 0; i < n; i++) {
      // Local minimum between the previous three samples: refine with a parabola through them.
      if (step >= 2 && dPrev[i]! <= dPrev2[i]! && dPrev[i]! <= dNow[i]!) {
        const d0 = dPrev2[i]!;
        const d1 = dPrev[i]!;
        const d2 = dNow[i]!;
        const denom = d0 - 2 * d1 + d2;
        const shift = denom === 0 ? 0 : (0.5 * (d0 - d2)) / denom;
        const dMin = d1 - 0.25 * (d0 - d2) * shift;
        if (dMin < minD[i]!) {
          minD[i] = dMin;
          tMin[i] = (step - 1 + shift) * h;
        }
      }
    }
    dPrev2 = dPrev;
    dPrev = dNow;
  }
  return { minDistanceM: minD, timeOfMinS: tMin };
}

export interface VerifiedEncounter {
  readonly spec: EncounterSpec;
  readonly particle: ParticleState;
  readonly targetIndex: number;
  /** Independently measured periapsis distance to the target, m. */
  readonly periapsisM: number;
  /** Time of that periapsis, s after the scene epoch. */
  readonly periapsisAfterEpochS: number;
  /** Seed draw index that produced a valid geometry (recorded: "conditions consignees"). */
  readonly draw: number;
}

function unitVector(rng: () => number): [number, number, number] {
  const z = 2 * rng() - 1;
  const phi = 2 * Math.PI * rng();
  const r = Math.sqrt(1 - z * z);
  return [r * Math.cos(phi), r * Math.sin(phi), z];
}

function orthogonalUnit(u: readonly [number, number, number], rng: () => number): [number, number, number] {
  const w = unitVector(rng);
  const dot = w[0] * u[0] + w[1] * u[1] + w[2] * u[2];
  const p: [number, number, number] = [w[0] - dot * u[0], w[1] - dot * u[1], w[2] - dot * u[2]];
  const norm = Math.hypot(p[0], p[1], p[2]);
  return [p[0] / norm, p[1] / norm, p[2] / norm];
}

export interface EncounterRequest {
  readonly targetId: string;
  readonly desiredPeriapsisAu: number;
  readonly relativeSpeedMPerS: number;
  /** Initial distance to the target, au. Default: max(0.03 au, 5 b). Must allow the approach within the 90 d of the reference run. */
  readonly startDistanceAu?: number;
}

/**
 * Draws directions with a seeded generator until the independent reference run confirms
 * 1.5 x R_target < periapsis < 0.01 au for the target (no impact, genuine close encounter) and that the
 * particle does not strike any other body. Deterministic: same bodies and seed give the same encounter.
 */
export function makeVerifiedEncounter(bodies: readonly SceneBody[], req: EncounterRequest, seed: number): VerifiedEncounter {
  const rng = makeRng(seed);
  const targetIndex = bodies.findIndex((b) => b.id === req.targetId);
  if (targetIndex < 0) throw new Error(`unknown target ${req.targetId}`);
  const target = bodies[targetIndex]!;
  for (let draw = 0; draw < 25; draw++) {
    const directionUnit = unitVector(rng);
    const offsetUnit = orthogonalUnit(directionUnit, rng);
    const desiredPeriapsisM = req.desiredPeriapsisAu * AU_M;
    const b = impactParameterM(target.gmM3PerS2, req.relativeSpeedMPerS, desiredPeriapsisM);
    const spec: EncounterSpec = {
      targetId: req.targetId,
      desiredPeriapsisM,
      relativeSpeedMPerS: req.relativeSpeedMPerS,
      directionUnit,
      offsetUnit,
      startDistanceM: req.startDistanceAu !== undefined ? req.startDistanceAu * AU_M : Math.max(0.03 * AU_M, 5 * b),
    };
    const particle = buildEncounterParticle(bodies, spec);
    const analysis = analyseEncounterWithReference(bodies, particle);
    const rp = analysis.minDistanceM[targetIndex]!;
    const nearestOther = Math.min(...bodies.map((o, i) => (i === targetIndex ? Infinity : analysis.minDistanceM[i]! - o.radiusM)));
    const ok = rp < ENCOUNTER_LIMIT_M && rp > 1.5 * target.radiusM && nearestOther > 0;
    if (ok) return { spec, particle, targetIndex, periapsisM: rp, periapsisAfterEpochS: analysis.timeOfMinS[targetIndex]!, draw };
  }
  throw new Error(`could not build a valid encounter with ${req.targetId} (seed ${seed})`);
}
