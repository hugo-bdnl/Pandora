import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { ARCSEC_TO_RAD, AU_M, GM_SUN_M3_PER_S2, OBLIQUITY_J2000_ARCSEC } from "../constants/constants.ts";
import { validateSceneDescription } from "./scene-validation.ts";
import {
  generatePerfScene,
  keplerElementsToIcrfState,
  KUIPER_BELT,
  MAIN_BELT,
  mulberry32,
  PARTICLE_COUNT_MAIN_BELT,
  solveKepler,
  SYNTHETIC_BODY_COUNT,
} from "./synthetic-orbits.ts";
import type { HorizonsT0File } from "./synthetic-orbits.ts";

const T0_FILE = new URL("../../../public/data/perf/horizons-t0.json", import.meta.url);
const t0 = JSON.parse(readFileSync(T0_FILE, "utf8")) as HorizonsT0File;

describe("mulberry32", () => {
  it("is deterministic, in [0, 1), and differs between seeds", () => {
    const a = mulberry32(42);
    const b = mulberry32(42);
    const c = mulberry32(43);
    const xs = Array.from({ length: 1000 }, () => a());
    expect(xs).toEqual(Array.from({ length: 1000 }, () => b()));
    expect(xs.every((x) => x >= 0 && x < 1)).toBe(true);
    expect(xs).not.toEqual(Array.from({ length: 1000 }, () => c()));
    expect(Math.abs(xs.reduce((s, x) => s + x, 0) / 1000 - 0.5)).toBeLessThan(0.05);
  });
});

describe("Kepler elements -> ICRF state", () => {
  it("solveKepler satisfies Kepler's equation", () => {
    for (const e of [0, 0.2, 0.9]) {
      for (const M of [0.1, 1, 3, 6]) {
        const E = solveKepler(M, e);
        expect(Math.abs(E - e * Math.sin(E) - M)).toBeLessThan(1e-13);
      }
    }
  });

  it("round-trips a, e (vis-viva and angular momentum) and inclination to the ecliptic", () => {
    const el = { aM: 2.7 * AU_M, eccentricity: 0.15, inclinationRad: 0.2, nodeRad: 1.1, argPeriRad: 2.2, meanAnomalyRad: 3.3 };
    const { positionM: r, velocityMPerS: v } = keplerElementsToIcrfState(el, GM_SUN_M3_PER_S2);
    const rn = Math.hypot(...r);
    const v2 = v[0] ** 2 + v[1] ** 2 + v[2] ** 2;
    const a = 1 / (2 / rn - v2 / GM_SUN_M3_PER_S2);
    expect(Math.abs(a / el.aM - 1)).toBeLessThan(1e-12);
    const h: [number, number, number] = [r[1] * v[2] - r[2] * v[1], r[2] * v[0] - r[0] * v[2], r[0] * v[1] - r[1] * v[0]];
    const hn = Math.hypot(...h);
    const e = Math.sqrt(1 - hn ** 2 / (GM_SUN_M3_PER_S2 * a));
    expect(Math.abs(e - el.eccentricity)).toBeLessThan(1e-12);
    // Inclination to the ecliptic: rotate the angular momentum back by the obliquity.
    const eps = OBLIQUITY_J2000_ARCSEC * ARCSEC_TO_RAD;
    const hz = -h[1] * Math.sin(eps) + h[2] * Math.cos(eps);
    expect(Math.abs(Math.acos(hz / hn) - el.inclinationRad)).toBeLessThan(1e-12);
  });
});

