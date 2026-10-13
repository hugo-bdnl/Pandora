import { describe, expect, it } from "vitest";
import { AU_M, GM_SUN_M3_PER_S2, JULIAN_YEAR_S } from "../constants/constants.ts";
import { describeIntegratorContract } from "./integrator-contract.testkit.ts";
import { Ias15Integrator } from "./ias15.ts";
import type { IntegratorInitialState } from "./integrator.ts";

describeIntegratorContract("Ias15Integrator", () => new Ias15Integrator({ eps: 1e-9, pn: true }));

// Tolerances: docs/physics/tolerances.md (TOL-xx), statuses "P" (provisional, derived from REBOUND).
const TOL_16_KEPLER_CIRCULAR = 1e-10;
const TOL_17_KEPLER_ECCENTRIC = 1e-8;
const TOL_18_REVERSIBILITY = 1e-10;
const TOL_10_ENERGY_NEWTON = 1e-12;

const MU = GM_SUN_M3_PER_S2;
const A = AU_M;
const PERIOD_S = 2 * Math.PI * Math.sqrt((A * A * A) / MU);

/** Sun (GM DE440) fixed at the origin + a massless body at perihelion of an orbit (a = 1 au, eccentricity e). */
function kepler(e: number, particleMode = false): IntegratorInitialState {
  const rp = A * (1 - e);
  const vp = Math.sqrt((MU * (1 + e)) / rp);
  return {
    tTdbS: 0,
    positionM: new Float64Array([0, 0, 0, rp, 0, 0]),
    velocityMPerS: new Float64Array([0, 0, 0, 0, vp, 0]),
    gmM3PerS2: new Float64Array(particleMode ? [MU] : [MU, 0]),
    primaryIndex: 0,
    testParticleCount: particleMode ? 1 : 0,
  };
}

/** Analytic position at time t (Kepler's equation, Newton iteration to |dE| < 1e-15), orbit starting at perihelion on +x. */
function keplerPosition(e: number, tS: number): [number, number] {
  const n = Math.sqrt(MU / (A * A * A));
  const M = n * tS;
  let E = e < 0.8 ? M : Math.PI;
  for (let i = 0; i < 100; i++) {
    const dE = (E - e * Math.sin(E) - M) / (1 - e * Math.cos(E));
    E -= dE;
    if (Math.abs(dE) < 1e-15) break;
  }
  return [A * (Math.cos(E) - e), A * Math.sqrt(1 - e * e) * Math.sin(E)];
}

function relPositionError(it: Ias15Integrator, ref: readonly [number, number]): number {
  const s = it.state();
  return Math.hypot(s.positionM[3]! - s.positionM[0]! - ref[0], s.positionM[4]! - s.positionM[1]! - ref[1]) / A;
}

/** Specific orbital energy of body 1 around the fixed Sun. */
function specificEnergy(pos: Float64Array, vel: Float64Array): number {
  const r = Math.hypot(pos[3]! - pos[0]!, pos[4]! - pos[1]!, pos[5]! - pos[2]!);
  const v2 = vel[3]! ** 2 + vel[4]! ** 2 + vel[5]! ** 2;
  return 0.5 * v2 - MU / r;
}

describe("Ias15Integrator: Kepler two-body (validation.md, Kepler a deux corps)", () => {
  it("circular orbit, 1000 periods: |r(NP) - r(0)| / a <= TOL-16", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0));
    it.stepTo(1000 * PERIOD_S);
    expect(relPositionError(it, [A, 0])).toBeLessThanOrEqual(TOL_16_KEPLER_CIRCULAR);
    expect(it.state().tTdbS).toBe(1000 * PERIOD_S);
  });

  it("e = 0.9, 1000 periods: <= TOL-17, and at t = 10.37 P against Kepler's equation: <= TOL-17", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0.9));
    it.stepTo(10.37 * PERIOD_S);
    expect(relPositionError(it, keplerPosition(0.9, 10.37 * PERIOD_S))).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
    it.stepTo(1000 * PERIOD_S);
    expect(relPositionError(it, [A * 0.1, 0])).toBeLessThanOrEqual(TOL_17_KEPLER_ECCENTRIC);
  }, 60_000); // 6 s alone, more under the load of the full suite (the default 5 s timed out once)

  it("e = 0.9, 10 periods forward then back (velocity reversal): |r - r_0| / a <= TOL-18", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0.9));
    it.stepTo(10 * PERIOD_S);
    const s = it.state();
    it.reset({
      tTdbS: 0,
      positionM: s.positionM,
      velocityMPerS: s.velocityMPerS.map((v) => -v),
      gmM3PerS2: s.gmM3PerS2,
      primaryIndex: 0,
    });
    it.stepTo(10 * PERIOD_S);
    expect(relPositionError(it, [A * 0.1, 0])).toBeLessThanOrEqual(TOL_18_REVERSIBILITY);
  });

  it("a test particle in the integrator (option A layout) follows the same orbit as a massless body", () => {
    const a = new Ias15Integrator({ eps: 1e-9, pn: false });
    const b = new Ias15Integrator({ eps: 1e-9, pn: false });
    a.reset(kepler(0.5));
    b.reset(kepler(0.5, true));
    a.stepTo(20 * PERIOD_S);
    b.stepTo(20 * PERIOD_S);
    const sa = a.state();
    const sb = b.state();
    for (let i = 0; i < 3; i++) expect(Math.abs(sa.positionM[3 + i]! - sb.positionM[3 + i]!)).toBeLessThan(1e-9 * A);
  });

  it("energy is conserved to TOL-10 over 40+ periods (e = 0.5, Newton only)", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0.5));
    const s0 = it.state();
    const e0 = specificEnergy(s0.positionM, s0.velocityMPerS);
    let maxDrift = 0;
    for (let i = 0; i < 3000; i++) {
      it.step();
      const s = it.state();
      maxDrift = Math.max(maxDrift, Math.abs(specificEnergy(s.positionM, s.velocityMPerS) / e0 - 1));
    }
    expect(it.state().tTdbS).toBeGreaterThan(40 * PERIOD_S);
    expect(maxDrift).toBeLessThanOrEqual(TOL_10_ENERGY_NEWTON);
  });
});

