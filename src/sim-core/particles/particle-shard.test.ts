import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { MassiveStepPolynomial, SceneDescription } from "../../contracts/index.ts";
import { AU_M, DAY_S, GM_SUN_M3_PER_S2, PARTICLE_DT_MAX_S } from "../constants/constants.ts";
import { Ias15Integrator } from "../integrators/ias15.ts";
import { IAS15_H } from "../integrators/ias15-coefficients.ts";
import { levelStepS } from "./block-grid.ts";
import { ParticleInsideBodyError } from "./encounter-limiter.ts";
import { ParticleShard } from "./particle-shard.ts";
import type { ParticleShardConfig, SubstepInfo } from "./particle-shard.ts";
import { TestParticlePropagator } from "./test-particle-propagator.ts";

// Tolerances: docs/physics/tolerances.md. TOL-17 (Kepler, e > 0, provisional) applies to the particle scheme too
// (modele-dynamique.md: same eps, PRS23, iteration and compensated summation as the massive IAS15).
const TOL_17_KEPLER_ECCENTRIC = 1e-8;
const MU = GM_SUN_M3_PER_S2;
const A = AU_M;
const N = Math.sqrt(MU / (A * A * A));
const PERIOD_S = (2 * Math.PI) / N;
const H = PARTICLE_DT_MAX_S;

/** Sun at the origin and a massless "planet" at 0.3 au on a circular orbit: gives the massive integrator a regular step. */
function massiveSystem(): Ias15Integrator {
  const it = new Ias15Integrator({ eps: 1e-9, pn: false });
  const r = 0.3 * A;
  // Placed on +y so that it never coincides with the test particles, which start on +x.
  it.reset({
    tTdbS: 0,
    positionM: new Float64Array([0, 0, 0, 0, r, 0]),
    velocityMPerS: new Float64Array([0, 0, 0, -Math.sqrt(MU / r), 0, 0]),
    gmM3PerS2: new Float64Array([MU, 0]),
    primaryIndex: 0,
  });
  return it;
}

/** Particle at perihelion of a = 1 au, eccentricity e, orbit in the x-y plane. */
function keplerParticle(e: number, aAu = 1): { x: number[]; v: number[] } {
  const a = aAu * A;
  const rp = a * (1 - e);
  return { x: [rp, 0, 0], v: [0, Math.sqrt((MU * (1 + e)) / rp), 0] };
}

function keplerXY(e: number, tS: number): [number, number] {
  const M = N * tS;
  let E = e < 0.8 ? M : Math.PI;
  for (let i = 0; i < 100; i++) {
    const dE = (E - e * Math.sin(E) - M) / (1 - e * Math.cos(E));
    E -= dE;
    if (Math.abs(dE) < 1e-15) break;
  }
  return [A * (Math.cos(E) - e), A * Math.sqrt(1 - e * e) * Math.sin(E)];
}

function shardConfig(extra: Partial<ParticleShardConfig> = {}): ParticleShardConfig {
  return { massiveCount: 2, gmM3PerS2: new Float64Array([MU, 0]), primaryIndex: 0, eps: 1e-9, pn: false, gridOriginTdbS: 0, ...extra };
}

function makeShard(extra: Partial<ParticleShardConfig> = {}): ParticleShard {
  return new ParticleShard(shardConfig(extra));
}

interface Feeder {
  push(poly: MassiveStepPolynomial): void;
}

/** Steps the massive integrator until it covers `tEnd` and pushes every polynomial to the shard(s). */
function feed(it: Ias15Integrator, target: Feeder, tEnd: number): void {
  while (it.timeTdbS < tEnd) {
    it.step();
    target.push(it.livePolynomial());
  }
}

function asFeeder(s: ParticleShard | TestParticlePropagator): Feeder {
  return { push: (p) => s.pushPolynomial(p) };
}

/** Runs `blocks` blocks of dt_max from the current state of `shard`. */
function runBlocks(it: Ias15Integrator, shard: ParticleShard, blocks: number, startBlock = 0): void {
  for (let m = startBlock; m < startBlock + blocks; m++) {
    feed(it, asFeeder(shard), shard.gridOriginTdbS + (m + 1) * shard.dtMaxS);
    shard.runBlock(m);
  }
}

