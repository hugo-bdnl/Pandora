/**
 * Self-check of the test infrastructure (not a CA): the close-encounter particles used by CA-20 and CA-21 are
 * verified by an INDEPENDENT RK4 reference, so that the D3/D4 comparisons cannot pass vacuously.
 * No production code involved.
 */
import { describe, expect, it } from "vitest";
import { ENCOUNTER_LIMIT_M, makeVerifiedEncounter } from "./helpers/encounter.ts";
import { r1BodiesFromFixture } from "./helpers/fixtures.ts";
import { T0_FIXTURE } from "./helpers/scene.ts";

describe("encounter builder (independent RK4 verification)", () => {
  const bodies = r1BodiesFromFixture(T0_FIXTURE);

  it("builds an Earth encounter with periapsis < 0.01 au and no impact", () => {
    const enc = makeVerifiedEncounter(bodies, { targetId: "earth", desiredPeriapsisAu: 0.003, relativeSpeedMPerS: 5000 }, 1);
    const earth = bodies[enc.targetIndex]!;
    expect(enc.periapsisM).toBeLessThan(ENCOUNTER_LIMIT_M);
    expect(enc.periapsisM).toBeGreaterThan(1.5 * earth.radiusM);
    expect(enc.periapsisAfterEpochS).toBeGreaterThan(0);
  }, 120_000);

  it("is deterministic for a given seed", () => {
    const a = makeVerifiedEncounter(bodies, { targetId: "venus", desiredPeriapsisAu: 0.004, relativeSpeedMPerS: 6000 }, 7);
    const b = makeVerifiedEncounter(bodies, { targetId: "venus", desiredPeriapsisAu: 0.004, relativeSpeedMPerS: 6000 }, 7);
    expect(b.particle).toEqual(a.particle);
    expect(b.periapsisM).toBe(a.periapsisM);
  }, 120_000);
});