describe("Ias15Integrator: step control (PRS23, modele-dynamique.md)", () => {
  it("takes ~36 steps per circular orbit and ~97 for e = 0.9 at eps = 1e-9 (validation.md, REBOUND reference, +-25 %)", () => {
    for (const [e, expected] of [
      [0, 36],
      [0.9, 97],
    ] as const) {
      const it = new Ias15Integrator({ eps: 1e-9, pn: false });
      it.reset(kepler(e));
      // Skip the transient of the first steps, then count over 20 periods.
      it.stepTo(2 * PERIOD_S);
      const n0 = it.state().stepCount;
      it.stepTo(22 * PERIOD_S);
      const perOrbit = (it.state().stepCount - n0) / 20;
      expect(perOrbit).toBeGreaterThan(0.75 * expected);
      expect(perOrbit).toBeLessThan(1.25 * expected);
    }
  });

  it("a smaller epsilon needs more steps (7th-root scaling)", () => {
    const count = (eps: number): number => {
      const it = new Ias15Integrator({ eps, pn: false });
      it.reset(kepler(0.3));
      it.stepTo(10 * PERIOD_S);
      return it.state().stepCount;
    };
    expect(count(1e-11)).toBeGreaterThan(count(1e-7));
  });

  it("averages about 2-3 corrector iterations per step after the start-up (R&S 2015 section 2.2)", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0.3));
    let total = 0;
    let steps = 0;
    for (let i = 0; i < 400; i++) {
      const r = it.step();
      if (i >= 20) {
        total += r.iterations;
        steps++;
      }
    }
    expect(total / steps).toBeGreaterThanOrEqual(2);
    expect(total / steps).toBeLessThanOrEqual(4);
  });
});

describe("Ias15Integrator: determinism and bookkeeping", () => {
  it("same input, two instances: bit-identical state after many steps and stepTo", () => {
    const run = (): Float64Array => {
      const it = new Ias15Integrator({ eps: 1e-9, pn: true });
      it.reset(kepler(0.6));
      for (let i = 0; i < 500; i++) it.step();
      it.stepTo(it.state().tTdbS + 1e5);
      const s = it.state();
      return Float64Array.from([...s.positionM, ...s.velocityMPerS, s.tTdbS, s.dtNextS]);
    };
    const a = run();
    const b = run();
    for (let i = 0; i < a.length; i++) expect(Object.is(a[i], b[i])).toBe(true);
  });

  it("stepTo to the end of a normal step agrees with the normal steps to rounding", () => {
    const a = new Ias15Integrator({ eps: 1e-9, pn: true });
    const b = new Ias15Integrator({ eps: 1e-9, pn: true });
    a.reset(kepler(0.4));
    b.reset(kepler(0.4));
    for (let i = 0; i < 50; i++) a.step();
    const tEnd = a.state().tTdbS;
    b.stepTo(tEnd);
    const sa = a.state();
    const sb = b.state();
    for (let i = 0; i < 6; i++) expect(Math.abs(sa.positionM[i]! - sb.positionM[i]!)).toBeLessThan(1e-3);
  });

  it("counts steps, iterations and force evaluations", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    it.reset(kepler(0.2));
    for (let i = 0; i < 30; i++) it.step();
    expect(it.iterationCount).toBeGreaterThanOrEqual(2 * 30);
    // Each step: 1 force evaluation at the start + 7 per iteration.
    expect(it.forceEvalCount).toBeGreaterThanOrEqual(30 * (1 + 7 * 2));
  });

  it("rejects invalid eps and non-finite initial data", () => {
    expect(() => new Ias15Integrator({ eps: 0, pn: true })).toThrow(RangeError);
    expect(() => new Ias15Integrator({ eps: Number.NaN, pn: true })).toThrow(RangeError);
    const it = new Ias15Integrator({ eps: 1e-9, pn: false });
    const s = kepler(0.1);
    expect(() => it.reset({ ...s, tTdbS: Number.NaN })).toThrow(RangeError);
    expect(() => it.reset({ ...s, dtTrialS: -1 })).toThrow(RangeError);
  });

  it("the orbital period of 1 au around the DE440 Sun is a Julian year to 1e-4 (units sanity)", () => {
    expect(Math.abs(PERIOD_S / JULIAN_YEAR_S - 1)).toBeLessThan(1e-4);
  });
});