function positions(shard: ParticleShard): Float64Array {
  const out = new Float64Array(3 * shard.particleCount);
  shard.positionInto(out, 0);
  return out;
}

function expectBitIdentical(a: Float64Array, b: Float64Array): void {
  expect(a.length).toBe(b.length);
  for (let i = 0; i < a.length; i++) expect(Object.is(a[i], b[i]), `index ${i}: ${a[i]} vs ${b[i]}`).toBe(true);
}

describe("ParticleShard: single-particle IAS15 on the dense output of the massive bodies, dyadic blocks (ADR-0009)", () => {
  it("Kepler e = 0.5: error against Kepler's equation after 20 periods <= TOL-17", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, Math.ceil((20 * PERIOD_S) / H));
    const t = shard.validatedTimeTdbS;
    const out = positions(shard);
    const [kx, ky] = keplerXY(0.5, t);
    expect(Math.hypot(out[0]! - kx, out[1]! - ky, out[2]!) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
  });

  it("e = 0.97 (perihelion steps of hours, aphelion steps of the cap): <= TOL-17 and many sub-steps per block near perihelion", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.97);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, Math.ceil((6 * PERIOD_S) / H));
    const out = positions(shard);
    const [kx, ky] = keplerXY(0.97, shard.validatedTimeTdbS);
    expect(Math.hypot(out[0]! - kx, out[1]! - ky, out[2]!) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
    expect(shard.maxSubstepS).toBeLessThanOrEqual(H);
    expect(shard.stepCount).toBeGreaterThan(it.state().stepCount / 5);
  });

  it("applies the cap dtMaxS (D21 review reserve 2): with 4 d no sub-step exceeds 4 d, with 32 d the same orbit takes longer ones", () => {
    const capS = 4 * DAY_S;
    const run = (dtMaxS: number): ParticleShard => {
      const it = massiveSystem();
      const shard = makeShard({ dtMaxS });
      const p = keplerParticle(0);
      shard.load(new Float64Array(p.x), new Float64Array(p.v));
      runBlocks(it, shard, Math.round((100 * DAY_S) / dtMaxS));
      return shard;
    };
    const capped = run(capS);
    const free = run(H);
    expect(capped.maxSubstepS).toBeLessThanOrEqual(capS);
    expect(capped.maxSubstepS).toBe(capS); // the cap binds: the natural step of a 1 au circular orbit is ~10 d
    expect(free.maxSubstepS).toBeGreaterThan(capS);
    expect(capped.stepCount).toBeGreaterThan(100 / 4);
    expect(free.stepCount).toBeLessThan(capped.stepCount);
  });

  it("every sub-step ends on the dyadic grid of its size and never crosses a block boundary", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.9, 2.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    let checked = 0;
    for (let m = 0; m < 40; m++) {
      runBlocks(it, shard, 1, m);
      for (const s of shard.substeps(0)) {
        const end = s.t0RelS + s.dtS;
        expect(s.dtS).toBeLessThanOrEqual(H);
        // smallest dyadic step >= dt: the end must be one of its grid points (rise only at grid points)
        let level = 0;
        while (levelStepS(H, level + 1) >= s.dtS && level < 31) level++;
        expect(end / levelStepS(H, level)).toBeCloseTo(Math.round(end / levelStepS(H, level)), 9);
        expect(Math.floor((end - 1e-6) / H)).toBe(Math.floor(s.t0RelS / H));
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(40);
  });

  it("takes 10-16 sub-steps per year for a main-belt orbit (schema 6, E3: 12.8)", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const orbits = [0, 0.05, 0.1, 0.15].map((e, i) => keplerParticle(e, 2.2 + 0.3 * i));
    shard.load(Float64Array.from(orbits.flatMap((o) => o.x)), Float64Array.from(orbits.flatMap((o) => o.v)));
    const blocks = Math.round((2 * 365.25 * DAY_S) / H);
    runBlocks(it, shard, blocks);
    const perYear = shard.stepCount / orbits.length / ((blocks * H) / (365.25 * DAY_S));
    expect(perYear).toBeGreaterThan(10);
    expect(perYear).toBeLessThan(16);
  });

  it("a hard cut does not make the particle restart from tiny steps: the x4 growth cap applies to the PLANNED length (schema 2.3)", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.05, 3);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, 6);
    const tCut = shard.validatedTimeTdbS + 100; // 100 s after a block boundary
    feed(it, asFeeder(shard), tCut + 2 * H);
    shard.propagateTo(tCut);
    const cutStep = shard.substeps(0).at(-1)!;
    expect(cutStep.dtS).toBeLessThanOrEqual(100 + 1e-9);
    shard.propagateTo(tCut + H - 100);
    const next = shard.substeps(0)[0]!;
    // Without the planned-length rule the next step would be capped at 4 x 100 s = 400 s.
    expect(next.dtS).toBeGreaterThan(DAY_S);
    expect(next.t0RelS).toBeCloseTo(tCut, 6);
  });

  it("is bit-identical whatever the sharding (D5 premise: each particle is propagated alone)", () => {
    const particles = [0.1, 0.4, 0.7, 0.9, 0.3].map((e) => keplerParticle(e));
    const x = Float64Array.from(particles.flatMap((p) => p.x));
    const v = Float64Array.from(particles.flatMap((p) => p.v));
    const run = (k: number): Float64Array => {
      const it = massiveSystem();
      const prop = new TestParticlePropagator({ ...shardConfig({ pn: true }), shardCount: k });
      prop.load(x, v);
      for (let m = 0; m < 34; m++) {
        feed(it, asFeeder(prop), (m + 1) * H);
        prop.runBlock(m);
      }
      const out = new Float64Array(15);
      prop.positionInto(out, 0);
      return out;
    };
    const ref = run(1);
    for (const k of [2, 3, 5]) expectBitIdentical(run(k), ref);
  });

  it("the result does not depend on the ring: polynomials pushed far ahead, or never dropped, change nothing (ADR-0009 rule 9)", () => {
    const p = keplerParticle(0.6, 2.5);
    const run = (mode: "just-in-time" | "ahead" | "keep-all"): Float64Array => {
      const it = massiveSystem();
      const shard = makeShard({ retainRing: mode === "keep-all" });
      shard.load(new Float64Array(p.x), new Float64Array(p.v));
      if (mode === "ahead") feed(it, asFeeder(shard), 30 * H);
      runBlocks(it, shard, 24);
      return positions(shard);
    };
    const ref = run("just-in-time");
    expectBitIdentical(run("ahead"), ref);
    expectBitIdentical(run("keep-all"), ref);
  });

  it("resume state (D21 review reserve 1): capture then restore into a shard configured differently continues bit for bit, dtMaxS included", () => {
    const dtMaxS = 8 * DAY_S;
    const p = keplerParticle(0.3, 2);
    const reference = (() => {
      const it = massiveSystem();
      const shard = makeShard({ dtMaxS });
      shard.load(new Float64Array(p.x), new Float64Array(p.v));
      runBlocks(it, shard, 10);
      return { it, shard };
    })();
    const state = reference.shard.captureState();
    // Continue the reference for 15 more blocks.
    const itA = massiveSystem();
    const a = makeShard({ dtMaxS });
    a.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(itA, a, 10);
    runBlocks(itA, a, 15, 10);
    // Restore into a shard with the DEFAULT cap, fed with the same polynomials.
    const itB = massiveSystem();
    const b = makeShard();
    b.load(new Float64Array(p.x), new Float64Array(p.v));
    feed(itB, asFeeder(b), 10 * dtMaxS + 1);
    b.restoreState(state);
    expect(b.dtMaxS).toBe(dtMaxS);
    for (let m = 10; m < 25; m++) {
      feed(itB, asFeeder(b), (m + 1) * dtMaxS);
      b.runBlock(m);
    }
    expectBitIdentical(positions(b), positions(a));
    expect(b.stepCount).toBe(a.stepCount);
    expect(b.maxSubstepS).toBeLessThanOrEqual(dtMaxS);
  });

  it("restoreState refuses a state of another shape", () => {
    const a = makeShard();
    a.load(new Float64Array([A, 0, 0]), new Float64Array([0, 30_000, 0]));
    const state = a.captureState();
    const b = makeShard();
    b.load(new Float64Array(6), new Float64Array(6));
    expect(() => b.restoreState(state)).toThrow(RangeError);
  });

  it("resetPredictors puts every particle back to a first step (b = e = 0) without changing its state", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.4, 2);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, 5);
    const before = positions(shard);
    const withPredictor = shard.captureState();
    shard.resetPredictors();
    expectBitIdentical(positions(shard), before);
    const reset = shard.captureState();
    expect(reset.bPrev.every((x) => x === 0)).toBe(true);
    expect(reset.bePrev.every((x) => x === 0)).toBe(true);
    expect(withPredictor.bPrev.some((x) => x !== 0)).toBe(true);
    expect(Array.from(reset.isFirst)).toEqual([1]);
  });

  it("reanchor moves the grid origin to the validated time and keeps the state", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.4, 2);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, 3);
    feed(it, asFeeder(shard), 3 * H + 1000 + 2 * H);
    shard.propagateTo(3 * H + 1000);
    const before = positions(shard);
    shard.reanchor(3 * H + 1000);
    expect(shard.gridOriginTdbS).toBe(3 * H + 1000);
    expect(shard.validatedTimeTdbS).toBe(3 * H + 1000);
    expectBitIdentical(positions(shard), before);
    shard.runBlock(0);
    expect(shard.validatedTimeTdbS).toBe(3 * H + 1000 + H);
  });

  it("samples inside the last block follow the Kepler orbit (dense output of the sub-step), positions and velocities", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, 12);
    const t1 = shard.validatedTimeTdbS;
    const out = new Float64Array(3);
    const vel = new Float64Array(3);
    for (const f of [0.0, 0.2, 0.5, 0.77, 1]) {
      const t = t1 - H * (1 - f);
      shard.sampleInto(t, out, 0, vel);
      const [kx, ky] = keplerXY(0.5, t);
      expect(Math.hypot(out[0]! - kx, out[1]! - ky, out[2]!) / A, `f=${f}`).toBeLessThanOrEqual(1e-9);
    }
    expect(() => shard.sampleInto(t1 + 1, out, 0)).toThrow(RangeError);
    expect(() => shard.sampleInto(t1 - 2 * H, out, 0)).toThrow(RangeError);
  });
});