describe("generatePerfScene (spec 001 section 4)", () => {
  const r1 = generatePerfScene(t0, "r1");
  const bench = generatePerfScene(t0, "bench");

  it("r1 has the 14 Horizons bodies and 10^4 particles; bench adds 286 synthetic bodies", () => {
    expect(r1.scene.bodies).toHaveLength(14);
    expect(bench.scene.bodies).toHaveLength(14 + SYNTHETIC_BODY_COUNT);
    expect(r1.scene.particles.count).toBe(10_000);
    expect(bench.scene.particles.count).toBe(10_000);
    expect(r1.scene.primaryIndex).toBe(0);
    expect(r1.scene.seed).toBe(bench.scene.seed);
    expect(r1.scene.epochTdbS).toBe(t0.epochTdbS);
    expect(r1.scene.epochTdbS).toBe(820_497_600);
  });

  it("both scenes are valid scenes and the first 14 bodies are the Horizons state, bit for bit", () => {
    expect(() => validateSceneDescription(r1.scene)).not.toThrow();
    expect(() => validateSceneDescription(bench.scene)).not.toThrow();
    for (let i = 0; i < 14; i++) {
      expect(bench.scene.bodies[i]!.positionM).toEqual(t0.bodies[i]!.positionM);
      expect(bench.scene.bodies[i]!.velocityMPerS).toEqual(t0.bodies[i]!.velocityMPerS);
      expect(bench.scene.bodies[i]!.gmM3PerS2).toBe(t0.bodies[i]!.gmM3PerS2);
    }
  });

  it("is deterministic and the particles are identical in both scenes", () => {
    const again = generatePerfScene(t0, "bench");
    expect(again.scene).toEqual(bench.scene);
    expect(bench.scene.particles).toEqual(r1.scene.particles);
    expect(generatePerfScene(t0, "r1", 7).scene.particles.positionM).not.toEqual(r1.scene.particles.positionM);
  });

  it("particle orbits respect the populations: 8000 main belt (2.1-3.3 au), 2000 Kuiper (30-50 au), e <= 0.2, i <= 15 deg", () => {
    const sun = t0.bodies[0]!;
    const { positionM, velocityMPerS } = r1.scene.particles;
    const eps = OBLIQUITY_J2000_ARCSEC * ARCSEC_TO_RAD;
    for (let k = 0; k < 10_000; k += 7) {
      const r = [0, 1, 2].map((c) => positionM[3 * k + c]! - sun.positionM[c]!) as [number, number, number];
      const v = [0, 1, 2].map((c) => velocityMPerS[3 * k + c]! - sun.velocityMPerS[c]!) as [number, number, number];
      const rn = Math.hypot(...r);
      const a = 1 / (2 / rn - (v[0] ** 2 + v[1] ** 2 + v[2] ** 2) / GM_SUN_M3_PER_S2);
      const h = [r[1] * v[2] - r[2] * v[1], r[2] * v[0] - r[0] * v[2], r[0] * v[1] - r[1] * v[0]];
      const hn = Math.hypot(...h);
      const e = Math.sqrt(Math.max(0, 1 - hn ** 2 / (GM_SUN_M3_PER_S2 * a)));
      const inc = Math.acos((-h[1]! * Math.sin(eps) + h[2]! * Math.cos(eps)) / hn);
      const pop = k < PARTICLE_COUNT_MAIN_BELT ? MAIN_BELT : KUIPER_BELT;
      expect(a / AU_M).toBeGreaterThanOrEqual(pop.semiMajorAxisAu[0] * (1 - 1e-9));
      expect(a / AU_M).toBeLessThanOrEqual(pop.semiMajorAxisAu[1] * (1 + 1e-9));
      expect(e).toBeLessThanOrEqual(pop.eccentricityMax + 1e-9);
      expect(inc).toBeLessThanOrEqual((pop.inclinationMaxDeg * Math.PI) / 180 + 1e-9);
    }
  });

  it("synthetic bodies have masses in [1e17, 1e20] kg (GM/G) and positive radii", () => {
    const G = 6.6743e-11;
    for (const b of bench.scene.bodies.slice(14)) {
      const mass = b.gmM3PerS2 / G;
      expect(mass).toBeGreaterThanOrEqual(1e17 * (1 - 1e-12));
      expect(mass).toBeLessThanOrEqual(1e20 * (1 + 1e-12));
      expect(b.radiusM).toBeGreaterThan(1e3);
    }
    expect(new Set(bench.scene.bodies.map((b) => b.id)).size).toBe(300);
  });
});
