/**
 * CA-21 / D4 (ADR-0008): 100 test particles, 10 of them in a close encounter (periapsis < 0.01 au of a massive body,
 * no impact, verified by an independent RK4 reference), 100 years. Position difference between separate propagation
 * (B, and C with k = 3) and the global IAS15 (A, test reference only):
 *   - particles WITHOUT encounter: <= TOL-35 (1 km) at T0 + 100 yr;
 *   - particles WITH encounter: <= TOL-35b (1e-6 x periapsis distance + 1 km) at 1 year after the periapsis.
 * Conditions recorded in the results file: seeds, targets, periapsis distances and dates, excluded particles.
 *
 * "Without encounter" population: 90 particles on main-belt-like orbits (a 2.3-3.2 au, e <= 0.1, i <= 5 deg).
 * Any of them that comes within 0.03 au of a massive body at a sampled step (every step, ~1 day) is excluded and
 * counted (a 3x margin on the 0.01 au limit absorbs the step-sampling gap); more than 10 exclusions fails the setup.
 * Time reading: the run advances ONE accepted step per call (advanceTo(t + 1 s)) so that every state is sampled
 * at a step boundary; comparison instants are read by dense output (`frame(t)`) inside the step that contains them.
 */
import { beforeAll, describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { AU_M, JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { makeVerifiedEncounter } from "./helpers/encounter.ts";
import type { VerifiedEncounter } from "./helpers/encounter.ts";
import { r1BodiesFromFixture } from "./helpers/fixtures.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { generateParticles, PARTICLE_GM_M3_PER_S2, r1FixtureScene, T0_FIXTURE, T0_TDB_S } from "./helpers/scene.ts";
import { TOL_35_D4_NO_ENCOUNTER_M, tol35bM } from "./helpers/tolerances.ts";

const TIMEOUT_MS = 3_600_000;
const BELT_COUNT = 90;
const ENCOUNTER_COUNT = 10;
const BELT_SEED = 21;
const EXCLUSION_DISTANCE_M = 0.03 * AU_M;
const YEARS = 100;

const bodies = r1BodiesFromFixture(T0_FIXTURE);
const ENCOUNTER_TARGETS = ["venus", "earth", "mars-system", "earth", "venus", "mars-system", "earth", "venus", "earth", "mars-system"];

interface RunResult {
  readonly finalPositionM: Float64Array;
  readonly atCompareM: readonly (readonly number[])[];
  readonly minDistanceToBodyM: Float64Array;
  readonly steps: number;
}

const encounters: VerifiedEncounter[] = [];
const scene = (() => {
  const belt = generateParticles(bodies[0]!, [{ count: BELT_COUNT, aMinAu: 2.3, aMaxAu: 3.2, eMax: 0.1, iMaxDeg: 5 }], BELT_SEED);
  return { belt };
})();

function buildScene() {
  const pos = [...scene.belt.positionM];
  const vel = [...scene.belt.velocityMPerS];
  const gm = [...scene.belt.gmM3PerS2];
  encounters.forEach((e) => {
    pos.push(...e.particle.positionM);
    vel.push(...e.particle.velocityMPerS);
    gm.push(PARTICLE_GM_M3_PER_S2);
  });
  return r1FixtureScene({ count: gm.length, positionM: pos, velocityMPerS: vel, gmM3PerS2: gm }, "qa-d4");
}

function run(mode: ParticleMode, k: number | undefined): RunResult {
  const sim = Simulation.create(buildScene(), { mode, ...(k !== undefined ? { k } : {}) });
  const tEnd = T0_TDB_S + YEARS * JULIAN_YEAR_S;
  const order = encounters.map((e, i) => ({ i, t: T0_TDB_S + e.periapsisAfterEpochS + JULIAN_YEAR_S })).sort((a, b) => a.t - b.t);
  const atCompare: number[][] = encounters.map(() => []);
  const nParticles = BELT_COUNT + ENCOUNTER_COUNT;
  const nBodies = bodies.length;
  const minDist = new Float64Array(nParticles).fill(Infinity);
  let next = 0;
  while (sim.tTdbS < tEnd) {
    sim.advanceTo(sim.tTdbS + 1);
    const f = sim.frame();
    for (let p = 0; p < BELT_COUNT; p++) {
      for (let b = 0; b < nBodies; b++) {
        const d = Math.hypot(
          f.particlePositionM[3 * p]! - f.massivePositionM[3 * b]!,
          f.particlePositionM[3 * p + 1]! - f.massivePositionM[3 * b + 1]!,
          f.particlePositionM[3 * p + 2]! - f.massivePositionM[3 * b + 2]!,
        );
        if (d < minDist[p]!) minDist[p] = d;
      }
    }
    while (next < order.length && order[next]!.t <= sim.tTdbS) {
      const { i, t } = order[next]!;
      const g = sim.frame(t);
      const p = BELT_COUNT + i;
      atCompare[i] = [g.particlePositionM[3 * p]!, g.particlePositionM[3 * p + 1]!, g.particlePositionM[3 * p + 2]!];
      next++;
    }
  }
  const fin = sim.frame(tEnd);
  return { finalPositionM: fin.particlePositionM, atCompareM: atCompare, minDistanceToBodyM: minDist, steps: sim.stepCount };
}

function dist(a: ArrayLike<number>, b: ArrayLike<number>, offA: number, offB: number): number {
  return Math.hypot(a[offA]! - b[offB]!, a[offA + 1]! - b[offB + 1]!, a[offA + 2]! - b[offB + 2]!);
}

const results = new Map<string, RunResult>();

beforeAll(() => {
  for (let i = 0; i < ENCOUNTER_COUNT; i++) {
    encounters.push(
      makeVerifiedEncounter(
        bodies,
        { targetId: ENCOUNTER_TARGETS[i]!, desiredPeriapsisAu: 0.002 + 0.0005 * (i % 5), relativeSpeedMPerS: 3000 + 500 * (i % 6) },
        1000 + i,
      ),
    );
  }
  results.set("A", run("A", undefined));
  results.set("B", run("B", undefined));
  results.set("C", run("C", 3));
}, TIMEOUT_MS);

describe("CA-21 / D4: separate propagation vs global IAS15 (100 yr)", () => {
  it("setup: 10 verified close encounters, at most 10 belt particles excluded", () => {
    expect(encounters).toHaveLength(ENCOUNTER_COUNT);
    for (const e of encounters) expect(e.periapsisM).toBeLessThan(0.01 * AU_M);
    const b = results.get("B")!;
    const excluded = Array.from(b.minDistanceToBodyM.subarray(0, BELT_COUNT)).filter((d) => d < EXCLUSION_DISTANCE_M).length;
    expect(excluded).toBeLessThanOrEqual(10);
  });

  it.each([
    { label: "B", key: "B" },
    { label: "C k=3", key: "C" },
  ])("option $label vs A", ({ label, key }) => {
    const a = results.get("A")!;
    const o = results.get(key)!;
    const bRef = results.get("B")!;
    const kept: number[] = [];
    for (let p = 0; p < BELT_COUNT; p++) if (bRef.minDistanceToBodyM[p]! >= EXCLUSION_DISTANCE_M) kept.push(p);
    const noEncounterErrM = kept.map((p) => dist(o.finalPositionM, a.finalPositionM, 3 * p, 3 * p));
    const worstNoEncounter = Math.max(...noEncounterErrM);
    const encounterRows = encounters.map((e, i) => {
      const err = Math.hypot(o.atCompareM[i]![0]! - a.atCompareM[i]![0]!, o.atCompareM[i]![1]! - a.atCompareM[i]![1]!, o.atCompareM[i]![2]! - a.atCompareM[i]![2]!);
      return { target: e.spec.targetId, periapsisM: e.periapsisM, errorM: err, thresholdM: tol35bM(e.periapsisM) };
    });
    const worstEncounterRatio = Math.max(...encounterRows.map((r) => r.errorM / r.thresholdM));
    recordMeasurement(`CA-21_${key}`, {
      ca: "CA-21",
      check: "D4 separate propagation vs global IAS15",
      configuration: `option ${label} vs A, ${BELT_COUNT} belt particles (${kept.length} kept) + ${ENCOUNTER_COUNT} encounters, ${YEARS} yr`,
      measured: {
        worstNoEncounterErrorM: worstNoEncounter,
        keptParticles: kept.length,
        excludedParticles: BELT_COUNT - kept.length,
        encounters: encounterRows,
        worstEncounterErrorOverThreshold: worstEncounterRatio,
        massiveStepsA: a.steps,
        massiveStepsThisOption: o.steps,
      },
      threshold: `TOL-35 = ${TOL_35_D4_NO_ENCOUNTER_M} m at +100 yr; TOL-35b = 1e-6 x periapsis + 1 km at periapsis + 1 yr`,
      pass: worstNoEncounter <= TOL_35_D4_NO_ENCOUNTER_M && worstEncounterRatio <= 1,
    });
    expect(kept.length, "particles kept in the no-encounter set").toBeGreaterThanOrEqual(BELT_COUNT - 10);
    expect(worstNoEncounter, "no encounter: max position difference at +100 yr [m] (TOL-35)").toBeLessThanOrEqual(TOL_35_D4_NO_ENCOUNTER_M);
    encounterRows.forEach((r, i) => expect(r.errorM, `encounter ${i} (${r.target}) at periapsis + 1 yr [m] (TOL-35b)`).toBeLessThanOrEqual(r.thresholdM));
  });
});