describe("ParticleShard: reading the massive bodies at the nodes", () => {
  /** Two bodies; body 1 sits at x = 1000 (j+1) in polynomial j (flat, discontinuous: only the lookup is tested). */
  function flatRingShard(): ParticleShard {
    const shard = new ParticleShard({ massiveCount: 2, gmM3PerS2: new Float64Array([MU, 0]), primaryIndex: 0, eps: 1e-9, pn: false, gridOriginTdbS: 0 });
    for (let j = 0; j < 4; j++) {
      shard.pushPolynomial({
        t0TdbS: j * 10,
        dtS: 10,
        bodyCount: 2,
        positionM: new Float64Array([0, 0, 0, 1000 * (j + 1), 0, 0]),
        velocityMPerS: new Float64Array(6),
        accelerationMPerS2: new Float64Array(6),
        b: new Float64Array(42),
      });
    }
    return shard;
  }

  it("each node takes the polynomial that contains its time: a sub-step straddling a frontier reads both sides", () => {
    const shard = flatRingShard();
    const nodes = shard.nodePositionsForTest(7, 10, 1); // sub-step [7, 17): nodes at 7 + h_n * 10
    for (let n = 0; n < 8; n++) {
      const tNode = 7 + (n === 0 ? 0 : IAS15_H[n]!) * 10;
      const expected = tNode < 10 ? 1000 : 2000;
      expect(nodes[3 * n]).toBe(expected);
    }
    expect(nodes[0]).toBe(1000);
    expect(nodes[3 * 7]).toBe(2000);
  });

  it("a node exactly on a frontier belongs to the polynomial that starts there; the last polynomial includes its end", () => {
    const shard = flatRingShard();
    const nodes = shard.nodePositionsForTest(10, 10, 1);
    expect(nodes[0]).toBe(2000);
    const tail = shard.nodePositionsForTest(30, 10, 1);
    expect(tail[0]).toBe(4000);
    expect(() => shard.nodePositionsForTest(35, 10, 1)).toThrow(RangeError); // nodes beyond the ring end (40 s)
  });
});

