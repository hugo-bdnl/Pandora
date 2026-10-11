import { describe, expect, it } from "vitest";
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { AU_M, GM_SUN_M3_PER_S2 } from "../constants/constants.ts";
import { Ias15Integrator } from "../integrators/ias15.ts";
import { ParticleShard } from "./particle-shard.ts";
import { TestParticlePropagator } from "./test-particle-propagator.ts";

// Tolerances: docs/physics/tolerances.md. TOL-16/17 (Kepler, provisional) apply to the particle scheme too
// (modele-dynamique.md: same eps, PRS23, iteration and compensated summation as the massive IAS15).
const TOL_17_KEPLER_ECCENTRIC = 1e-8;
const MU = GM_SUN_M3_PER_S2;
const A = AU_M;
const N = Math.sqrt(MU / (A * A * A));
const PERIOD_S = (2 * Math.PI) / N;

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
function keplerParticle(e: number): { x: number[]; v: number[] } {
  const rp = A * (1 - e);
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

function makeShard(pn = false): ParticleShard {
  return new ParticleShard({ massiveCount: 2, gmM3PerS2: new Float64Array([MU, 0]), primaryIndex: 0, eps: 1e-9, pn });
}

/** Runs shard `s` alongside a massive integrator until the massive time reaches `tEnd`. */
function propagate(it: Ias15Integrator, shard: { advanceMassiveStep(p: MassiveStepPolynomial): void }, tEnd: number): void {
  while (it.state().tTdbS < tEnd) {
    it.step();
    shard.advanceMassiveStep(it.livePolynomial());
  }
}

describe("ParticleShard: single-particle IAS15 on the dense output of the massive bodies (ADR-0008 B/C)", () => {
  it("Kepler e = 0.5: error against Kepler's equation after 20 periods <= TOL-17", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    propagate(it, shard, 20 * PERIOD_S);
    const t = it.state().tTdbS;
    const out = new Float64Array(3);
    shard.positionInto(out, 0);
    const [kx, ky] = keplerXY(0.5, t);
    expect(Math.hypot(out[0]! - kx, out[1]! - ky, out[2]!) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
  });

  it("sub-steps inside a massive step (eccentric particle, e = 0.97, massive step much longer than the particle step at perihelion)", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.97);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    propagate(it, shard, 6 * PERIOD_S);
    const t = it.state().tTdbS;
    const out = new Float64Array(3);
    shard.positionInto(out, 0);
    const [kx, ky] = keplerXY(0.97, t);
    expect(Math.hypot(out[0]! - kx, out[1]! - ky, out[2]!) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
    // The particle took more steps than the massive integrator: some massive steps were subdivided.
    expect(shard.stepCount).toBeGreaterThan(it.state().stepCount);
  });

  it("is bit-identical whatever the sharding (D5 premise: each particle is propagated alone)", () => {
    const particles = [0.1, 0.4, 0.7, 0.9, 0.3].map(keplerParticle);
    const x = Float64Array.from(particles.flatMap((p) => p.x));
    const v = Float64Array.from(particles.flatMap((p) => p.v));
    const run = (k: number): Float64Array => {
      const it = massiveSystem();
      const prop = new TestParticlePropagator({
        massiveCount: 2,
        gmM3PerS2: new Float64Array([MU, 0]),
        primaryIndex: 0,
        eps: 1e-9,
        pn: true,
        shardCount: k,
      });
      prop.load(x, v);
      propagate(it, prop, 3 * PERIOD_S);
      const out = new Float64Array(15);
      prop.positionInto(out, 0);
      return out;
    };
    const ref = run(1);
    for (const k of [2, 3, 5]) {
      const out = run(k);
      for (let i = 0; i < ref.length; i++) expect(Object.is(out[i], ref[i])).toBe(true);
    }
  });

  it("samples inside the last massive step follow the Kepler orbit (dense output of the particle sub-step), positions and velocities", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    for (let i = 0; i < 400; i++) {
      it.step();
      shard.advanceMassiveStep(it.livePolynomial());
    }
    const poly = it.livePolynomial();
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    for (const f of [0.05, 0.3, 0.5, 0.9, 1]) {
      const t = poly.t0TdbS + f * poly.dtS;
      shard.sampleInto(t, pos, 0, vel);
      const [kx, ky] = keplerXY(0.5, t);
      expect(Math.hypot(pos[0]! - kx, pos[1]! - ky, pos[2]!) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
      // Speed from the vis-viva equation of the unperturbed orbit.
      const r = Math.hypot(kx, ky);
      const speed = Math.sqrt(MU * (2 / r - 1 / A));
      expect(Math.abs(Math.hypot(vel[0]!, vel[1]!, vel[2]!) / speed - 1)).toBeLessThan(1e-8);
    }
    // The end of the step is the committed state to rounding.
    const end = new Float64Array(3);
    shard.positionInto(end, 0);
    shard.sampleInto(poly.t0TdbS + poly.dtS, pos, 0);
    for (let c = 0; c < 3; c++) expect(Math.abs(end[c]! - pos[c]!)).toBeLessThan(1e-3);
  });

  it("serves samples of every sub-step when a particle needed several in one massive step", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.97);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    let checked = 0;
    while (it.state().tTdbS < 4 * PERIOD_S && checked < 5) {
      const stepsBefore = shard.stepCount;
      it.step();
      shard.advanceMassiveStep(it.livePolynomial());
      if (shard.stepCount - stepsBefore > 1) {
        const poly = it.livePolynomial();
        const out = new Float64Array(3);
        for (const f of [0.1, 0.35, 0.6, 0.85]) {
          const t = poly.t0TdbS + f * poly.dtS;
          shard.sampleInto(t, out, 0);
          const [kx, ky] = keplerXY(0.97, t);
          expect(Math.hypot(out[0]! - kx, out[1]! - ky) / A).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
        }
        checked++;
      }
    }
    expect(checked).toBeGreaterThan(0);
  });

  it("rejects an out-of-range sample time", () => {
    const it = massiveSystem();
    const shard = makeShard();
    const p = keplerParticle(0.5);
    shard.load(new Float64Array(p.x), new Float64Array(p.v));
    it.step();
    shard.advanceMassiveStep(it.livePolynomial());
    expect(() => shard.sampleInto(it.state().tTdbS + 1e6, new Float64Array(3), 0)).toThrow(RangeError);
  });

  it("validates the particle data it is given", () => {
    const shard = makeShard();
    expect(() => shard.load(new Float64Array(3), new Float64Array(6))).toThrow(RangeError);
    expect(() => shard.load(new Float64Array([Number.NaN, 0, 0]), new Float64Array(3))).toThrow(RangeError);
  });
});
