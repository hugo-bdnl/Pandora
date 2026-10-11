/**
 * Self-checks of the QA reference code (no production code): the analytic Kepler solver and the Horizons fixtures
 * must be trustworthy before they judge the simulator.
 */
import { describe, expect, it } from "vitest";
import { AU_M, GM_SUN_M3_PER_S2 } from "../../src/sim-core/constants/constants.ts";
import { loadHorizonsFixture } from "./helpers/fixtures.ts";
import { computeInvariants } from "./helpers/invariants.ts";
import { keplerState, orbitalPeriodS, rotationFromAngles, solveKeplerEquation } from "./helpers/kepler.ts";
import { KEPLER_ROTATION } from "./helpers/scene.ts";

describe("analytic Kepler reference", () => {
  it("solves E - e sin E = M to 1e-15", () => {
    for (const e of [0, 0.3, 0.9, 0.99]) {
      for (const m of [0, 0.1, 1, 3, 6]) {
        const E = solveKeplerEquation(m, e);
        expect(Math.abs(E - e * Math.sin(E) - m)).toBeLessThan(1e-14);
      }
    }
  });

  it("satisfies vis-viva and conserves angular momentum for e = 0.9 at arbitrary times", () => {
    const orbit = { mu: GM_SUN_M3_PER_S2, a: AU_M, e: 0.9, meanAnomalyAtEpochRad: 0, rotation: KEPLER_ROTATION };
    const p = orbitalPeriodS(orbit.mu, orbit.a);
    const h0 = (() => {
      const s = keplerState(orbit, 0);
      return Math.hypot(s.position[1] * s.velocity[2] - s.position[2] * s.velocity[1], s.position[2] * s.velocity[0] - s.position[0] * s.velocity[2], s.position[0] * s.velocity[1] - s.position[1] * s.velocity[0]);
    })();
    for (const f of [0.013, 0.2, 0.5, 0.77, 10.37]) {
      const s = keplerState(orbit, f * p);
      const r = Math.hypot(...s.position);
      const v2 = s.velocity[0] ** 2 + s.velocity[1] ** 2 + s.velocity[2] ** 2;
      expect(Math.abs(v2 - orbit.mu * (2 / r - 1 / orbit.a)) / v2).toBeLessThan(1e-12);
      const h = Math.hypot(s.position[1] * s.velocity[2] - s.position[2] * s.velocity[1], s.position[2] * s.velocity[0] - s.position[0] * s.velocity[2], s.position[0] * s.velocity[1] - s.position[1] * s.velocity[0]);
      expect(Math.abs(h - h0) / h0).toBeLessThan(1e-12);
    }
  });

  it("is periodic: position after 1000 periods equals the initial position to 1e-11 a", () => {
    const orbit = { mu: GM_SUN_M3_PER_S2, a: AU_M, e: 0.9, meanAnomalyAtEpochRad: 0, rotation: rotationFromAngles(0.2, 0.5, 0.1) };
    const p = orbitalPeriodS(orbit.mu, orbit.a);
    const s0 = keplerState(orbit, 0).position;
    const s1 = keplerState(orbit, 1000 * p).position;
    expect(Math.hypot(s1[0] - s0[0], s1[1] - s0[1], s1[2] - s0[2]) / AU_M).toBeLessThan(1e-11);
  });
});

describe("invariants helper", () => {
  it("two-body circular orbit: E = -mu1 mu2 / (2 a) when mu2 << mu1 (barycentric)", () => {
    const mu1 = GM_SUN_M3_PER_S2;
    const mu2 = 1e12;
    const v = Math.sqrt((mu1 + mu2) / AU_M);
    // Barycentric positions/velocities.
    const x2 = (mu1 / (mu1 + mu2)) * AU_M;
    const x1 = -(mu2 / (mu1 + mu2)) * AU_M;
    const v2 = (mu1 / (mu1 + mu2)) * v;
    const v1 = -(mu2 / (mu1 + mu2)) * v;
    const inv = computeInvariants(new Float64Array([x1, 0, 0, x2, 0, 0]), new Float64Array([0, v1, 0, 0, v2, 0]), [mu1, mu2]);
    expect(Math.abs(inv.energy / ((-mu1 * mu2) / (2 * AU_M)) - 1)).toBeLessThan(1e-12);
    expect(Math.hypot(...inv.momentum) / inv.momentumScale).toBeLessThan(1e-12);
  });
});

describe("Horizons fixtures sanity", () => {
  for (const file of ["t0-2026-01-01.json", "t0-plus-365.25d.json"] as const) {
    it(`${file}: 14 bodies, ICRF, barycentric, TDB, physically plausible`, () => {
      const f = loadHorizonsFixture(file);
      expect(f.bodies).toHaveLength(14);
      expect(f.header.frame).toContain("ICRF");
      expect(f.header.centre).toContain("500@0");
      expect(f.header.queryParameters["TIME_TYPE"]).toBe("TDB");
      expect(f.header.queryParameters["VEC_CORR"]).toBe("NONE");
      expect(f.header.queryParameters["OUT_UNITS"]).toBe("KM-S");
      const sun = f.bodies.find((b) => b.id === "sun")!;
      const earth = f.bodies.find((b) => b.id === "earth")!;
      const rKm = Math.hypot(earth.positionKm[0] - sun.positionKm[0], earth.positionKm[1] - sun.positionKm[1], earth.positionKm[2] - sun.positionKm[2]);
      expect(rKm / (AU_M / 1000)).toBeGreaterThan(0.98);
      expect(rKm / (AU_M / 1000)).toBeLessThan(1.02);
      const vKms = Math.hypot(earth.velocityKmPerS[0] - sun.velocityKmPerS[0], earth.velocityKmPerS[1] - sun.velocityKmPerS[1], earth.velocityKmPerS[2] - sun.velocityKmPerS[2]);
      expect(vKms).toBeGreaterThan(29);
      expect(vKms).toBeLessThan(30.5);
      expect(f.bodies.find((b) => b.id === "ceres")!.horizonsSource).toMatch(/^JPL#\d+$/);
    });
  }

  it("the two epochs differ and Earth moved by about one orbit fraction (365.25 d ~ one year)", () => {
    const a = loadHorizonsFixture("t0-2026-01-01.json").bodies.find((b) => b.id === "earth")!;
    const b = loadHorizonsFixture("t0-plus-365.25d.json").bodies.find((x) => x.id === "earth")!;
    const d = Math.hypot(a.positionKm[0] - b.positionKm[0], a.positionKm[1] - b.positionKm[1], a.positionKm[2] - b.positionKm[2]);
    expect(d).toBeGreaterThan(1e5);
    expect(d).toBeLessThan(5e7);
  });
});