describe("ParticleShard: generalised encounter limiter (schema 2.5)", () => {
  /** Sun at the origin; body 1 (Jupiter-like GM, R = 7e7 m) at rest at 5 au. Flat polynomials of 40 d. */
  function encounterShard(limiter: boolean): ParticleShard {
    const shard = new ParticleShard({
      massiveCount: 2,
      gmM3PerS2: new Float64Array([MU, 1.267e17]),
      primaryIndex: 0,
      eps: 1e-9,
      pn: false,
      gridOriginTdbS: 0,
      radiusM: new Float64Array([6.957e8, 7e7]),
      encounterLimiter: limiter,
      retainRing: true,
    });
    for (let j = 0; j < 12; j++) {
      shard.pushPolynomial({
        t0TdbS: j * 40 * DAY_S,
        dtS: 40 * DAY_S,
        bodyCount: 2,
        positionM: new Float64Array([0, 0, 0, 5 * A, 0, 0]),
        velocityMPerS: new Float64Array(6),
        accelerationMPerS2: new Float64Array(6),
        b: new Float64Array(42),
      });
    }
    // Comes in from 6 au at 10 km/s, impact parameter 2e9 m.
    shard.load(new Float64Array([6 * A, 2e9, 0]), new Float64Array([-1e4, 0, 0]));
    return shard;
  }

  /** Runs 12 blocks and returns the sub-steps of particle 0 of all of them. */
  function run(shard: ParticleShard): SubstepInfo[] {
    const all: SubstepInfo[] = [];
    for (let m = 0; m < 12; m++) {
      shard.runBlock(m);
      all.push(...shard.substeps(0));
    }
    return all;
  }

  it("every sub-step respects dt <= eta (d - R) / |v_rel| with respect to the body it approaches", () => {
    const shard = encounterShard(true);
    const all = run(shard);
    let binding = 0;
    for (const s of all) {
      const limit = (0.5 * (Math.hypot(s.x0[0]! - 5 * A, s.x0[1]!, s.x0[2]!) - 7e7)) / Math.hypot(s.v0[0]!, s.v0[1]!, s.v0[2]!);
      expect(s.dtS, `step at ${s.t0RelS / DAY_S} d`).toBeLessThanOrEqual(limit * (1 + 1e-12));
      if (s.dtS > 0.5 * limit) binding++;
    }
    expect(binding).toBeGreaterThan(0);
  });

  it("acts: more, smaller steps than without the limiter, and the minimum step of the flyby is much below the cap", () => {
    const on = encounterShard(true);
    const off = encounterShard(false);
    const minOn = Math.min(...run(on).map((s) => s.dtS));
    const minOff = Math.min(...run(off).map((s) => s.dtS));
    expect(on.stepCount).toBeGreaterThanOrEqual(off.stepCount);
    expect(minOn).toBeLessThanOrEqual(minOff);
    expect(minOn).toBeLessThan(2 * DAY_S);
  });

  it("a body whose shell does not meet the particle's is no candidate: no limitation far from its orbit", () => {
    const shard = new ParticleShard({
      massiveCount: 2,
      gmM3PerS2: new Float64Array([MU, 1.267e17]),
      primaryIndex: 0,
      eps: 1e-9,
      pn: false,
      gridOriginTdbS: 0,
      radiusM: new Float64Array([6.957e8, 7e7]),
    });
    const vc = Math.sqrt(MU / (5 * A));
    for (let j = 0; j < 4; j++) {
      shard.pushPolynomial({
        t0TdbS: j * 40 * DAY_S,
        dtS: 40 * DAY_S,
        bodyCount: 2,
        positionM: new Float64Array([0, 0, 0, 5 * A, 0, 0]),
        velocityMPerS: new Float64Array([0, 0, 0, 0, vc, 0]),
        accelerationMPerS2: new Float64Array(6),
        b: new Float64Array(42),
      });
    }
    // Circular orbit at 1 au: the shells [1, 1] au and [5, 5] au (+ margin of ~0.9 au) are far apart.
    shard.load(new Float64Array([A, 0, 0]), new Float64Array([0, Math.sqrt(MU / A), 0]));
    for (let m = 0; m < 4; m++) shard.runBlock(m);
    expect(shard.maxSubstepS).toBeGreaterThan(4 * DAY_S);
  });
});

