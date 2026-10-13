/**
 * Attribution of the CA-21 close-encounter differences (astrophysicist review of D21, 2026-10-13).
 *
 *   node tools/rebound-oracle/ca21-encounter-attribution.ts
 *
 * Rebuilds the CA-21 encounter particles (same plan and seeds as tests/physics/ca21-d4-separate-vs-global.test.ts),
 * each ALONE in scene r1, and compares at periapsis + 1 yr: A and B at eps = 1e-9 against A at eps = 1e-11
 * (reference). Tells whether the B-vs-A difference comes from B (decoupled scheme, limiter) or from A.
 */
import { AU_M, JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { toSceneParticles } from "../../tests/physics/helpers/d4-population.ts";
import { makeVerifiedEncounter } from "../../tests/physics/helpers/encounter.ts";
import { resolveR1Scene } from "../../tests/physics/helpers/scene.ts";

const PLAN = [
  { target: "ceres", periapsisAu: 0.002, speedMPerS: 3000, seed: 1004 },
  { target: "vesta", periapsisAu: 0.002, speedMPerS: 3400, seed: 1008 },
  { target: "vesta", periapsisAu: 0.004, speedMPerS: 4400, seed: 1009 },
  { target: "mars", periapsisAu: 0.003, speedMPerS: 4500, seed: 1003 },
];

const r1 = resolveR1Scene().scene;
const bodies = r1.bodies;
const marsId = bodies.some((b) => b.id === "mars") ? "mars" : "mars-system";

function positionAt(particles: ReturnType<typeof toSceneParticles>, mode: "A" | "B", eps: number, t: number): number[] {
  const sim = Simulation.create({ ...r1, name: "lab", particles }, { mode, eps });
  sim.advanceTo(t);
  const f = sim.frame(t);
  return [f.particlePositionM[0]!, f.particlePositionM[1]!, f.particlePositionM[2]!];
}

const d = (a: number[], b: number[]) => Math.hypot(a[0]! - b[0]!, a[1]! - b[1]!, a[2]! - b[2]!);

for (const p of PLAN) {
  const enc = makeVerifiedEncounter(
    bodies,
    { targetId: p.target === "mars" ? marsId : p.target, desiredPeriapsisAu: p.periapsisAu, relativeSpeedMPerS: p.speedMPerS, startDistanceAu: 0.08 },
    p.seed,
  );
  const particles = toSceneParticles([enc.particle]);
  const t = r1.epochTdbS + enc.periapsisAfterEpochS + JULIAN_YEAR_S;
  const ref = positionAt(particles, "A", 1e-11, t);
  const a9 = positionAt(particles, "A", 1e-9, t);
  const b9 = positionAt(particles, "B", 1e-9, t);
  const b11 = positionAt(particles, "B", 1e-11, t);
  const tol = 1e-6 * enc.periapsisM + 1000;
  console.log(
    JSON.stringify({
      target: p.target,
      seed: p.seed,
      periapsisAu: enc.periapsisM / AU_M,
      tol35bM: tol,
      B9vsA9M: d(b9, a9),
      A9vsRefM: d(a9, ref),
      B9vsRefM: d(b9, ref),
      B11vsRefM: d(b11, ref),
    }),
  );
}
