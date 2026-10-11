import { describe, expect, it } from "vitest";
import {
  SPEED_OF_LIGHT_M_PER_S,
  GM_SUN_M3_PER_S2,
  AU_M,
} from "../constants/constants.ts";
import {
  addSolarPostNewtonianToMassive,
  addSolarPostNewtonianToParticles,
  computeMassiveNewtonAccelerations,
  computeParticleNewtonAccelerations,
} from "./force-kernel.ts";

/** Float64 rounding allowance for identities that are exact in real arithmetic (a few ulp). Not a TOL-xx. */
const ULP_ALLOWANCE = 8 * Number.EPSILON;
/**
 * Rounding margin for the single-evaluation momentum residual |sum mu_i a_i| / sum |mu_i a_i|.
 * Not a TOL-xx: TOL-12 applies to integrated trajectories. Exact cancellation in real arithmetic;
 * the margin covers accumulated float64 rounding of 14 bodies (measured ~1e-16).
 */
const MOMENTUM_ROUNDING_MARGIN = 1e-14;

/** Deterministic PRNG (mulberry32) so that the random configuration is reproducible. */
function prng(seed: number): () => number {
  let s = seed >>> 0;
  return () => {
    s = (s + 0x6d2b79f5) >>> 0;
    let t = s;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

function relErr(actual: number, expected: number): number {
  return Math.abs(actual - expected) / Math.abs(expected);
}

function momentumResidual(gm: Float64Array, acc: Float64Array, n: number): number {
  const total = [0, 0, 0];
  let scale = 0;
  for (let i = 0; i < n; i++) {
    for (let c = 0; c < 3; c++) {
      const f = gm[i]! * acc[3 * i + c]!;
      total[c]! += f;
      scale += Math.abs(f);
    }
  }
  return Math.hypot(total[0]!, total[1]!, total[2]!) / scale;
}

describe("computeMassiveNewtonAccelerations", () => {
  it("matches the analytic two-body acceleration mu/d^2 (Sun and Earth GM, 1 au, along x)", () => {
    const gmEarth = 3.98600435507e14; // constantes.md, DE440 (Earth)
    const gm = new Float64Array([GM_SUN_M3_PER_S2, gmEarth]);
    const pos = new Float64Array([0, 0, 0, AU_M, 0, 0]);
    const out = new Float64Array(6).fill(123); // must be overwritten, not accumulated
    computeMassiveNewtonAccelerations(pos, gm, 2, out);
    // Body 0 attracted towards +x by mu_1 / d^2; body 1 towards -x by mu_0 / d^2.
    expect(relErr(out[0]!, gmEarth / (AU_M * AU_M))).toBeLessThan(ULP_ALLOWANCE);
    expect(relErr(out[3]!, -GM_SUN_M3_PER_S2 / (AU_M * AU_M))).toBeLessThan(ULP_ALLOWANCE);
    expect(out[1]).toBe(0);
    expect(out[2]).toBe(0);
    expect(out[4]).toBe(0);
    expect(out[5]).toBe(0);
  });

  it("matches the analytic acceleration for an oblique 3-4-5 separation", () => {
    const gm = new Float64Array([5, 7]);
    // d = (3, 4, 0) * 10 -> |d| = 50, a_0 = mu_1 d / |d|^3
    const pos = new Float64Array([1, 1, 1, 31, 41, 1]);
    const out = new Float64Array(6);
    computeMassiveNewtonAccelerations(pos, gm, 2, out);
    const s = 1 / (50 * 50 * 50);
    expect(relErr(out[0]!, 7 * 30 * s)).toBeLessThan(ULP_ALLOWANCE);
    expect(relErr(out[1]!, 7 * 40 * s)).toBeLessThan(ULP_ALLOWANCE);
    expect(out[2]).toBe(0);
    expect(relErr(out[3]!, -5 * 30 * s)).toBeLessThan(ULP_ALLOWANCE);
    expect(relErr(out[4]!, -5 * 40 * s)).toBeLessThan(ULP_ALLOWANCE);
  });

  it("conserves linear momentum of the pairwise forces for 14 random bodies", () => {
    const n = 14;
    const rand = prng(20261011);
    const gm = new Float64Array(n);
    const pos = new Float64Array(3 * n);
    for (let i = 0; i < n; i++) {
      gm[i] = 10 ** (10 + 10 * rand());
      for (let c = 0; c < 3; c++) pos[3 * i + c] = (rand() - 0.5) * 60 * AU_M;
    }
    const acc = new Float64Array(3 * n);
    computeMassiveNewtonAccelerations(pos, gm, n, acc);
    expect(momentumResidual(gm, acc, n)).toBeLessThan(MOMENTUM_ROUNDING_MARGIN);
  });

  it("is deterministic and only touches the first n bodies of oversized buffers", () => {
    const gm = new Float64Array([3, 4, 9999]);
    const pos = new Float64Array([0, 0, 0, 1, 0, 0, 1e6, 1e6, 1e6]);
    const a = new Float64Array(9);
    const b = new Float64Array(9);
    computeMassiveNewtonAccelerations(pos, gm, 2, a);
    computeMassiveNewtonAccelerations(pos, gm, 2, b);
    expect(Array.from(a)).toEqual(Array.from(b));
    expect(a.slice(6)).toEqual(new Float64Array(3)); // body 2 untouched
  });
});

describe("computeParticleNewtonAccelerations", () => {
  it("matches the analytic acceleration of a test particle (sum over massive bodies)", () => {
    const gm = new Float64Array([6, 10]);
    const massivePos = new Float64Array([0, 0, 0, 10, 0, 0]);
    const particlePos = new Float64Array([0, 5, 0]);
    const out = new Float64Array(3).fill(-1);
    computeParticleNewtonAccelerations(particlePos, 1, massivePos, gm, 2, out);
    // From body 0: d = (0,-5,0), |d|^3 = 125 -> a = 6 * (0,-5,0) / 125
    // From body 1: d = (10,-5,0), |d|^2 = 125 -> |d|^3 = 125^(3/2)
    const r1 = Math.sqrt(125);
    const ax = (10 * 10) / (r1 * r1 * r1);
    const ay = (6 * -5) / 125 + (10 * -5) / (r1 * r1 * r1);
    expect(relErr(out[0]!, ax)).toBeLessThan(ULP_ALLOWANCE);
    expect(relErr(out[1]!, ay)).toBeLessThan(ULP_ALLOWANCE);
    expect(out[2]).toBe(0);
  });

  it("matches an independent reference sum over 5 random massive bodies", () => {
    const n = 5;
    const rand = prng(7);
    const gm = new Float64Array(n);
    const pos = new Float64Array(3 * n);
    for (let i = 0; i < n; i++) {
      gm[i] = 1e12 + 1e13 * rand();
      for (let c = 0; c < 3; c++) pos[3 * i + c] = (rand() - 0.5) * 1e11;
    }
    const probe = new Float64Array([1.234e10, -2.2e10, 3.3e9]);
    const out = new Float64Array(3);
    computeParticleNewtonAccelerations(probe, 1, pos, gm, n, out);
    const expected = [0, 0, 0];
    for (let j = 0; j < n; j++) {
      const d = [pos[3 * j]! - probe[0]!, pos[3 * j + 1]! - probe[1]!, pos[3 * j + 2]! - probe[2]!];
      const r = Math.hypot(d[0]!, d[1]!, d[2]!);
      for (let c = 0; c < 3; c++) expected[c]! += (gm[j]! * d[c]!) / (r * r * r);
    }
    for (let c = 0; c < 3; c++) expect(relErr(out[c]!, expected[c]!)).toBeLessThan(ULP_ALLOWANCE);
  });

  it("handles several particles independently", () => {
    const gm = new Float64Array([2]);
    const massivePos = new Float64Array([0, 0, 0]);
    const particlePos = new Float64Array([1, 0, 0, 0, 2, 0]);
    const out = new Float64Array(6);
    computeParticleNewtonAccelerations(particlePos, 2, massivePos, gm, 1, out);
    expect(out[0]).toBeCloseTo(-2, 14); // mu / 1^2 towards the origin
    expect(out[4]).toBeCloseTo(-0.5, 14); // mu / 2^2
    expect(out[1]).toBe(0);
  });
});

describe("1PN solar term (modele-dynamique.md, IERS TN36 eq. 10.12, beta = gamma = 1)", () => {
  const mu = GM_SUN_M3_PER_S2;
  const c2 = SPEED_OF_LIGHT_M_PER_S * SPEED_OF_LIGHT_M_PER_S;

  it("circular orbit at 1 au: radial term equals 3 mu^2 / (c^2 r^3) (hand computation)", () => {
    // r = (r,0,0), v = (0,v,0), v^2 = mu/r, r.v = 0:
    // da = mu/(c^2 r^3) * (4 mu/r - mu/r) * r x = 3 mu^2 / (c^2 r^3) x
    const r = AU_M;
    const v = Math.sqrt(mu / r);
    const gm = new Float64Array([mu, 3.986e14]);
    const pos = new Float64Array([0, 0, 0, r, 0, 0]);
    const vel = new Float64Array([0, 0, 0, 0, v, 0]);
    const acc = new Float64Array(6);
    addSolarPostNewtonianToMassive(pos, vel, gm, 2, 0, acc);
    const expected = (3 * mu * mu) / (c2 * r * r * r);
    expect(relErr(acc[3]!, expected)).toBeLessThan(1e-14);
    expect(acc[4]).toBe(0);
    expect(acc[5]).toBe(0);
  });

  it("general case with r.v != 0, componentwise (hand computation)", () => {
    // r = (r,0,0), v = (u,w,0): r.v = r u
    // da = mu/(c^2 r^3) * [ (4 mu/r - u^2 - w^2) r + 4 r u u , 4 r u w , 0 ]
    const r = 0.4 * AU_M;
    const u = 1.1e4;
    const w = 4.7e4;
    const k = mu / (c2 * r * r * r);
    const ex = k * ((4 * mu) / r - u * u - w * w) * r + k * 4 * r * u * u;
    const ey = k * 4 * r * u * w;
    const gm = new Float64Array([mu, 2.2e13]);
    const pos = new Float64Array([0, 0, 0, r, 0, 0]);
    const vel = new Float64Array([0, 0, 0, u, w, 0]);
    const acc = new Float64Array(6);
    addSolarPostNewtonianToMassive(pos, vel, gm, 2, 0, acc);
    expect(relErr(acc[3]!, ex)).toBeLessThan(1e-13);
    expect(relErr(acc[4]!, ey)).toBeLessThan(1e-13);
    expect(acc[5]).toBe(0);
  });

  it("uses heliocentric position and velocity (invariant under a common shift of the Sun)", () => {
    const gm = new Float64Array([mu, 3.986e14]);
    const rel = [AU_M, 2e10, -3e9];
    const vrel = [-3e3, 2.9e4, 1e3];
    const accA = new Float64Array(6);
    const accB = new Float64Array(6);
    addSolarPostNewtonianToMassive(
      new Float64Array([0, 0, 0, ...rel]),
      new Float64Array([0, 0, 0, ...vrel]),
      gm,
      2,
      0,
      accA,
    );
    const sunPos = [7e8, -4e8, 1e8];
    const sunVel = [-12, 8, 0.5];
    addSolarPostNewtonianToMassive(
      new Float64Array([...sunPos, ...rel.map((x, c) => x + sunPos[c]!)]),
      new Float64Array([...sunVel, ...vrel.map((x, c) => x + sunVel[c]!)]),
      gm,
      2,
      0,
      accB,
    );
    // Shifted coordinates lose ~1e-8 relative in the subtraction (rel ~ 1e11 + 1e9 offsets); 1e-6 bound is generous.
    for (let c = 3; c < 6; c++) expect(relErr(accB[c]!, accA[c]!)).toBeLessThan(1e-6);
  });

  it("reaction on the Sun keeps sum(mu_i a_i) of the 1PN term at zero", () => {
    const n = 4;
    const gm = new Float64Array([mu, 2.2e13, 3.2e14, 4.0e14]);
    const pos = new Float64Array([1e8, -2e8, 0, 5.8e10, 0, 1e9, 0, 1.08e11, -5e8, -1.5e11, 3e10, 0]);
    const vel = new Float64Array([1, 2, 0, 0, 4.7e4, 1e3, -3.5e4, 0, 200, 0, -3e4, 0]);
    const acc = new Float64Array(3 * n);
    addSolarPostNewtonianToMassive(pos, vel, gm, n, 0, acc);
    expect(momentumResidual(gm, acc, n)).toBeLessThan(MOMENTUM_ROUNDING_MARGIN);
    expect(acc[0]).not.toBe(0); // the Sun receives the reaction
  });

  it("is a no-op when the primary index is negative (Sun removed, EF-20)", () => {
    const gm = new Float64Array([mu, 3.986e14]);
    const acc = new Float64Array([1, 2, 3, 4, 5, 6]);
    addSolarPostNewtonianToMassive(
      new Float64Array([0, 0, 0, AU_M, 0, 0]),
      new Float64Array([0, 0, 0, 0, 3e4, 0]),
      gm,
      2,
      -1,
      acc,
    );
    expect(Array.from(acc)).toEqual([1, 2, 3, 4, 5, 6]);
  });

  it("test particles get the same term as an equal massive body, and the Sun gets no reaction", () => {
    const gm = new Float64Array([mu, 3.986e14]);
    const pos = new Float64Array([0, 0, 0, 0.4 * AU_M, 1e9, 0]);
    const vel = new Float64Array([0, 0, 0, 1.1e4, 4.7e4, 0]);
    const accMassive = new Float64Array(6);
    addSolarPostNewtonianToMassive(pos, vel, gm, 2, 0, accMassive);
    const accParticle = new Float64Array(3);
    addSolarPostNewtonianToParticles(pos.slice(3, 6), vel.slice(3, 6), 1, pos, vel, gm, 0, accParticle);
    for (let c = 0; c < 2; c++) expect(relErr(accParticle[c]!, accMassive[3 + c]!)).toBeLessThan(1e-14);
    expect(accParticle[2]).toBe(0);
  });

  it("particles: no-op when the primary index is negative", () => {
    const acc = new Float64Array([1, 2, 3]);
    addSolarPostNewtonianToParticles(
      new Float64Array([AU_M, 0, 0]),
      new Float64Array([0, 3e4, 0]),
      1,
      new Float64Array(3),
      new Float64Array(3),
      new Float64Array([mu]),
      -1,
      acc,
    );
    expect(Array.from(acc)).toEqual([1, 2, 3]);
  });
  it("primary at index 2: same physics as primary at index 0 (permuted bodies), massive and particle paths", () => {
    const gm0 = new Float64Array([mu, 2.2e13, 3.2e14]);
    const pos0 = new Float64Array([1e8, -2e8, 0, 5.8e10, 0, 1e9, 0, 1.08e11, -5e8]);
    const vel0 = new Float64Array([1, 2, 0, 0, 4.7e4, 1e3, -3.5e4, 0, 200]);
    const perm = [1, 2, 0]; // new index -> old index: Sun moves to index 2
    const gm2 = Float64Array.from(perm, (o) => gm0[o]!);
    const pos2 = Float64Array.from({ length: 9 }, (_, q) => pos0[3 * perm[Math.floor(q / 3)]! + (q % 3)]!);
    const vel2 = Float64Array.from({ length: 9 }, (_, q) => vel0[3 * perm[Math.floor(q / 3)]! + (q % 3)]!);
    const acc0 = new Float64Array(9);
    const acc2 = new Float64Array(9);
    addSolarPostNewtonianToMassive(pos0, vel0, gm0, 3, 0, acc0);
    addSolarPostNewtonianToMassive(pos2, vel2, gm2, 3, 2, acc2);
    for (let q = 0; q < 9; q++) {
      const old = 3 * perm[Math.floor(q / 3)]! + (q % 3);
      expect(acc2[q]).toBe(acc0[old]); // identical arithmetic per body, bit-for-bit
    }
    const probe = new Float64Array([0.7 * AU_M, 3e9, 1e9]);
    const probeV = new Float64Array([-5e3, 3.3e4, 100]);
    const p0 = new Float64Array(3);
    const p2 = new Float64Array(3);
    addSolarPostNewtonianToParticles(probe, probeV, 1, pos0, vel0, gm0, 0, p0);
    addSolarPostNewtonianToParticles(probe, probeV, 1, pos2, vel2, gm2, 2, p2);
    expect(Array.from(p2)).toEqual(Array.from(p0));
    expect(Math.abs(p0[0]!) + Math.abs(p0[1]!)).toBeGreaterThan(0);
  });
});
