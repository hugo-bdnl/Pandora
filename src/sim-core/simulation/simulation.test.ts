import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { SceneDescription } from "../../contracts/index.ts";
import { DEFAULT_EPS, particleFloatOffset, SCENE_FORMAT_VERSION, stateFrameFloatCount } from "../../contracts/index.ts";
import { JULIAN_YEAR_S, PARTICLE_DT_MAX_S } from "../constants/constants.ts";
import { resolveSimulationOptions, SceneInvalidError, Simulation, SimulationCore } from "./simulation.ts";

// Tolerances: docs/physics/tolerances.md. TOL-15: Newton only, 14 bodies, 10 years (provisional).
const TOL_15_CONSERVATION_10Y = 1e-13;
// CA-16: expected steps per year 286 +- 25 % (REBOUND reference, validation.md).
const CA16_STEPS_PER_YEAR: readonly [number, number] = [229, 358];
// TOL-35 (D4, particles B/C vs A, no close encounter) is 1 km at +100 years; the 1-year bound used here is
// a 3 orders of magnitude tighter fraction of it, checked only for the order of magnitude of the interpolation error.
const D4_ONE_YEAR_BOUND_M = 10;

function loadScene(name: string): SceneDescription {
  return JSON.parse(readFileSync(new URL(`../../../public/data/perf/scene-${name}.json`, import.meta.url), "utf8")) as SceneDescription;
}

const r1 = loadScene("r1");

/** First `count` particles of the scene, optionally without particles at all and with other body subsets. */
function withParticles(scene: SceneDescription, count: number): SceneDescription {
  return {
    ...scene,
    particles: {
      count,
      positionM: scene.particles.positionM.slice(0, 3 * count),
      velocityMPerS: scene.particles.velocityMPerS.slice(0, 3 * count),
      gmM3PerS2: scene.particles.gmM3PerS2.slice(0, count),
    },
  };
}

function hash(frame: { massivePositionM: Float64Array; massiveVelocityMPerS: Float64Array; particlePositionM: Float64Array; particleVelocityMPerS: Float64Array; tTdbS: number }): string {
  // FNV-1a over the raw bytes of every array and of t.
  let h = 0xcbf29ce484222325n;
  const mix = (a: Float64Array): void => {
    for (const byte of new Uint8Array(a.buffer, a.byteOffset, a.byteLength)) {
      h ^= BigInt(byte);
      h = (h * 0x100000001b3n) & 0xffffffffffffffffn;
    }
  };
  mix(Float64Array.of(frame.tTdbS));
  mix(frame.massivePositionM);
  mix(frame.massiveVelocityMPerS);
  mix(frame.particlePositionM);
  mix(frame.particleVelocityMPerS);
  return h.toString(16);
}

describe("resolveSimulationOptions (boundary validation)", () => {
  it("applies defaults: eps 1e-9, 1PN on, k = 1", () => {
    expect(resolveSimulationOptions({ mode: "B" })).toEqual({ mode: "B", k: 1, eps: DEFAULT_EPS, pn: true });
  });

  it("keeps explicit values", () => {
    expect(resolveSimulationOptions({ mode: "C", k: 9, eps: 1e-7, pn: false })).toEqual({ mode: "C", k: 9, eps: 1e-7, pn: false });
  });

  it("forces k to 1 unless mode C, but still rejects an invalid k", () => {
    expect(resolveSimulationOptions({ mode: "B", k: 4 }).k).toBe(1);
    expect(resolveSimulationOptions({ mode: "A", k: 4 }).k).toBe(1);
    expect(resolveSimulationOptions({ mode: "C", k: 4 }).k).toBe(4);
    expect(() => resolveSimulationOptions({ mode: "B", k: 0 })).toThrow(RangeError);
  });

  it("rejects invalid values explicitly (no silent default)", () => {
    expect(() => resolveSimulationOptions({ mode: "D" as never })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "C", k: 0 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "C", k: 1.5 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: 0 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: Number.NaN })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: Number.POSITIVE_INFINITY })).toThrow(RangeError);
  });
});

