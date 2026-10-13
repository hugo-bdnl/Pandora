/**
 * Population of the 100 test particles of CA-21 (masses-tests-pas-decouples.md section 7, spec 001 section 11.2):
 *   - 90 particles WITHOUT close encounter (no approach below 0.01 au of any massive body over 100 yr), of which
 *       10 "Mars crossers"   (osculating perihelion q < 1.67 au at T0),
 *       10 "near Mars"       (the 10 lowest-q particles of r1, q just above 1.67 au),
 *       10 "Kuiper"          (r1 particles 8000..9999),
 *       60 "main belt"       (r1 particles 0..7999);
 *   - 10 particles WITH a close encounter (verified by the independent RK4 of helpers/encounter.ts), of which 4 with
 *     Mars and 6 with Ceres / Pallas / Vesta, each with a natural step >= 16 d at the start of the approach.
 *
 * DEVIATION FROM THE TEXT OF SECTION 7, recorded (open question for the astrophysicist): section 7 asks for >= 10 of the
 * 90 "tirees de r1" to cross the orbit of Mars (q < 1.67 au). The shipped scene r1 has NO such particle (main belt:
 * a in [2.1 ; 3.3] au, e <= 0.2, hence q >= 1.68 au). The 10 Mars crossers are therefore generated test-side
 * (seeded, a in [2.2 ; 2.8] au, q in [1.30 ; 1.65] au); the 10 lowest-q particles of r1 are added as the closest real
 * ones. Likewise Earth/Venus encounters cannot have a natural step >= 16 d (circular-orbit estimate 10 d at 1 au), so
 * the encounters use Mars and the three asteroids.
 *
 * Selection of the 90 uses a screening run (global IAS15, mode A, dense output sampled 8 times per step, 100 yr) of a
 * candidate pool larger than needed; a candidate is kept if it never comes closer than 0.03 au (3 x the 0.01 au limit,
 * absorbing the sampling gap of ~0.0035 au at 30 km/s) to any massive body.
 */
import type { SceneBody, SceneDescription, SceneParticles } from "../../../src/contracts/index.ts";
import { AU_M, GM_SUN_M3_PER_S2 } from "../../../src/sim-core/constants/constants.ts";
import { keplerState, rotationFromAngles } from "./kepler.ts";
import { makeRng, PARTICLE_GM_M3_PER_S2 } from "./scene.ts";

export type PopulationClass = "mars-crosser" | "near-mars" | "kuiper" | "main-belt" | "encounter";

export interface OsculatingElements {
  readonly aAu: number;
  readonly e: number;
  readonly qAu: number;
  readonly rHelioAu: number;
}

export interface Candidate {
  readonly cls: PopulationClass;
  /** Index in the scene r1 particle arrays, or -1 for a test-generated particle. */
  readonly r1Index: number;
  readonly positionM: readonly [number, number, number];
  readonly velocityMPerS: readonly [number, number, number];
  readonly elements: OsculatingElements;
}

/** Heliocentric osculating elements of a barycentric state (mu = GM of the Sun, particle without mass). */
export function osculatingElements(sun: SceneBody, positionM: ArrayLike<number>, velocityMPerS: ArrayLike<number>): OsculatingElements {
  const r = [0, 1, 2].map((k) => positionM[k]! - sun.positionM[k]!);
  const v = [0, 1, 2].map((k) => velocityMPerS[k]! - sun.velocityMPerS[k]!);
  const rn = Math.hypot(r[0]!, r[1]!, r[2]!);
  const v2 = v[0]! ** 2 + v[1]! ** 2 + v[2]! ** 2;
  const a = 1 / (2 / rn - v2 / GM_SUN_M3_PER_S2);
  const h = [r[1]! * v[2]! - r[2]! * v[1]!, r[2]! * v[0]! - r[0]! * v[2]!, r[0]! * v[1]! - r[1]! * v[0]!];
  const p = (h[0]! ** 2 + h[1]! ** 2 + h[2]! ** 2) / GM_SUN_M3_PER_S2;
  const e = Math.sqrt(Math.max(0, 1 - p / a));
  return { aAu: a / AU_M, e, qAu: (a * (1 - e)) / AU_M, rHelioAu: rn / AU_M };
}

/**
 * PRS23 natural step of a circular orbit, days: dt = (7! eps)^(1/7) / n = 0.175 sqrt(r^3 / mu) (masses-tests-pas-decouples.md
 * section 1). Used as an estimate of the natural step of a particle at heliocentric distance r.
 */
export function naturalStepDaysAt(rHelioAu: number, eps = 1e-9): number {
  const r = rHelioAu * AU_M;
  return (Math.pow(5040 * eps, 1 / 7) * Math.sqrt((r * r * r) / GM_SUN_M3_PER_S2)) / 86400;
}

function at(scene: SceneDescription, i: number): Pick<Candidate, "positionM" | "velocityMPerS"> {
  const p = scene.particles;
  return {
    positionM: [p.positionM[3 * i]!, p.positionM[3 * i + 1]!, p.positionM[3 * i + 2]!],
    velocityMPerS: [p.velocityMPerS[3 * i]!, p.velocityMPerS[3 * i + 1]!, p.velocityMPerS[3 * i + 2]!],
  };
}

function fromR1(scene: SceneDescription, sun: SceneBody, cls: PopulationClass, i: number): Candidate {
  const s = at(scene, i);
  return { cls, r1Index: i, ...s, elements: osculatingElements(sun, s.positionM, s.velocityMPerS) };
}

