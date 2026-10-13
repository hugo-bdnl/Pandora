/**
 * CA-15 (ENF-08; extended by D21, spec 001 section 11.2): scene r1, modes B and C (k = 2), advance 1 Julian year in
 * 1 call, in 60 slices, in 3600 equal slices: bit-identical hashes of t, positions, velocities of the 14 bodies AND of
 * the 10^4 test particles, identical massive step counts, and identical numbers of particle sub-steps and particle force
 * evaluations (the render clock must never cut a particle sub-step; `stepTo` is not reachable from `advanceTo`).
 * A further test samples the dense output `frame(t)` at every slice end (as the renderer does) and checks that this
 * changes neither the hashes nor any of the counters (rendering must not cut a sub-step).
 * CA-16 [proposition PO, non blocking, arbitration Q2]: IAS15 steps per year and mean corrector iterations per step
 * recorded; outside [229, 358] steps/yr (286 REBOUND +/- 25 %) an ALERT is written to the results file and to the
 * console for astrophysicist review. The test only fails if the numbers are not finite/positive.
 * Scene: public/data/perf/scene-r1.json when it exists, otherwise 14 Horizons bodies + 10^4 seeded test-side particles.
 */
import { describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { hashFrame } from "./helpers/hash.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";
import { CA16_STEPS_PER_YEAR_BAND } from "./helpers/tolerances.ts";

const TIMEOUT_MS = 900_000;
const resolved = resolveR1Scene();

interface SlicedRun {
  readonly hash: string;
  readonly steps: number;
  readonly tIntS: number;
  readonly particleSubsteps: number;
  readonly particleForceEvals: number;
}

function runSliced(mode: ParticleMode, k: number | undefined, slices: number, sampleFrames = false): SlicedRun {
  const sim = Simulation.create(resolved.scene, { mode, ...(k !== undefined ? { k } : {}) });
  const t0 = resolved.scene.epochTdbS;
  for (let i = 1; i <= slices; i++) {
    const t = t0 + (i * JULIAN_YEAR_S) / slices;
    sim.advanceTo(t);
    if (sampleFrames) sim.frame(t);
  }
  const c = { substeps: sim.particleStepCount, forceEvals: sim.particleForceEvalCount };
  return { hash: hashFrame(sim.frame()), steps: sim.stepCount, tIntS: sim.tTdbS, particleSubsteps: c.substeps, particleForceEvals: c.forceEvals };
}

const OPTIONS = [
  { label: "B", mode: "B" as const, k: undefined },
  { label: "C k=2", mode: "C" as const, k: 2 },
];

describe.each(OPTIONS)(`CA-15 slicing independence, option $label (scene: ${resolved.source})`, ({ label, mode, k }) => {
  it("1 call, 60 slices and 3600 slices give bit-identical states, step counts and particle sub-step counts", () => {
    const one = runSliced(mode, k, 1);
    const sixty = runSliced(mode, k, 60);
    const many = runSliced(mode, k, 3600);
    recordMeasurement(`CA-15_${mode}${k ?? ""}`, {
      ca: "CA-15",
      check: "Slicing independence (bit-exact hash, massive steps, particle sub-steps)",
      configuration: `scene r1 (${resolved.source}), option ${label}, 1 Julian year, slices 1 / 60 / 3600`,
      measured: { one, sixty, many },
      threshold: "bit-identical (hash, massive step count, particle sub-step count, particle force evaluations)",
      pass: [sixty, many].every(
        (r) => r.hash === one.hash && r.steps === one.steps && r.particleSubsteps === one.particleSubsteps && r.particleForceEvals === one.particleForceEvals,
      ),
    });
    for (const [name, r] of [["60 slices", sixty], ["3600 slices", many]] as const) {
      expect(r.steps, `massive step count, ${name}`).toBe(one.steps);
      expect(r.tIntS, `integration time, ${name}`).toBe(one.tIntS);
      expect(r.particleSubsteps, `particle sub-step count, ${name}`).toBe(one.particleSubsteps);
      expect(r.particleForceEvals, `particle force evaluations, ${name}`).toBe(one.particleForceEvals);
      expect(r.hash, `state hash, ${name}`).toBe(one.hash);
    }
    expect(one.particleSubsteps, "particles were actually propagated").toBeGreaterThan(0);
  }, TIMEOUT_MS);

  it("sampling the dense output at every slice end (rendering) cuts no sub-step and changes no bit (60 slices)", () => {
    const plain = runSliced(mode, k, 60);
    const rendered = runSliced(mode, k, 60, true);
    recordMeasurement(`CA-15_${mode}${k ?? ""}_render`, {
      ca: "CA-15",
      check: "Dense-output sampling does not cut sub-steps",
      configuration: `scene r1 (${resolved.source}), option ${label}, 1 Julian year, 60 slices, frame(t) at each slice end`,
      measured: { plain, rendered },
      threshold: "bit-identical (hash and all counters)",
      pass: plain.hash === rendered.hash && plain.particleSubsteps === rendered.particleSubsteps && plain.steps === rendered.steps,
    });
    expect(rendered.particleSubsteps, "particle sub-step count").toBe(plain.particleSubsteps);
    expect(rendered.particleForceEvals, "particle force evaluations").toBe(plain.particleForceEvals);
    expect(rendered.steps, "massive step count").toBe(plain.steps);
    expect(rendered.hash, "state hash").toBe(plain.hash);
  }, TIMEOUT_MS);

  it("two identical runs are bit-identical (same platform)", () => {
    expect(runSliced(mode, k, 1).hash).toBe(runSliced(mode, k, 1).hash);
  }, TIMEOUT_MS);
});

describe("CA-16 IAS15 cost indicators (informative, alert only)", () => {
  it("records steps per year and mean iterations per step", () => {
    const sim = Simulation.create(resolved.scene, { mode: "B" });
    sim.advanceTo(resolved.scene.epochTdbS + JULIAN_YEAR_S);
    // Divide by the span the accepted massive steps actually cover (massiveTimeTdbS - t0): in B/C the integrator is
    // ahead of the target (and of tTdbS), so the target or tTdbS would bias the rate.
    const stepsPerYear = (sim.stepCount * JULIAN_YEAR_S) / (sim.massiveTimeTdbS - resolved.scene.epochTdbS);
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