describe("Simulation.create (I2)", () => {
  const empty: SceneDescription = {
    formatVersion: SCENE_FORMAT_VERSION,
    name: "empty",
    epochTdbS: 0,
    seed: 0,
    primaryIndex: -1,
    bodies: [],
    particles: { count: 0, positionM: [], velocityMPerS: [], gmM3PerS2: [] },
  };

  it("validates options first, then the scene (SceneInvalidError)", () => {
    expect(() => Simulation.create(empty, { mode: "Z" as never })).toThrow(RangeError);
    expect(() => Simulation.create({ ...empty, formatVersion: 2 as never }, { mode: "B" })).toThrow(SceneInvalidError);
    expect(() => Simulation.create({ ...r1, primaryIndex: 99 }, { mode: "B" })).toThrow(SceneInvalidError);
    expect(() => Simulation.create({ ...r1, particles: { ...r1.particles, count: 3 } }, { mode: "B" })).toThrow(SceneInvalidError);
    const bad = { ...r1, bodies: [{ ...r1.bodies[0]!, gmM3PerS2: -1 }, ...r1.bodies.slice(1)] };
    expect(() => Simulation.create(bad, { mode: "B" })).toThrow(SceneInvalidError);
  });

  it("exposes ids, counts and the epoch before any step", () => {
    const sim = Simulation.create(withParticles(r1, 5), { mode: "B" });
    expect(sim.bodyIds).toHaveLength(14);
    expect(sim.bodyIds[0]).toBe("sun");
    expect(sim.particleCount).toBe(5);
    expect(sim.tTdbS).toBe(r1.epochTdbS);
    expect(sim.stepCount).toBe(0);
    const f = sim.frame();
    expect(f.tTdbS).toBe(r1.epochTdbS);
    expect(Array.from(f.massivePositionM.slice(0, 3))).toEqual([...r1.bodies[0]!.positionM]);
    expect(Array.from(f.particlePositionM.slice(0, 3))).toEqual(r1.particles.positionM.slice(0, 3));
  });

  it("rejects non-finite advance targets", () => {
    const sim = Simulation.create(withParticles(r1, 0), { mode: "B" });
    expect(() => sim.advanceTo(Number.NaN)).toThrow(RangeError);
    expect(() => sim.advanceTo(Number.POSITIVE_INFINITY)).toThrow(RangeError);
  });
});

