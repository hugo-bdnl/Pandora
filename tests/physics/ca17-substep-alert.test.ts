/**
 * CA-17 [informative alert, like CA-16] (spec 001 section 11.2; masses-tests-pas-decouples.md section 7, "Alerte de
 * comptage"): scene r1, 1 year, mode B. Sub-steps per year and per test particle outside [10 ; 16], or force
 * evaluations per sub-step above 30, raise an ALERT (console + results file, `pass: null`) for astrophysicist review
 * before the measurements. The test never fails on the alert; it only fails if the counters are not finite and positive.
 *
 * Counters are aggregates over all particles (I2), so the main row is the r1 mean. Two sub-populations of r1 (main belt:
 * particles 0..199; Kuiper: particles 8000..8049, the E3 samples of the physics document) are run in the same
 * conditions to expose a per-class deviation hidden by the mean (informative, same band).
 * Normalisation: sub-steps / (particles x years actually covered by the sub-steps), i.e. (t_V - t0), t_V =
 * `validatedTimeTdbS`, the end of the last whole block run, up to which every particle has been propagated. Dividing
 * by the requested target would bias the rate low (the blocks overshoot the target); dividing by `tTdbS` is not
 * the covered span either. The difference between year 2 and year 1 (both ends on t_V) is recorded as well.
 */
import { describe, expect, it } from "vitest";
import type { SceneDescription } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { resolveR1Scene } from "./helpers/scene.ts";

const TIMEOUT_MS = 900_000;
const BAND = { minSubstepsPerYear: 10, maxSubstepsPerYear: 16, maxEvalsPerSubstep: 30 } as const;
const resolved = resolveR1Scene();

function subset(scene: SceneDescription, from: number, to: number, name: string): SceneDescription {
  const p = scene.particles;
  return {
    ...scene,
    name,
    particles: {
      count: to - from,
      positionM: p.positionM.slice(3 * from, 3 * to),
      velocityMPerS: p.velocityMPerS.slice(3 * from, 3 * to),
      gmM3PerS2: p.gmM3PerS2.slice(from, to),
    },
  };
}

interface CountRow {
  readonly label: string;
  readonly particles: number;
  readonly substepsPerYearPerParticle: number;
  readonly substepsPerYearPerParticleDifferential: number;
  readonly forceEvalsPerSubstep: number;
}

function count(label: string, scene: SceneDescription): CountRow {
  const sim = Simulation.create(scene, { mode: "B" });
  const t0 = scene.epochTdbS;
  sim.advanceTo(t0 + JULIAN_YEAR_S);
  const after1 = { substeps: sim.particleStepCount, forceEvals: sim.particleForceEvalCount };
  const t1 = sim.validatedTimeTdbS;
  const years1 = (t1 - t0) / JULIAN_YEAR_S;
  sim.advanceTo(t0 + 2 * JULIAN_YEAR_S);
  const after2 = { substeps: sim.particleStepCount, forceEvals: sim.particleForceEvalCount };
  const years2 = (sim.validatedTimeTdbS - t1) / JULIAN_YEAR_S;
  const n = scene.particles.count;
  return {
    label,
    particles: n,
    substepsPerYearPerParticle: after1.substeps / n / years1,
    substepsPerYearPerParticleDifferential: (after2.substeps - after1.substeps) / n / years2,
    forceEvalsPerSubstep: after1.forceEvals / after1.substeps,
  };
}

describe(`CA-17 sub-step count alert (scene: ${resolved.source})`, () => {
  it("records sub-steps per year per test particle and force evaluations per sub-step, alerts outside the band", () => {
    const rows = [
      count("r1 (all 10^4 particles)", resolved.scene),
      count("main belt sample (particles 0..199)", subset(resolved.scene, 0, 200, "r1-belt-sample")),
      count("Kuiper sample (particles 8000..8049)", subset(resolved.scene, 8000, 8050, "r1-kuiper-sample")),
    ];
    const alerts = rows.flatMap((r) => {
      const out: string[] = [];
      for (const [kind, v] of [
        ["literal", r.substepsPerYearPerParticle],
        ["differential", r.substepsPerYearPerParticleDifferential],
      ] as const) {
        if (v < BAND.minSubstepsPerYear || v > BAND.maxSubstepsPerYear) {
          out.push(`${r.label}: ${v.toFixed(2)} sub-steps/yr/particle (${kind}) outside [${BAND.minSubstepsPerYear} ; ${BAND.maxSubstepsPerYear}]`);
        }
      }
      if (r.forceEvalsPerSubstep > BAND.maxEvalsPerSubstep) {
        out.push(`${r.label}: ${r.forceEvalsPerSubstep.toFixed(1)} force evaluations/sub-step above ${BAND.maxEvalsPerSubstep}`);
      }
      return out;
    });
    for (const a of alerts) console.warn(`CA-17 ALERT: ${a}: astrophysicist review before the measurements.`);
    recordMeasurement("CA-17", {
      ca: "CA-17",
      check: "Particle sub-steps per year per particle and force evaluations per sub-step",
      configuration: `scene r1 (${resolved.source}), mode B, 1 Julian year (literal) and year 2 (differential), eps default, pn on`,
      measured: rows,
      threshold: `alert if sub-steps/yr/particle outside [${BAND.minSubstepsPerYear} ; ${BAND.maxSubstepsPerYear}] or evaluations/sub-step > ${BAND.maxEvalsPerSubstep}; informative, non blocking`,
      pass: alerts.length === 0 ? true : null,
      extra: { alert: alerts.length > 0, alerts },
    });
    for (const r of rows) {
      expect(Number.isFinite(r.substepsPerYearPerParticle) && r.substepsPerYearPerParticle > 0, `${r.label}: sub-steps/yr`).toBe(true);
      expect(Number.isFinite(r.forceEvalsPerSubstep) && r.forceEvalsPerSubstep > 0, `${r.label}: evaluations/sub-step`).toBe(true);
    }
  }, TIMEOUT_MS);
});