describe("ParticleShard: negative time (CA-12, grid extended to the past, schema 2.3)", () => {
  const TOL_18_REVERSIBILITY = 1e-10;

  it("Kepler e = 0.9, 10 periods forward then back by negative sub-steps: |r - r0| / a <= TOL-18", () => {
    const it = massiveSystem();
    const shard = makeShard({ retainRing: true });
    const p = keplerParticle(0.9);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    const blocks = Math.ceil((10 * PERIOD_S) / H);
    runBlocks(it, shard, blocks);
    const forwardSteps = shard.stepCount;
    const tTurn = shard.validatedTimeTdbS;
    shard.propagateBackTo(shard.gridOriginTdbS);
    expect(shard.validatedTimeTdbS).toBe(0);
    expect(tTurn).toBe(blocks * H);
    const out = positions(shard);
    const dr = Math.hypot(out[0]! - p.x[0]!, out[1]! - p.x[1]!, out[2]! - p.x[2]!) / A;
    expect(dr).toBeLessThanOrEqual(TOL_18_REVERSIBILITY);
    expect(shard.stepCount).toBeGreaterThan(forwardSteps); // the way back took real steps
    expect(shard.maxSubstepS).toBeLessThanOrEqual(H);
  });

  it("backward sub-steps end on the grid extended to the past", () => {
    const it = massiveSystem();
    const shard = makeShard({ retainRing: true });
    const p = keplerParticle(0.5, 2);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    runBlocks(it, shard, 6);
    shard.propagateBackTo(2 * H + 1000);
    expect(shard.validatedTimeRelS).toBe(2 * H + 1000);
    expect(() => shard.propagateBackTo(3 * H)).toThrow(RangeError);
  });
});