describe("Ias15Integrator: dtMaxS cap and resume state (D21 review reserves 1 and 2)", () => {
  const CAP_S = 2 * 86_400;

  it("never takes a step longer than dtMaxS, although the natural step of this orbit is about 10 d", () => {
    const it = new Ias15Integrator({ eps: 1e-9, pn: false, dtMaxS: CAP_S });
    it.reset(kepler(0));
    let longest = 0;
    for (let i = 0; i < 80; i++) longest = Math.max(longest, it.step().dtS);
    expect(longest).toBeLessThanOrEqual(CAP_S);
    expect(it.state().dtNextS).toBeLessThanOrEqual(CAP_S);
    // The cap is binding (not just never reached): the step settles exactly on it.
    expect(it.state().dtNextS).toBe(CAP_S);
    // Control: without the cap the same orbit takes much longer steps.
    const free = new Ias15Integrator({ eps: 1e-9, pn: false });
    free.reset(kepler(0));
    let freeLongest = 0;
    for (let i = 0; i < 80; i++) freeLongest = Math.max(freeLongest, free.step().dtS);
    expect(freeLongest).toBeGreaterThan(4 * CAP_S);
  });

  it("dtMaxS is part of the snapshot: restoring into an integrator configured differently keeps the cap", () => {
    const a = new Ias15Integrator({ eps: 1e-9, pn: false, dtMaxS: CAP_S });
    a.reset(kepler(0.1));
    for (let i = 0; i < 12; i++) a.step();
    const snapshot = a.snapshot();
    const b = new Ias15Integrator({ eps: 1e-9, pn: false });
    b.restore(snapshot);
    for (let i = 0; i < 40; i++) {
      const ra = a.step();
      const rb = b.step();
      expect(Object.is(rb.dtS, ra.dtS)).toBe(true);
      expect(rb.dtS).toBeLessThanOrEqual(CAP_S);
    }
    const sa = a.state();
    const sb = b.state();
    for (let i = 0; i < sa.positionM.length; i++) expect(Object.is(sb.positionM[i], sa.positionM[i])).toBe(true);
  });

  it("rejects a snapshot of an older version instead of silently using another cap", () => {
    const a = new Ias15Integrator({ eps: 1e-9, pn: false });
    a.reset(kepler(0));
    a.step();
    const snap = a.snapshot();
    expect(() => new Ias15Integrator().restore({ ...snap, version: snap.version - 1 })).toThrow(TypeError);
  });
});

describe("Ias15Integrator.stepToward: one accepted step per call", () => {
  it("repeated calls reach the target exactly and reproduce stepTo bit for bit", () => {
    const target = 23.7 * 86_400;
    const a = new Ias15Integrator({ eps: 1e-9, pn: false });
    a.reset(kepler(0.3));
    for (let i = 0; i < 6; i++) a.step();
    const b = new Ias15Integrator({ eps: 1e-9, pn: false });
    b.restore(a.snapshot());
    const tFrom = a.timeTdbS;
    a.stepTo(tFrom + target);
    let calls = 0;
    while (b.timeTdbS < tFrom + target) {
      const stepsBefore = b.acceptedStepCount;
      b.stepToward(tFrom + target);
      expect(b.acceptedStepCount - stepsBefore).toBe(1);
      calls++;
    }
    expect(b.timeTdbS).toBe(tFrom + target);
    expect(calls).toBeGreaterThanOrEqual(1);
    const sa = a.state();
    const sb = b.state();
    for (let i = 0; i < sa.positionM.length; i++) expect(Object.is(sb.positionM[i], sa.positionM[i])).toBe(true);
    for (let i = 0; i < sa.velocityMPerS.length; i++) expect(Object.is(sb.velocityMPerS[i], sa.velocityMPerS[i])).toBe(true);
  });
});
