/**
 * CA-20 / D3 (ADR-0008, spec 001 5.3): 14 bodies, 10 years, with and without ONE test particle in a close
 * encounter (periapsis < 0.01 au of a massive body, no impact). The 14 massive trajectories compared at every
 * year end must be bit-identical, for each option. B and C must pass. A is only retainable if it passes
 * (expected: failure, modele-dynamique.md); its row records the outcome and does not fail the run, because the
 * verdict rule (spec 7) uses it as an eligibility flag rather than as a gate.
 * The encounter is verified by an independent RK4 reference (helpers/encounter.ts): conditions are recorded.
 * Comparison key: hash of (t, positions, velocities) of the 14 bodies at t_int after advanceTo(T0 + k yr).
 */
import { describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { makeVerifiedEncounter } from "./helpers/encounter.ts";
import type { VerifiedEncounter } from "./helpers/encounter.ts";
import { r1BodiesFromFixture } from "./helpers/fixtures.ts";
import { hashMassive } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { PARTICLE_GM_M3_PER_S2, r1FixtureScene, T0_FIXTURE, T0_TDB_S } from "./helpers/scene.ts";

const TIMEOUT_MS = 900_000;
const YEARS = 10;
const ENCOUNTER_SEED = 20;

let cachedEncounter: VerifiedEncounter | undefined;
function encounter(): VerifiedEncounter {
  cachedEncounter ??= makeVerifiedEncounter(r1BodiesFromFixture(T0_FIXTURE), { targetId: "earth", desiredPeriapsisAu: 0.003, relativeSpeedMPerS: 5000 }, ENCOUNTER_SEED);
  return cachedEncounter;
}

function yearEndHashes(mode: ParticleMode, k: number | undefined, withParticle: boolean): { hashes: string[]; steps: number } {
  const e = encounter();
  const scene = withParticle
    ? r1FixtureScene({ count: 1, positionM: [...e.particle.positionM], velocityMPerS: [...e.particle.velocityMPerS], gmM3PerS2: [PARTICLE_GM_M3_PER_S2] })
    : r1FixtureScene();
  const sim = Simulation.create(scene, { mode, ...(k !== undefined ? { k } : {}) });
  const hashes: string[] = [];
  for (let y = 1; y <= YEARS; y++) {
    sim.advanceTo(T0_TDB_S + y * JULIAN_YEAR_S);
    hashes.push(hashMassive(sim.frame()));
  }
  return { hashes, steps: sim.stepCount };
}

function describeConditions(e: VerifiedEncounter): Record<string, unknown> {
  return {
    target: e.spec.targetId,
    periapsisM: e.periapsisM,
    periapsisAu: e.periapsisM / 149_597_870_700,
    periapsisAfterT0Days: e.periapsisAfterEpochS / 86_400,
    relativeSpeedMPerS: e.spec.relativeSpeedMPerS,
    seed: ENCOUNTER_SEED,
    draw: e.draw,
    verification: "independent RK4 reference, dt 300 s, 90 d, Newton, 14 bodies + particle",
  };
}

describe("CA-20 / D3: massive trajectories independent of a close-encounter test particle (10 yr)", () => {
  it("the encounter really is a close encounter (periapsis < 0.01 au, no impact)", () => {
    const e = encounter();
    expect(e.periapsisM).toBeLessThan(0.01 * 149_597_870_700);
    expect(e.periapsisM).toBeGreaterThan(1.5 * r1BodiesFromFixture(T0_FIXTURE)[e.targetIndex]!.radiusM);
  });

  it.each([
    { label: "B", mode: "B" as const, k: undefined },
    { label: "C k=2", mode: "C" as const, k: 2 },
  ])("option $label: 14 bodies bit-identical with and without the particle at each year end", ({ label, mode, k }) => {
    const without = yearEndHashes(mode, k, false);
    const withP = yearEndHashes(mode, k, true);
    const identical = without.hashes.every((h, i) => h === withP.hashes[i]);
    recordMeasurement(`CA-20_${mode}${k ?? ""}`, {
      ca: "CA-20",
      check: "D3 massive trajectories independent of a close-encounter particle",
      configuration: `option ${label}, 14 bodies, 10 yr, year-end hashes`,
      measured: { identicalAtEveryYearEnd: identical, stepsWithout: without.steps, stepsWith: withP.steps, encounter: describeConditions(encounter()) },
      threshold: "bit-identical",
      pass: identical,
    });
    expect(withP.steps, "massive step count").toBe(without.steps);
    withP.hashes.forEach((h, i) => expect(h, `year ${i + 1}`).toBe(without.hashes[i]));
  }, TIMEOUT_MS);

  it("option A: outcome recorded (eligibility flag for the verdict rule; expected NOT bit-identical)", () => {
    const without = yearEndHashes("A", undefined, false);
    const withP = yearEndHashes("A", undefined, true);
    const firstDifferentYear = withP.hashes.findIndex((h, i) => h !== without.hashes[i]) + 1;
    const identical = firstDifferentYear === 0;
    recordMeasurement("CA-20_A", {
      ca: "CA-20",
      check: "D3 massive trajectories independent of a close-encounter particle",
      configuration: "option A (particle inside the global IAS15), 14 bodies, 10 yr, year-end hashes",
      measured: { identicalAtEveryYearEnd: identical, firstDifferentYear: identical ? null : firstDifferentYear, stepsWithout: without.steps, stepsWith: withP.steps, encounter: describeConditions(encounter()) },
      threshold: "bit-identical required for A to be retainable (expected: fails)",
      pass: identical,
    });
    expect(without.hashes).toHaveLength(YEARS);
    expect(withP.hashes).toHaveLength(YEARS);
  }, TIMEOUT_MS);
});