describe("Simulation: 14 massive bodies from the Horizons T0 state (CA-13 / CA-16 flavour)", () => {
  it("Newton only, 10 years: relative energy and angular-momentum drift <= TOL-15", () => {
    const scene = withParticles(r1, 0);
    const sim = Simulation.create(scene, { mode: "B", pn: false });
    const gm = scene.bodies.map((b) => b.gmM3PerS2);
    const invariants = (): { e: number; l: [number, number, number] } => {
      const f = sim.frame();
      let kinetic = 0;
      let potential = 0;
      const l: [number, number, number] = [0, 0, 0];
      for (let i = 0; i < gm.length; i++) {
        const [x, y, z] = [f.massivePositionM[3 * i]!, f.massivePositionM[3 * i + 1]!, f.massivePositionM[3 * i + 2]!];
        const [vx, vy, vz] = [f.massiveVelocityMPerS[3 * i]!, f.massiveVelocityMPerS[3 * i + 1]!, f.massiveVelocityMPerS[3 * i + 2]!];
        kinetic += 0.5 * gm[i]! * (vx * vx + vy * vy + vz * vz);
        l[0] += gm[i]! * (y * vz - z * vy);
        l[1] += gm[i]! * (z * vx - x * vz);
        l[2] += gm[i]! * (x * vy - y * vx);
        for (let j = i + 1; j < gm.length; j++) {
          const d = Math.hypot(f.massivePositionM[3 * j]! - x, f.massivePositionM[3 * j + 1]! - y, f.massivePositionM[3 * j + 2]! - z);
          potential -= (gm[i]! * gm[j]!) / d;
        }
      }
      return { e: kinetic + potential, l };
    };
    const start = invariants();
    let maxDe = 0;
    let maxDl = 0;
    const lNorm = Math.hypot(...start.l);
    for (let k = 1; k <= 100; k++) {
      sim.advanceTo(scene.epochTdbS + (k * 0.1 * JULIAN_YEAR_S));
      const now = invariants();
      maxDe = Math.max(maxDe, Math.abs(now.e / start.e - 1));
      maxDl = Math.max(maxDl, Math.hypot(now.l[0] - start.l[0], now.l[1] - start.l[1], now.l[2] - start.l[2]) / lNorm);
    }
    expect(maxDe).toBeLessThanOrEqual(TOL_15_CONSERVATION_10Y);
    expect(maxDl).toBeLessThanOrEqual(TOL_15_CONSERVATION_10Y);
    expect(sim.stepCount / 10).toBeGreaterThan(CA16_STEPS_PER_YEAR[0]);
    expect(sim.stepCount / 10).toBeLessThan(CA16_STEPS_PER_YEAR[1]);
  });

  it("with the 1PN term, one year still takes 229..358 steps (CA-16)", () => {
    const sim = Simulation.create(withParticles(r1, 0), { mode: "B" });
    sim.advanceTo(r1.epochTdbS + JULIAN_YEAR_S);
    expect(sim.stepCount).toBeGreaterThan(CA16_STEPS_PER_YEAR[0]);
    expect(sim.stepCount).toBeLessThan(CA16_STEPS_PER_YEAR[1]);
    expect(sim.iterationCount / sim.stepCount).toBeGreaterThanOrEqual(2);
    expect(sim.forceEvalCount).toBeGreaterThan(7 * sim.iterationCount);
  });
});

describe("Simulation: determinism and slicing (CA-15 flavour, 300 particles)", () => {
  const scene = withParticles(r1, 300);
  const spanS = 0.25 * JULIAN_YEAR_S;

  it("one call, 60 slices and 600 slices give bit-identical states and the same step count", () => {
    const run = (slices: number): { h: string; steps: number } => {
      const sim = Simulation.create(scene, { mode: "B" });
      for (let s = 1; s <= slices; s++) sim.advanceTo(scene.epochTdbS + (spanS * s) / slices);
      return { h: hash(sim.frame()), steps: sim.stepCount };
    };
    const a = run(1);
    expect(run(60)).toEqual(a);
    expect(run(600)).toEqual(a);
  });

  it("two identical runs are bit-identical in every mode", () => {
    for (const mode of ["A", "B", "C"] as const) {
      const run = (): string => {
        const sim = Simulation.create(withParticles(r1, 40), { mode, k: 3 });
        sim.advanceTo(scene.epochTdbS + 0.05 * JULIAN_YEAR_S);
        return hash(sim.frame());
      };
      expect(run()).toBe(run());
    }
  });

  it("mode C is bit-identical for k = 1, 2 and 9 (D5 / CA-22 flavour) and equal to mode B", () => {
    const run = (mode: "B" | "C", k: number): string => {
      const sim = Simulation.create(scene, { mode, k });
      sim.advanceTo(scene.epochTdbS + spanS);
      return hash(sim.frame());
    };
    const b = run("B", 1);
    for (const k of [1, 2, 9]) expect(run("C", k)).toBe(b);
  });
});

