/**
 * CA-18 (spec 001 section 11.2, masses-tests-pas-decouples.md section 7): dense output of a test particle of the
 * decoupled scheme (what the renderer is served between sub-steps) against the analytic Kepler solution.
 * Threshold: TOL-37 (1 m). Configuration of TOL-37: Sun fixed (DE440 GM) at the origin, a = 2.5 au, e = 0.2,
 * eps = 1e-9, 100 yr, max |r_dense - r_kepler| over 4000 instants of the LAST orbit. 1PN is off (pure two-body).
 *
 * Reading protocol: instants are visited in increasing order; for each one `advanceTo(t)` then `frame(t)` (dense
 * output at the exact instant, as the Worker does for the renderer). Reference: helpers/kepler.ts (textbook Kepler
 * equation), independent of the simulator. Modes B and C (k = 2); the two must also agree with each other bit for bit.
 */
import { describe, expect, it } from "vitest";
import type { ParticleMode } from "../../src/contracts/index.ts";
import { AU_M, JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import { distance3, keplerState, orbitalPeriodS } from "./helpers/kepler.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { KEPLER_ROTATION, keplerScene } from "./helpers/scene.ts";
import { TOL_37_DENSE_OUTPUT_M } from "./helpers/tolerances.ts";

const TIMEOUT_MS = 900_000;
const A_M = 2.5 * AU_M;
const ECCENTRICITY = 0.2;
const YEARS = 100;
const SAMPLES = 4000;

interface DenseRun {
  readonly maxErrorM: number;
  readonly worstFractionOfLastOrbit: number;
  readonly positions: Float64Array;
  readonly substeps: number;
}

function run(mode: ParticleMode, k: number | undefined): DenseRun {
  const { scene, mu, meanAnomalyAtEpochRad } = keplerScene({ variant: "particle", aM: A_M, e: ECCENTRICITY, startAt: "periapsis" });
  const sim = Simulation.create(scene, { mode, ...(k !== undefined ? { k } : {}), pn: false });
  const orbit = { mu, a: A_M, e: ECCENTRICITY, meanAnomalyAtEpochRad, rotation: KEPLER_ROTATION };
  const period = orbitalPeriodS(mu, A_M);
  const tEnd = scene.epochTdbS + YEARS * JULIAN_YEAR_S;
  const tStart = tEnd - period;
  const positions = new Float64Array(3 * SAMPLES);
  let maxErrorM = 0;
  let worst = 0;
  for (let j = 0; j < SAMPLES; j++) {
    const t = tStart + (j * period) / (SAMPLES - 1);
    sim.advanceTo(t);
    const f = sim.frame(t);
    positions.set(f.particlePositionM.subarray(0, 3), 3 * j);
    const ref = keplerState(orbit, t - scene.epochTdbS).position;
    const err = distance3(f.particlePositionM, ref);
    if (err > maxErrorM) {
      maxErrorM = err;
      worst = j / (SAMPLES - 1);
    }
  }
  return { maxErrorM, worstFractionOfLastOrbit: worst, positions, substeps: sim.particleStepCount };
}

describe("CA-18: dense output of a test particle vs analytic Kepler (TOL-37)", () => {
  const results = new Map<string, DenseRun>();

  it.each([
    { label: "B", mode: "B" as const, k: undefined },
    { label: "C k=2", mode: "C" as const, k: 2 },
  ])("option $label: max |r_dense - r_kepler| over 4000 instants of the last orbit <= TOL-37", ({ label, mode, k }) => {
    const r = run(mode, k);
    results.set(label, r);
    recordMeasurement(`CA-18_${mode}${k ?? ""}`, {
      ca: "CA-18",
      check: "Dense output vs Kepler, last orbit after 100 yr",
      configuration: `option ${label}, Sun fixed, a = 2.5 au, e = 0.2, eps = 1e-9, pn off, ${SAMPLES} instants of the last orbit`,
      measured: { maxErrorM: r.maxErrorM, worstFractionOfLastOrbit: r.worstFractionOfLastOrbit, particleSubsteps: r.substeps },
      threshold: `TOL-37 = ${TOL_37_DENSE_OUTPUT_M} m`,
      pass: r.maxErrorM <= TOL_37_DENSE_OUTPUT_M,
    });
    expect(r.maxErrorM, "max dense-output error [m]").toBeLessThanOrEqual(TOL_37_DENSE_OUTPUT_M);
  }, TIMEOUT_MS);

  it("B and C (k = 2) serve bit-identical dense outputs", () => {
    const b = results.get("B") ?? run("B", undefined);
    const c = results.get("C k=2") ?? run("C", 2);
    expect(Buffer.compare(Buffer.from(b.positions.buffer), Buffer.from(c.positions.buffer))).toBe(0);
  }, TIMEOUT_MS);
});