// ---------------------------------------------------------------------------------------------------------------
// Real massive polynomials (scene r1: the Sun moves around the barycentre, planets and the Moon): the tests above use a
// fixed Sun and could not see a stale node table or a dependence on the production cadence of the polynomials.

const R1 = JSON.parse(readFileSync(new URL("../../../public/data/perf/scene-r1.json", import.meta.url), "utf8")) as SceneDescription;

interface R1Case {
  readonly integrator: Ias15Integrator;
  readonly config: ParticleShardConfig;
  readonly x: Float64Array;
  readonly v: Float64Array;
}

function r1Case(particleCount: number, extra: Partial<ParticleShardConfig> = {}): R1Case {
  const n = R1.bodies.length;
  const gm = Float64Array.from(R1.bodies.map((b) => b.gmM3PerS2));
  const pos = new Float64Array(3 * n);
  const vel = new Float64Array(3 * n);
  R1.bodies.forEach((b, i) => {
    pos.set(b.positionM, 3 * i);
    vel.set(b.velocityMPerS, 3 * i);
  });
  const integrator = new Ias15Integrator({ eps: 1e-9, pn: true });
  integrator.reset({ tTdbS: R1.epochTdbS, positionM: pos, velocityMPerS: vel, gmM3PerS2: gm, primaryIndex: R1.primaryIndex });
  return {
    integrator,
    config: {
      massiveCount: n,
      gmM3PerS2: gm,
      radiusM: Float64Array.from(R1.bodies.map((b) => b.radiusM)),
      primaryIndex: R1.primaryIndex,
      primaryPositionM: Float64Array.from(R1.bodies[R1.primaryIndex]!.positionM),
      eps: 1e-9,
      pn: true,
      gridOriginTdbS: R1.epochTdbS,
      ...extra,
    },
    x: Float64Array.from(R1.particles.positionM.slice(0, 3 * particleCount)),
    v: Float64Array.from(R1.particles.velocityMPerS.slice(0, 3 * particleCount)),
  };
}

function velocities(shard: ParticleShard): Float64Array {
  const out = new Float64Array(3 * shard.particleCount);
  shard.velocityInto(out, 0);
  return out;
}

