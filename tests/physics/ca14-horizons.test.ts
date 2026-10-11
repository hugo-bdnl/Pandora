/**
 * CA-14 (spec 001 5.2): 14 bodies at T0 = 2026-01-01 00:00 TDB, Newton + 1PN, advance to T0 + 365.25 d
 * (2027-01-01 06:00 TDB); per-body barycentric position error versus the Horizons fixture of that epoch,
 * <= column "+1 an" of TOL-01..TOL-06. One test per body.
 * Fixtures: tests/fixtures/horizons/ (fetched from the JPL Horizons API, never produced by the simulator).
 * The simulator state at exactly T1 is read by dense output (`frame(T1)`): `advanceTo` overshoots T1 by < 1 step.
 * Also: when physics-dev's scene file exists, its initial states must equal the fixture (TOL-31 style consistency, T0 alignment).
 */
import { describe, expect, it } from "vitest";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { Simulation } from "../../src/sim-core/simulation/simulation.ts";
import type { SimulationFrame } from "../../src/sim-core/simulation/simulation.ts";
import { KM_TO_M, loadHorizonsFixture, loadOfficialScene } from "./helpers/fixtures.ts";
import { recordMeasurement } from "./helpers/record.ts";
import { r1FixtureScene, T0_FIXTURE, T0_TDB_S } from "./helpers/scene.ts";
import { TOL_HORIZONS_PLUS_1Y_KM, TOL_ID_OF_BODY } from "./helpers/tolerances.ts";

const T1_FIXTURE = loadHorizonsFixture("t0-plus-365.25d.json");
const TIMEOUT_MS = 600_000;

describe("Horizons fixtures (consistency)", () => {
  it("T0 fixture is 2026-01-01 00:00 TDB and the second is T0 + 365.25 d", () => {
    expect(T0_FIXTURE.header.epochJdTdb).toBe(2461041.5);
    expect(T0_TDB_S).toBe(820497600);
    expect(T1_FIXTURE.header.epochJdTdb).toBe(2461041.5 + 365.25);
    expect(T1_FIXTURE.header.tdbSecondsSinceJ2000 - T0_TDB_S).toBe(JULIAN_YEAR_S);
    expect(T0_FIXTURE.bodies.map((b) => b.id)).toEqual(T1_FIXTURE.bodies.map((b) => b.id));
    expect(T0_FIXTURE.bodies).toHaveLength(14);
  });

  const official = loadOfficialScene("r1");
  it.skipIf(official === null)("scene-r1.json (physics-dev) starts from the same T0 and Horizons states", () => {
    expect(official!.epochTdbS).toBe(T0_TDB_S);
    // Compared by index (same body order); ids may differ in spelling (e.g. "mars" vs "mars-system").
    expect(official!.bodies).toHaveLength(T0_FIXTURE.bodies.length);
    for (const [i, fb] of T0_FIXTURE.bodies.entries()) {
      const sb = official!.bodies[i];
      expect(sb, `body #${i} (${fb.id}) present in scene-r1.json`).toBeDefined();
      for (let c = 0; c < 3; c++) {
        const refPos = fb.positionKm[c]! * KM_TO_M;
        const refVel = fb.velocityKmPerS[c]! * KM_TO_M;
        expect(Math.abs(sb!.positionM[c]! - refPos), `${fb.id} position[${c}]`).toBeLessThanOrEqual(1e-9 * Math.abs(refPos) + 1e-3);
        expect(Math.abs(sb!.velocityMPerS[c]! - refVel), `${fb.id} velocity[${c}]`).toBeLessThanOrEqual(1e-9 * Math.abs(refVel) + 1e-9);
      }
    }
  });
});

describe("CA-14: position vs Horizons at T0 + 365.25 d (Newton + 1PN)", () => {
  let frameAtT1: SimulationFrame | undefined;
  const runOnce = (): SimulationFrame => {
    if (frameAtT1 === undefined) {
      const sim = Simulation.create(r1FixtureScene(), { mode: "B" });
      const t1 = T1_FIXTURE.header.tdbSecondsSinceJ2000;
      sim.advanceTo(t1);
      frameAtT1 = sim.frame(t1);
    }
    return frameAtT1;
  };

  it.each(T1_FIXTURE.bodies.map((b) => b.id))("%s", (id) => {
    const frame = runOnce();
    const idx = T1_FIXTURE.bodies.findIndex((b) => b.id === id);
    const ref = T1_FIXTURE.bodies[idx]!;
    const tolId = TOL_ID_OF_BODY[id]!;
    const tolKm = TOL_HORIZONS_PLUS_1Y_KM[tolId];
    const dx = frame.massivePositionM[3 * idx]! - ref.positionKm[0] * KM_TO_M;
    const dy = frame.massivePositionM[3 * idx + 1]! - ref.positionKm[1] * KM_TO_M;
    const dz = frame.massivePositionM[3 * idx + 2]! - ref.positionKm[2] * KM_TO_M;
    const errKm = Math.hypot(dx, dy, dz) / 1000;
    recordMeasurement(`CA-14_${id}`, {
      ca: "CA-14",
      check: "Position vs Horizons at T0 + 365.25 d",
      configuration: `${id}, Newton + 1PN, eps default, mode B, Horizons source ${ref.horizonsSource}`,
      measured: { errorKm: errKm },
      threshold: `${tolId} (+1 an) = ${tolKm} km`,
      pass: errKm <= tolKm,
    });
    expect(errKm, `${id} position error [km] vs ${tolId} (+1 an)`).toBeLessThanOrEqual(tolKm);
  }, TIMEOUT_MS);
});
