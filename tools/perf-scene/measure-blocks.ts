/**
 * Quick headless measurement of the D21 block scheme on the `r1` scene (indicative, NOT the campaign of spec 001 section 6):
 *
 *   node tools/perf-scene/measure-blocks.ts [--scene=r1] [--mode=B|C] [--k=2] [--years=1]
 *
 * Runs `Simulation` in Node for `years` simulated Julian years and reports the compute time per simulated year,
 * the sub-steps per year and per particle, and the force evaluations per sub-step (CA-17 alert zone: [10; 16]
 * and <= 30). In mode C the shards run one after the other in this process: `perShardSPerYear` is the mean
 * compute time of one shard (what one Worker would do) added to the massive production.
 */
import { readFileSync } from "node:fs";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import type { SceneDescription } from "../../src/contracts/index.ts";
import { Simulation, SimulationCore } from "../../src/sim-core/simulation/simulation.ts";

function arg(name: string, fallback: string): string {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
}

const sceneName = arg("scene", "r1");
const mode = arg("mode", "B") as "B" | "C";
const k = Number(arg("k", "2"));
const years = Number(arg("years", "1"));
const scene = JSON.parse(readFileSync(new URL(`../../public/data/perf/scene-${sceneName}.json`, import.meta.url), "utf8")) as SceneDescription;

const sim = Simulation.create(scene, { mode, k }) as SimulationCore;
const massiveOnly = Simulation.create({ ...scene, particles: { count: 0, positionM: [], velocityMPerS: [], gmM3PerS2: [] } }, { mode: "B" });
const target = scene.epochTdbS + years * JULIAN_YEAR_S;

let t0 = performance.now();
massiveOnly.advanceTo(target);
const massiveS = (performance.now() - t0) / 1000;

t0 = performance.now();
sim.advanceTo(target);
const totalS = (performance.now() - t0) / 1000;
const simYears = (sim.tTdbS - scene.epochTdbS) / JULIAN_YEAR_S;
const particleS = Math.max(0, totalS - massiveS);
const perShard = mode === "C" ? particleS / k : particleS;

console.log(
  JSON.stringify(
    {
      scene: sceneName,
      mode,
      k: mode === "C" ? k : 1,
      particles: sim.particleCount,
      simYears,
      totalComputeS: totalS,
      computeSPerSimYear: totalS / simYears,
      massiveComputeSPerSimYear: massiveS / ((massiveOnly.tTdbS - scene.epochTdbS) / JULIAN_YEAR_S),
      perShardSPerSimYear: perShard / simYears,
      workerOccupationAt1YearPerS: (perShard + 0) / simYears,
      particleSubstepsPerYearPerParticle: sim.particleStepCount / sim.particleCount / simYears,
      particleForceEvalsPerSubstep: sim.particleForceEvalCount / sim.particleStepCount,
      maxSubstepDays: sim.particleMaxSubstepS / 86_400,
      massiveStepsPerYear: sim.stepCount / simYears,
      ringLength: sim.ringLength,
      validatedLagDays: sim.validatedLagS / 86_400,
    },
    null,
    2,
  ),
);