describe("Simulation: modes A and B agree (D4 flavour)", () => {
  it("100 particles, 1 year, no close encounter: position difference between A and B is far below the TOL-35 scale", () => {
    const scene = withParticles(r1, 100);
    const a = Simulation.create(scene, { mode: "A" });
    const b = Simulation.create(scene, { mode: "B" });
    const t = scene.epochTdbS + JULIAN_YEAR_S;
    a.advanceTo(t);
    b.advanceTo(t);
    // The two step sequences differ: compare at the same instant, reached by a hard synchronisation of both.
    a.hardSync(t, { resetPredictor: false });
    b.hardSync(t, { resetPredictor: false });
    expect(a.tTdbS).toBe(t);
    expect(b.tTdbS).toBe(t);
    const da = a.frame();
    const db = b.frame();
    let maxMassive = 0;
    for (let i = 0; i < da.massivePositionM.length; i++) maxMassive = Math.max(maxMassive, Math.abs(da.massivePositionM[i]! - db.massivePositionM[i]!));
    let maxParticle = 0;
    for (let i = 0; i < da.particlePositionM.length; i++) maxParticle = Math.max(maxParticle, Math.abs(da.particlePositionM[i]! - db.particlePositionM[i]!));
    expect(maxMassive).toBeLessThan(D4_ONE_YEAR_BOUND_M);
    expect(maxParticle).toBeLessThan(D4_ONE_YEAR_BOUND_M);
  });
});

describe("Simulation: modes A and B agree through a tight encounter (D4 flavour, sub-stepping)", () => {
  it("a particle bound to Jupiter at 3e8 m (~1000 particle steps in 30 days against 26 massive steps): A and B stay within 1 m", () => {
    const jupiter = r1.bodies.find((b) => b.id === "jupiter")!;
    const radius = 3e8;
    const vOrbit = Math.sqrt(jupiter.gmM3PerS2 / radius);
    const scene: SceneDescription = {
      ...r1,
      particles: {
        count: 1,
        positionM: [jupiter.positionM[0] + radius, jupiter.positionM[1], jupiter.positionM[2]],
        velocityMPerS: [jupiter.velocityMPerS[0], jupiter.velocityMPerS[1] + vOrbit, jupiter.velocityMPerS[2]],
        gmM3PerS2: [1],
      },
    };
    const a = Simulation.create(scene, { mode: "A" });
    const b = Simulation.create(scene, { mode: "B" });
    const t = scene.epochTdbS + 30 * 86_400;
    a.advanceTo(t);
    b.advanceTo(t);
    // Many more A massive steps than B ones: in A the particle drives the global step (EF-03 is not met by A).
    expect(a.stepCount).toBeGreaterThan(10 * b.stepCount);
    a.hardSync(t, { resetPredictor: false });
    b.hardSync(t, { resetPredictor: false });
    const fa = a.frame();
    const fb = b.frame();
    expect(Math.hypot(fa.particlePositionM[0]! - fb.particlePositionM[0]!, fa.particlePositionM[1]! - fb.particlePositionM[1]!, fa.particlePositionM[2]! - fb.particlePositionM[2]!)).toBeLessThan(1);
    let massive = 0;
    for (let i = 0; i < fa.massivePositionM.length; i++) massive = Math.max(massive, Math.abs(fa.massivePositionM[i]! - fb.massivePositionM[i]!));
    expect(massive).toBeLessThan(1);
  });
});