/** Seeded sample without replacement of `count` values of `pool`. */
function sample(pool: readonly number[], count: number, rng: () => number): number[] {
  const copy = [...pool];
  const out: number[] = [];
  for (let n = 0; n < count && copy.length > 0; n++) out.push(copy.splice(Math.floor(rng() * copy.length), 1)[0]!);
  return out;
}

/** Test-generated Mars crossers: heliocentric Keplerian states around the Sun body (osculating q < 1.67 au). */
function marsCrossers(sun: SceneBody, count: number, rng: () => number): Candidate[] {
  const out: Candidate[] = [];
  for (let n = 0; n < count; n++) {
    const a = (2.2 + 0.6 * rng()) * AU_M;
    const q = (1.3 + 0.35 * rng()) * AU_M;
    const e = 1 - q / a;
    const inc = ((10 * Math.PI) / 180) * rng();
    const raan = 2 * Math.PI * rng();
    const argPeri = 2 * Math.PI * rng();
    const m0 = 2 * Math.PI * rng();
    const st = keplerState({ mu: GM_SUN_M3_PER_S2, a, e, meanAnomalyAtEpochRad: m0, rotation: rotationFromAngles(raan, inc, argPeri) }, 0);
    const positionM: [number, number, number] = [sun.positionM[0] + st.position[0], sun.positionM[1] + st.position[1], sun.positionM[2] + st.position[2]];
    const velocityMPerS: [number, number, number] = [sun.velocityMPerS[0] + st.velocity[0], sun.velocityMPerS[1] + st.velocity[1], sun.velocityMPerS[2] + st.velocity[2]];
    out.push({ cls: "mars-crosser", r1Index: -1, positionM, velocityMPerS, elements: osculatingElements(sun, positionM, velocityMPerS) });
  }
  return out;
}

export const POPULATION_SEED = 2101;
/** Required number of kept particles per class (sums to 90) and candidates drawn per class (screening pool). */
export const NO_ENCOUNTER_PLAN: Readonly<Record<Exclude<PopulationClass, "encounter">, { readonly keep: number; readonly pool: number }>> = {
  "mars-crosser": { keep: 10, pool: 30 },
  "near-mars": { keep: 10, pool: 25 },
  kuiper: { keep: 10, pool: 20 },
  "main-belt": { keep: 60, pool: 90 },
};

/** Candidate pool of the 90 no-encounter particles, in a fixed order (class by class). Deterministic from `POPULATION_SEED`. */
export function candidatePool(r1: SceneDescription): Candidate[] {
  const sun = r1.bodies[r1.primaryIndex]!;
  const rng = makeRng(POPULATION_SEED);
  const beltIdx = Array.from({ length: 8000 }, (_, i) => i);
  const kuiperIdx = Array.from({ length: r1.particles.count - 8000 }, (_, i) => 8000 + i);
  const byQ = beltIdx.map((i) => ({ i, q: osculatingElements(sun, at(r1, i).positionM, at(r1, i).velocityMPerS).qAu })).sort((x, y) => x.q - y.q);
  const nearMars = byQ.slice(0, NO_ENCOUNTER_PLAN["near-mars"].pool).map((x) => x.i);
  const nearSet = new Set(nearMars);
  const mainBelt = sample(beltIdx.filter((i) => !nearSet.has(i)), NO_ENCOUNTER_PLAN["main-belt"].pool, rng);
  const kuiper = sample(kuiperIdx, NO_ENCOUNTER_PLAN.kuiper.pool, rng);
  return [
    ...marsCrossers(sun, NO_ENCOUNTER_PLAN["mars-crosser"].pool, rng),
    ...nearMars.map((i) => fromR1(r1, sun, "near-mars", i)),
    ...kuiper.map((i) => fromR1(r1, sun, "kuiper", i)),
    ...mainBelt.map((i) => fromR1(r1, sun, "main-belt", i)),
  ];
}

/** Columnar scene particles of candidates (all with the test GM). */
export function toSceneParticles(items: readonly { readonly positionM: readonly number[]; readonly velocityMPerS: readonly number[] }[]): SceneParticles {
  return {
    count: items.length,
    positionM: items.flatMap((c) => [...c.positionM]),
    velocityMPerS: items.flatMap((c) => [...c.velocityMPerS]),
    gmM3PerS2: items.map(() => PARTICLE_GM_M3_PER_S2),
  };
}

/** Keeps, class by class, the first `keep` candidates whose minimum distance to every massive body is >= `minDistanceM`. */
export function selectNoEncounter(pool: readonly Candidate[], minDistanceM: readonly number[], limitM: number): { kept: Candidate[]; keptPoolIndex: number[]; rejected: number } {
  const kept: Candidate[] = [];
  const keptPoolIndex: number[] = [];
  let rejected = 0;
  for (const cls of Object.keys(NO_ENCOUNTER_PLAN) as (keyof typeof NO_ENCOUNTER_PLAN)[]) {
    let n = 0;
    pool.forEach((c, i) => {
      if (c.cls !== cls) return;
      if (minDistanceM[i]! < limitM) {
        rejected++;
        return;
      }
      if (n < NO_ENCOUNTER_PLAN[cls].keep) {
        kept.push(c);
        keptPoolIndex.push(i);
        n++;
      }
    });
  }
  return { kept, keptPoolIndex, rejected };
}