describe("ParticleShard: real polynomials of scene r1 (moving Sun)", () => {
  it("propagateTo over 4 blocks is bit-identical to 4 x runBlock (node tables are not reused across blocks)", () => {
    const run = (viaBlocks: boolean): { x: Float64Array; v: Float64Array; steps: number } => {
      const c = r1Case(12);
      const shard = new ParticleShard(c.config);
      shard.load(c.x, c.v);
      const t0 = c.config.gridOriginTdbS;
      if (viaBlocks) {
        for (let m = 0; m < 4; m++) {
          feed(c.integrator, asFeeder(shard), t0 + (m + 1) * H);
          shard.runBlock(m);
        }
      } else {
        feed(c.integrator, asFeeder(shard), t0 + 4 * H);
        shard.propagateTo(t0 + 4 * H);
      }
      return { x: positions(shard), v: velocities(shard), steps: shard.stepCount };
    };
    const blocks = run(true);
    const span = run(false);
    expectBitIdentical(span.x, blocks.x);
    expectBitIdentical(span.v, blocks.v);
    expect(span.steps).toBe(blocks.steps);
  });

  it("the result and the samples do not depend on the cadence at which polynomials are produced, nor on the ring size (rule 9)", () => {
    const blocksRun = 6;
    const run = (mode: "just-in-time" | "ahead" | "keep-all"): { x: Float64Array; v: Float64Array; samples: Float64Array[] } => {
      const c = r1Case(12, { retainRing: mode === "keep-all", recordSets: 3 });
      const shard = new ParticleShard(c.config);
      shard.load(c.x, c.v);
      const t0 = c.config.gridOriginTdbS;
      if (mode === "ahead") feed(c.integrator, asFeeder(shard), t0 + (blocksRun + 3) * H);
      const samples: Float64Array[] = [];
      for (let m = 0; m < blocksRun; m++) {
        feed(c.integrator, asFeeder(shard), t0 + (m + 1) * H);
        shard.runBlock(m);
        // Sample the block just run, and the one before it (still retained), at an inner instant and on the boundary.
        for (const t of [t0 + m * H + 0.37 * H, t0 + m * H]) {
          const out = new Float64Array(36);
          shard.sampleInto(t, out, 0);
          samples.push(out);
        }
      }
      return { x: positions(shard), v: velocities(shard), samples };
    };
    const ref = run("just-in-time");
    for (const mode of ["ahead", "keep-all"] as const) {
      const other = run(mode);
      expectBitIdentical(other.x, ref.x);
      expectBitIdentical(other.v, ref.v);
      other.samples.forEach((s, i) => expectBitIdentical(s, ref.samples[i]!));
    }
  });

  it("a sample does not depend on how many blocks the shard has run since: block m sampled right away or after block m + 1 (record sets)", () => {
    const sampleAt = (extraBlocks: number): Float64Array => {
      const c = r1Case(12, { recordSets: 3 });
      const shard = new ParticleShard(c.config);
      shard.load(c.x, c.v);
      const t0 = c.config.gridOriginTdbS;
      const out = new Float64Array(36);
      for (let m = 0; m < 2 + extraBlocks; m++) {
        feed(c.integrator, asFeeder(shard), t0 + (m + 1) * H);
        shard.runBlock(m);
        if (m === 1 && extraBlocks === 0) shard.sampleInto(t0 + 1.61 * H, out, 0);
      }
      if (extraBlocks > 0) shard.sampleInto(t0 + 1.61 * H, out, 0);
      return out;
    };
    const direct = sampleAt(0);
    expectBitIdentical(sampleAt(1), direct);
    expectBitIdentical(sampleAt(2), direct);
  });

  it("an instant on a block boundary is the state itself whether or not the next block has run; retired blocks cannot be sampled", () => {
    const c = r1Case(5, { recordSets: 3 });
    const shard = new ParticleShard(c.config);
    shard.load(c.x, c.v);
    const t0 = c.config.gridOriginTdbS;
    feed(c.integrator, asFeeder(shard), t0 + 3 * H);
    shard.runBlock(0);
    const before = new Float64Array(15);
    shard.sampleInto(t0 + H, before, 0);
    shard.runBlock(1);
    const after = new Float64Array(15);
    shard.sampleInto(t0 + H, after, 0);
    expectBitIdentical(after, before);
    shard.runBlock(2);
    shard.retireRecordsThrough(0);
    expect(() => shard.sampleInto(t0 + 0.5 * H, new Float64Array(15), 0)).toThrow(RangeError);
    expect(() => shard.sampleInto(t0 + 1.5 * H, new Float64Array(15), 0)).not.toThrow();
  });

  it("the first trial step uses the heliocentric distance: a Sun far from the origin does not change it", () => {
    // Same orbit around a primary placed at 1e11 m from the origin: the first sub-step (hence the whole run) must equal
    // the one of the same configuration seen from the origin, which only holds if n_local uses r - r_primary.
    const mu = MU;
    const r = A;
    const speed = Math.sqrt(mu / r);
    const sunAt = (offset: number) => {
      const it = new Ias15Integrator({ eps: 1e-9, pn: false });
      it.reset({
        tTdbS: 0,
        positionM: new Float64Array([offset, 0, 0]),
        velocityMPerS: new Float64Array([0, 0, 0]),
        gmM3PerS2: new Float64Array([mu]),
        primaryIndex: 0,
      });
      const shard = new ParticleShard({
        massiveCount: 1,
        gmM3PerS2: new Float64Array([mu]),
        primaryIndex: 0,
        primaryPositionM: new Float64Array([offset, 0, 0]),
        eps: 1e-9,
        pn: false,
        gridOriginTdbS: 0,
      });
      shard.load(new Float64Array([offset + r, 0, 0]), new Float64Array([0, speed, 0]));
      feed(it, asFeeder(shard), H);
      shard.runBlock(0);
      return shard.substeps(0)[0]!.dtS;
    };
    expect(sunAt(1e11)).toBe(sunAt(0));
  });

  it("a particle inside a massive body raises a named error instead of looping at the deepest level", () => {
    const c = r1Case(1);
    const b = R1.bodies.find((body) => body.id === "earth")!;
    const shard = new ParticleShard(c.config);
    shard.load(Float64Array.from(b.positionM), Float64Array.from(b.velocityMPerS));
    feed(c.integrator, asFeeder(shard), c.config.gridOriginTdbS + H);
    expect(() => shard.runBlock(0)).toThrow(ParticleInsideBodyError);
  });
});