describe("Simulation: blocks (D21, ADR-0009)", () => {
  const scene100 = withParticles(r1, 100);

  it("r1, 1 year: 10-16 particle sub-steps per year and per particle, at most 30 force evaluations per sub-step, none above dt_max (CA-17)", () => {
    const sim = Simulation.create(scene100, { mode: "B" });
    sim.advanceTo(scene100.epochTdbS + JULIAN_YEAR_S);
    const years = ((sim as SimulationCore).validatedTimeTdbS - scene100.epochTdbS) / JULIAN_YEAR_S;
    const perYearPerParticle = sim.particleStepCount / 100 / years;
    expect(perYearPerParticle).toBeGreaterThan(10);
    expect(perYearPerParticle).toBeLessThan(16);
    expect(sim.particleForceEvalCount / sim.particleStepCount).toBeLessThanOrEqual(30);
    expect((sim as SimulationCore).particleMaxSubstepS).toBeLessThanOrEqual(PARTICLE_DT_MAX_S);
  });

  it("the massive integrator runs ahead of the validated time by less than a block plus a step; the ring stays small", () => {
    const sim = Simulation.create(scene100, { mode: "B" }) as SimulationCore;
    sim.advanceTo(scene100.epochTdbS + 0.5 * JULIAN_YEAR_S);
    expect(sim.tTdbS).toBe(scene100.epochTdbS + 0.5 * JULIAN_YEAR_S);
    expect(sim.validatedTimeTdbS - scene100.epochTdbS).toBe(Math.ceil((0.5 * JULIAN_YEAR_S) / PARTICLE_DT_MAX_S) * PARTICLE_DT_MAX_S);
    expect(sim.validatedLagS).toBeGreaterThanOrEqual(0);
    expect(sim.validatedLagS).toBeLessThan(5 * 86_400);
    expect(sim.ringLength).toBeGreaterThan(0);
    expect(sim.ringLength).toBeLessThan(80);
  });

  it("slicing independence of the particle sub-steps: the same count in 1 / 60 / 3600 slices, modes B and C (CA-15)", () => {
    const span = 0.2 * JULIAN_YEAR_S;
    const run = (mode: "B" | "C", slices: number): { h: string; sub: number; evals: number } => {
      const sim = Simulation.create(scene100, { mode, k: 2 });
      for (let s = 1; s <= slices; s++) sim.advanceTo(scene100.epochTdbS + (span * s) / slices);
      return { h: hash(sim.frame()), sub: sim.particleStepCount, evals: sim.particleForceEvalCount };
    };
    const ref = run("B", 1);
    expect(run("B", 60)).toEqual(ref);
    expect(run("B", 3600)).toEqual(ref);
    expect(run("C", 3600)).toEqual(ref);
  });

  it("a hard synchronisation lands exactly on its instant, in every mode, and the run continues", () => {
    for (const mode of ["A", "B", "C"] as const) {
      const sim = Simulation.create(withParticles(r1, 30), { mode, k: 2 });
      const tS = r1.epochTdbS + 70.3 * 86_400;
      sim.advanceTo(r1.epochTdbS + 65 * 86_400);
      sim.hardSync(tS, { resetPredictor: true });
      expect(sim.tTdbS).toBe(tS);
      expect(sim.frame().tTdbS).toBe(tS);
      sim.advanceTo(tS + 100 * 86_400);
      expect(sim.tTdbS).toBeGreaterThanOrEqual(tS + 100 * 86_400);
      if (mode !== "A") expect((sim as SimulationCore).validatedTimeTdbS - tS).toBe(Math.ceil((100 * 86_400) / PARTICLE_DT_MAX_S) * PARTICLE_DT_MAX_S);
    }
  });

  it("the result of a hard synchronisation does not depend on how far the simulation had already advanced (B, C)", () => {
    const tS = r1.epochTdbS + 70.3 * 86_400;
    const run = (mode: "B" | "C", before: number | null): string => {
      const sim = Simulation.create(withParticles(r1, 40), { mode, k: 3 });
      if (before !== null) sim.advanceTo(r1.epochTdbS + before * 86_400);
      sim.hardSync(tS, { resetPredictor: true });
      sim.advanceTo(tS + 90 * 86_400);
      return hash(sim.frame());
    };
    const direct = run("B", null);
    expect(run("B", 65)).toBe(direct);
    expect(run("B", 69.9)).toBe(direct);
    expect(run("B", 10)).toBe(direct);
    expect(run("C", 65)).toBe(direct);
  });

  it("a hard synchronisation inside the massive step that spans a block start does not depend on the slicing of advanceTo (R-m1)", () => {
    // The cut replaces the massive step that contains tS, which starts before the block boundary B (a step of days spans it).
    // Advancing to tS first makes the block [B, B + H) the last one; advancing only to B leaves [B - H, B): the particles must
    // restart from a state computed with unchanged polynomials in both cases.
    const boundary = r1.epochTdbS + 3 * PARTICLE_DT_MAX_S;
    const tS = boundary + 1;
    // Particles in orbit around the Earth (4e7 to 1.6e8 m): sensitive to the Earth's polynomial at the 1e-10 level.
    const earth = r1.bodies.findIndex((b) => b.id === "earth");
    const around = (count: number): SceneDescription => {
      const positionM = new Float64Array(3 * count);
      const velocityMPerS = new Float64Array(3 * count);
      const e = r1.bodies[earth]!;
      for (let i = 0; i < count; i++) {
        const d = (1 + i) * 4e7;
        const speed = Math.sqrt(3.986004418e14 / d);
        positionM.set([e.positionM[0]! + d, e.positionM[1]!, e.positionM[2]!], 3 * i);
        velocityMPerS.set([e.velocityMPerS[0]!, e.velocityMPerS[1]! + speed, e.velocityMPerS[2]!], 3 * i);
      }
      return { ...r1, particles: { count, positionM: Array.from(positionM), velocityMPerS: Array.from(velocityMPerS), gmM3PerS2: new Array<number>(count).fill(0) } };
    };
    const run = (mode: "B" | "C", before: number): string => {
      const sim = Simulation.create(around(8), { mode, k: 2 });
      sim.advanceTo(before);
      sim.hardSync(tS, { resetPredictor: true });
      sim.advanceTo(tS + 90 * 86_400);
      return hash(sim.frame());
    };
    const direct = run("B", tS);
    expect(run("B", boundary)).toBe(direct);
    expect(run("B", boundary - 5 * 86_400)).toBe(direct);
    expect(run("B", boundary + 20 * 86_400)).toBe(direct);
    expect(run("C", boundary)).toBe(direct);
  });

  it("exposes massiveTimeTdbS and validatedTimeTdbS on the interface: A has one time, B and C have the massive integrator ahead of t_V", () => {
    const a: Simulation = Simulation.create(withParticles(r1, 3), { mode: "A" });
    a.advanceTo(r1.epochTdbS + 10 * 86_400);
    expect(a.massiveTimeTdbS).toBe(a.validatedTimeTdbS);
    expect(a.massiveTimeTdbS).toBeGreaterThanOrEqual(r1.epochTdbS + 10 * 86_400);
    const b: Simulation = Simulation.create(withParticles(r1, 3), { mode: "B" });
    expect(b.massiveTimeTdbS).toBe(r1.epochTdbS);
    expect(b.validatedTimeTdbS).toBe(r1.epochTdbS);
    b.advanceTo(r1.epochTdbS + 10 * 86_400);
    expect(b.validatedTimeTdbS).toBe(r1.epochTdbS + PARTICLE_DT_MAX_S);
    expect(b.massiveTimeTdbS).toBeGreaterThanOrEqual(b.validatedTimeTdbS);
  });

  it("resetPredictor resets the massive predictor too (as in A): bodies and particles agree with the unreset run to the integration accuracy", () => {
    const tS = r1.epochTdbS + 100 * 86_400;
    const run = (reset: boolean): ReturnType<Simulation["frame"]> => {
      const sim = Simulation.create(withParticles(r1, 50), { mode: "B" });
      sim.advanceTo(tS - 3 * 86_400);
      sim.hardSync(tS, { resetPredictor: reset });
      sim.advanceTo(tS + 200 * 86_400);
      return sim.frame();
    };
    const keep = run(false);
    const reset = run(true);
    expect(hash(keep)).not.toBe(hash(reset)); // the massive integrator restarts from "first step": not bit-identical
    const maxDiff = (a: Float64Array, b: Float64Array): number => a.reduce((m, v, i) => Math.max(m, Math.abs(v - b[i]!)), 0);
    expect(maxDiff(keep.massivePositionM, reset.massivePositionM)).toBeLessThan(1e3);
    expect(maxDiff(keep.particlePositionM, reset.particlePositionM)).toBeLessThan(1e3);
  });

  it("refuses a synchronisation before the start of the last block, and a malformed call", () => {
    const sim = Simulation.create(withParticles(r1, 5), { mode: "B" });
    sim.advanceTo(r1.epochTdbS + 100 * 86_400);
    expect(() => sim.hardSync(r1.epochTdbS + 10 * 86_400, { resetPredictor: false })).toThrow(RangeError);
    expect(() => sim.hardSync(Number.NaN, { resetPredictor: false })).toThrow(RangeError);
    expect(() => sim.hardSync(r1.epochTdbS + 120 * 86_400, {} as never)).toThrow(TypeError);
  });

  it("hard synchronisation at the epoch is accepted and leaves the state; frame(t) is valid for particles right after advanceTo(t)", () => {
    const sim = Simulation.create(withParticles(r1, 5), { mode: "B" });
    const before = hash(sim.frame());
    sim.hardSync(r1.epochTdbS, { resetPredictor: true });
    expect(hash(sim.frame())).toBe(before);
    const t = r1.epochTdbS + 50 * 86_400;
    sim.advanceTo(t);
    const f = sim.frame(t);
    expect(f.tTdbS).toBe(t);
    expect(f.particlePositionM.every(Number.isFinite)).toBe(true);
  });
});

