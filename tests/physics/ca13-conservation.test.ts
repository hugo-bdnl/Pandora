/**
 * CA-13 (spec 001 5.2): 14 bodies at T0 (Horizons fixture), 1PN OFF, 10 years sampled every 0.1 year:
 * max |dE/E0| and max |dL|/|L0| <= TOL-15.
 * Extras from docs/physics/validation.md "Conservation" (not in the CA-10..16 gate list, same fixtures):
 * EXTRA-C1 Newton only, 100 years, TOL-10 (energy), TOL-11 (angular momentum), TOL-12 (momentum), TOL-13 (barycentre);
 * EXTRA-C2 Newton + 1PN, 100 years, TOL-14 (bounded energy oscillation).
 * Sampling is at the actual integration time (`frame()` without argument = exact state; steps are never cut).
 * Invariants are computed test-side (helpers/invariants.ts, compensated sums) with the GM of the fixture table.
 */
import { describe, expect, it } from "vitest";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { computeInvariants, vectorDiffNorm, vectorNorm } from "./helpers/invariants.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { r1FixtureScene, T0_TDB_S } from "./helpers/scene.ts";
import {
  TOL_10_ENERGY_100Y,
  TOL_11_ANGULAR_MOMENTUM_100Y,
  TOL_12_LINEAR_MOMENTUM_100Y,
  TOL_13_BARYCENTRE_M,
  TOL_14_ENERGY_1PN_100Y,
  TOL_15_CONSERVATION_10Y,
} from "./helpers/tolerances.ts";

const SAMPLE_INTERVAL_YEARS = 0.1;
const TIMEOUT_MS = 900_000;

interface Drift {
  maxEnergy: number;
  maxAngularMomentum: number;
  maxMomentum: number;
  maxBarycentreM: number;
  samples: number;
  steps: number;
}

function runDrift(years: number, pn: boolean): Drift {
  const scene = r1FixtureScene();
  const gm = scene.bodies.map((b) => b.gmM3PerS2);
  const sim = Simulation.create(scene, { mode: "B", pn });
  const f0 = sim.frame();
  const i0 = computeInvariants(f0.massivePositionM, f0.massiveVelocityMPerS, gm);
  const l0 = vectorNorm(i0.angularMomentum);
  const drift: Drift = { maxEnergy: 0, maxAngularMomentum: 0, maxMomentum: 0, maxBarycentreM: 0, samples: 0, steps: 0 };
  const n = Math.round(years / SAMPLE_INTERVAL_YEARS);
  for (let k = 1; k <= n; k++) {
    sim.advanceTo(T0_TDB_S + k * SAMPLE_INTERVAL_YEARS * JULIAN_YEAR_S);
    const f = sim.frame();
    const inv = computeInvariants(f.massivePositionM, f.massiveVelocityMPerS, gm);
    const t = f.tTdbS - T0_TDB_S;
    drift.maxEnergy = Math.max(drift.maxEnergy, Math.abs((inv.energy - i0.energy) / i0.energy));
    drift.maxAngularMomentum = Math.max(drift.maxAngularMomentum, vectorDiffNorm(inv.angularMomentum, i0.angularMomentum) / l0);
    drift.maxMomentum = Math.max(drift.maxMomentum, vectorDiffNorm(inv.momentum, i0.momentum) / i0.momentumScale);
    const expected: [number, number, number] = [
      i0.barycentreM[0] + (i0.momentum[0] / i0.totalMu) * t,
      i0.barycentreM[1] + (i0.momentum[1] / i0.totalMu) * t,
      i0.barycentreM[2] + (i0.momentum[2] / i0.totalMu) * t,
    ];
    drift.maxBarycentreM = Math.max(drift.maxBarycentreM, vectorDiffNorm(inv.barycentreM, expected));
    drift.samples++;
  }
  drift.steps = sim.stepCount;
  return drift;
}

describe("CA-13 conservation, 14 bodies, Newton only, 10 years", () => {
  it("max |dE/E0| and max |dL|/|L0| <= TOL-15", () => {
    const d = runDrift(10, false);
    recordMeasurement("CA-13", {
      ca: "CA-13",
      check: "Energy and angular momentum conservation",
      configuration: "14 bodies, T0 2026-01-01 TDB (Horizons), pn off, 10 yr, sample every 0.1 yr, mode B, eps default",
      measured: d,
      threshold: `TOL-15 = ${TOL_15_CONSERVATION_10Y}`,
      pass: d.maxEnergy <= TOL_15_CONSERVATION_10Y && d.maxAngularMomentum <= TOL_15_CONSERVATION_10Y,
    });
    expect(d.samples).toBe(100);
    expect(d.maxEnergy, "max |dE/E0|").toBeLessThanOrEqual(TOL_15_CONSERVATION_10Y);
    expect(d.maxAngularMomentum, "max |dL|/|L0|").toBeLessThanOrEqual(TOL_15_CONSERVATION_10Y);
  }, TIMEOUT_MS);
});

describe("EXTRA conservation, 14 bodies, 100 years (validation.md)", () => {
  it("EXTRA-C1 Newton only: TOL-10, TOL-11, TOL-12, TOL-13", () => {
    const d = runDrift(100, false);
    recordMeasurement("EXTRA-C1", {
      ca: "EXTRA (validation.md)",
      check: "Conservation 100 yr, Newton only",
      configuration: "14 bodies, T0 2026-01-01 TDB, pn off, 100 yr, sample every 0.1 yr, mode B",
      measured: d,
      threshold: `TOL-10 ${TOL_10_ENERGY_100Y}, TOL-11 ${TOL_11_ANGULAR_MOMENTUM_100Y}, TOL-12 ${TOL_12_LINEAR_MOMENTUM_100Y}, TOL-13 ${TOL_13_BARYCENTRE_M} m`,
      pass:
        d.maxEnergy <= TOL_10_ENERGY_100Y &&
        d.maxAngularMomentum <= TOL_11_ANGULAR_MOMENTUM_100Y &&
        d.maxMomentum <= TOL_12_LINEAR_MOMENTUM_100Y &&
        d.maxBarycentreM <= TOL_13_BARYCENTRE_M,
    });
    expect(d.maxEnergy, "TOL-10").toBeLessThanOrEqual(TOL_10_ENERGY_100Y);
    expect(d.maxAngularMomentum, "TOL-11").toBeLessThanOrEqual(TOL_11_ANGULAR_MOMENTUM_100Y);
    expect(d.maxMomentum, "TOL-12").toBeLessThanOrEqual(TOL_12_LINEAR_MOMENTUM_100Y);
    expect(d.maxBarycentreM, "TOL-13 [m]").toBeLessThanOrEqual(TOL_13_BARYCENTRE_M);
  }, TIMEOUT_MS);

  it("EXTRA-C2 Newton + 1PN: bounded energy oscillation, TOL-14", () => {
    const d = runDrift(100, true);
    recordMeasurement("EXTRA-C2", {
      ca: "EXTRA (validation.md)",
      check: "Newtonian energy under 1PN, 100 yr",
      configuration: "14 bodies, T0 2026-01-01 TDB, pn on, 100 yr, sample every 0.1 yr, mode B",
      measured: d,
      threshold: `TOL-14 = ${TOL_14_ENERGY_1PN_100Y}`,
      pass: d.maxEnergy <= TOL_14_ENERGY_1PN_100Y,
    });
    expect(d.maxEnergy, "TOL-14").toBeLessThanOrEqual(TOL_14_ENERGY_1PN_100Y);
  }, TIMEOUT_MS);
});
