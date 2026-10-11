/**
 * CA-15 (ENF-08): scene r1, mode B, advance 1 Julian year in 1 call, in 60 slices, in 3600 equal slices:
 * bit-identical hashes of t, positions, velocities of the 14 bodies AND of the 10^4 test particles, and identical
 * massive step counts (the render clock must never change the step sequence; `stepTo` is not reachable from `advanceTo`).
 * CA-16 [proposition PO, non blocking, arbitration Q2]: IAS15 steps per year and mean corrector iterations per step
 * recorded; outside [229, 358] steps/yr (286 REBOUND +/- 25 %) an ALERT is written to the results file and to the
 * console for astrophysicist review. The test only fails if the numbers are not finite/positive.
 * Scene: public/data/perf/scene-r1.json when it exists, otherwise 14 Horizons bodies + 10^4 seeded test-side particles.
 */
import { describe, expect, it } from "vitest";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { hashFrame } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";
import { CA16_STEPS_PER_YEAR_BAND } from "./helpers/tolerances.ts";

const TIMEOUT_MS = 900_000;
const resolved = resolveR1Scene();

function runSliced(slices: number): { hash: string; steps: number; tIntS: number } {
  const sim = Simulation.create(resolved.scene, { mode: "B" });
  const t0 = resolved.scene.epochTdbS;
  for (let k = 1; k <= slices; k++) sim.advanceTo(t0 + (k * JULIAN_YEAR_S) / slices);
  return { hash: hashFrame(sim.frame()), steps: sim.stepCount, tIntS: sim.tTdbS };
}

describe(`CA-15 slicing independence (scene: ${resolved.source})`, () => {
  it("1 call, 60 slices and 3600 slices give bit-identical states and step counts", () => {
    const one = runSliced(1);
    const sixty = runSliced(60);
    const many = runSliced(3600);
    recordMeasurement("CA-15", {
      ca: "CA-15",
      check: "Slicing independence (bit-exact hash)",
      configuration: `scene r1 (${resolved.source}), mode B, 1 Julian year, slices 1 / 60 / 3600`,
      measured: { one, sixty, many },
      threshold: "bit-identical (hash and step count)",
      pass: one.hash === sixty.hash && one.hash === many.hash && one.steps === sixty.steps && one.steps === many.steps,
    });
    expect(sixty.steps, "massive step count, 60 slices").toBe(one.steps);
    expect(many.steps, "massive step count, 3600 slices").toBe(one.steps);
    expect(sixty.tIntS, "integration time, 60 slices").toBe(one.tIntS);
    expect(many.tIntS, "integration time, 3600 slices").toBe(one.tIntS);
    expect(sixty.hash, "state hash, 60 slices").toBe(one.hash);
    expect(many.hash, "state hash, 3600 slices").toBe(one.hash);
  }, TIMEOUT_MS);

  it("two identical runs are bit-identical (same platform)", () => {
    expect(runSliced(1).hash).toBe(runSliced(1).hash);
  }, TIMEOUT_MS);
});

describe("CA-16 IAS15 cost indicators (informative, alert only)", () => {
  it("records steps per year and mean iterations per step", () => {
    const sim = Simulation.create(resolved.scene, { mode: "B" });
    sim.advanceTo(resolved.scene.epochTdbS + JULIAN_YEAR_S);
    const stepsPerYear = (sim.stepCount * JULIAN_YEAR_S) / (sim.tTdbS - resolved.scene.epochTdbS);
    const meanIterations = sim.iterationCount / sim.stepCount;
    const inBand = stepsPerYear >= CA16_STEPS_PER_YEAR_BAND.min && stepsPerYear <= CA16_STEPS_PER_YEAR_BAND.max;
    if (!inBand) {
      console.warn(`CA-16 ALERT: ${stepsPerYear.toFixed(1)} steps/yr outside [${CA16_STEPS_PER_YEAR_BAND.min}, ${CA16_STEPS_PER_YEAR_BAND.max}]: astrophysicist review before the measurements.`);
    }
    recordMeasurement("CA-16", {
      ca: "CA-16",
      check: "IAS15 steps per year and mean iterations",
      configuration: `scene r1 (${resolved.source}), mode B, 1 Julian year, eps default`,
      measured: { stepsPerYear, meanIterationsPerStep: meanIterations, forceEvalCount: sim.forceEvalCount, stepCount: sim.stepCount },
      threshold: `alert if steps/yr outside [${CA16_STEPS_PER_YEAR_BAND.min}, ${CA16_STEPS_PER_YEAR_BAND.max}] (REBOUND 286 +/- 25 %), non blocking`,
      pass: inBand ? true : null,
      extra: { alert: !inBand },
    });
    expect(Number.isFinite(stepsPerYear) && stepsPerYear > 0).toBe(true);
    expect(Number.isFinite(meanIterations) && meanIterations > 0).toBe(true);
  }, TIMEOUT_MS);
});