describe("Simulation: frame sampling", () => {
  it("frameInto equals frame(t) packed in the StateFrame layout, inside the last step, in modes A and B", () => {
    for (const mode of ["A", "B"] as const) {
      const scene = withParticles(r1, 20);
      const sim = Simulation.create(scene, { mode });
      expect(() => sim.frameInto(scene.epochTdbS + 1, new Float64Array(stateFrameFloatCount(14, 20)))).toThrow(RangeError);
      const out0 = new Float64Array(stateFrameFloatCount(14, 20));
      sim.frameInto(scene.epochTdbS, out0);
      expect(out0[particleFloatOffset(14, 0)]).toBe(scene.particles.positionM[0]);
      sim.advanceTo(scene.epochTdbS + 30 * 86_400);
      const core = sim as SimulationCore;
      const tEnd = core.tTdbS;
      const t = tEnd - 0.4 * 86_400;
      const out = new Float64Array(stateFrameFloatCount(14, 20));
      sim.frameInto(t, out);
      const f = sim.frame(t);
      for (let i = 0; i < 14; i++) {
        for (let c = 0; c < 3; c++) {
          expect(out[6 * i + c]).toBe(f.massivePositionM[3 * i + c]);
          expect(out[6 * i + 3 + c]).toBe(f.massiveVelocityMPerS[3 * i + c]);
        }
      }
      for (let k = 0; k < 20; k++) for (let c = 0; c < 3; c++) expect(out[particleFloatOffset(14, k) + c]).toBe(f.particlePositionM[3 * k + c]);
      expect(() => sim.frameInto(core.validatedTimeTdbS + 1e5, out)).toThrow(RangeError);
      expect(() => sim.frameInto(t, new Float64Array(10))).toThrow(RangeError);
    }
  });

  // The dense time h = (t - t0) / dt is rounded: ulp(t) ~ 1.2e-7 s x 5e4 m/s (Mercury) ~ 6 mm. Bound: 2 cm.
  const roundingBoundM = (_x: number): number => 2e-2;
  it("frame(t) and frame() agree at the end of the last step to rounding", () => {
    const sim = Simulation.create(withParticles(r1, 10), { mode: "B" });
    sim.advanceTo(r1.epochTdbS + 20 * 86_400);
    const end = sim.frame();
    const dense = sim.frame(sim.tTdbS);
    for (let i = 0; i < end.massivePositionM.length; i++) expect(Math.abs(end.massivePositionM[i]! - dense.massivePositionM[i]!)).toBeLessThan(roundingBoundM(end.massivePositionM[i]!));
    for (let i = 0; i < end.particlePositionM.length; i++) expect(Math.abs(end.particlePositionM[i]! - dense.particlePositionM[i]!)).toBeLessThan(roundingBoundM(end.particlePositionM[i]!));
  });
});