describe("ParticleShard: incremental blocks (beginBlock / advanceBlock)", () => {
  it("any slicing gives the same state as runBlock, and samples during the block are those of the finished block", () => {
    const build = (slices: number | null): { x: Float64Array; v: Float64Array; sampledDuring: Float64Array; sampledAfter: Float64Array } => {
      const c = r1Case(37, { recordSets: 3 });
      const shard = new ParticleShard(c.config);
      shard.load(c.x, c.v);
      const t0 = c.config.gridOriginTdbS;
      feed(c.integrator, asFeeder(shard), t0 + 3 * H);
      shard.runBlock(0);
      const during = new Float64Array(3 * 37);
      if (slices === null) {
        shard.runBlock(1);
        shard.sampleInto(t0 + H, during, 0);
      } else {
        shard.beginBlock(1);
        let done = false;
        while (!done) {
          done = shard.advanceBlock(slices);
          // After each slice: the start of the block in progress and an instant of the previous block.
          const mid = new Float64Array(3 * 37);
          shard.sampleInto(t0 + H, mid, 0);
          if (done) during.set(mid);
          else expect(() => shard.positionInto(new Float64Array(3 * 37), 0)).toThrow();
          shard.sampleInto(t0 + 0.4 * H, new Float64Array(3 * 37), 0);
        }
      }
      const after = new Float64Array(3 * 37);
      shard.sampleInto(t0 + 0.4 * H, after, 0);
      return { x: positions(shard), v: velocities(shard), sampledDuring: during, sampledAfter: after };
    };
    const ref = build(null);
    for (const slices of [1, 5, 37, 1000]) {
      const r = build(slices);
      expectBitIdentical(r.x, ref.x);
      expectBitIdentical(r.v, ref.v);
      expectBitIdentical(r.sampledDuring, ref.sampledDuring);
      expectBitIdentical(r.sampledAfter, ref.sampledAfter);
    }
  });

  it("the start of the block in progress is the pre-block state for every particle, processed or not", () => {
    const c = r1Case(20, { recordSets: 3 });
    const shard = new ParticleShard(c.config);
    shard.load(c.x, c.v);
    const t0 = c.config.gridOriginTdbS;
    feed(c.integrator, asFeeder(shard), t0 + 2 * H);
    shard.runBlock(0);
    const start = positions(shard);
    shard.beginBlock(1);
    shard.advanceBlock(7); // 7 particles moved, 13 did not
    const out = new Float64Array(60);
    shard.sampleInto(t0 + H, out, 0);
    expectBitIdentical(out, start);
    expect(() => shard.sampleInto(t0 + H + 1000, out, 0)).toThrow(RangeError);
    expect(() => shard.runBlock(1)).toThrow(/in progress/);
  });
});
