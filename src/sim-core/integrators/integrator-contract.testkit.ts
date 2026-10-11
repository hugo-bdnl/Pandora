/**
 * Contract tests every `Integrator` implementation must pass (Leapfrog now, Ias15Integrator in L2).
 * Imported by `*.test.ts` files only; never by production code.
 */
import { describe, expect, it } from "vitest";
import { AU_M, GM_SUN_M3_PER_S2 } from "../constants/constants.ts";
import type { Integrator, IntegratorInitialState, IntegratorState } from "./integrator.ts";

/** Margin for dense-output end-point consistency, relative to |x|: rounding of the polynomial evaluation. */
const DENSE_END_POINT_ROUNDING_MARGIN = 1e-12;

/** Sun at origin, a planet on a circular 1 au orbit, a second at 0.4 au, optional test particles at 2 au. */
export function makeSolarInitialState(options: { particles?: number; dtTrialS?: number } = {}): IntegratorInitialState {
  const p = options.particles ?? 0;
  const n = 3;
  const pos = new Float64Array(3 * (n + p));
  const vel = new Float64Array(3 * (n + p));
  const gm = new Float64Array([GM_SUN_M3_PER_S2, 3.986004355e14, 2.2032e13]);
  const radii = [0, AU_M, 0.4 * AU_M];
  for (let i = 1; i < n; i++) {
    pos[3 * i] = radii[i]!;
    vel[3 * i + 1] = Math.sqrt(GM_SUN_M3_PER_S2 / radii[i]!);
  }
  for (let k = 0; k < p; k++) {
    const a = (2 + 0.1 * k) * AU_M;
    pos[3 * (n + k) + 1] = a;
    vel[3 * (n + k)] = -Math.sqrt(GM_SUN_M3_PER_S2 / a);
  }
  return {
    tTdbS: 7.88e8,
    positionM: pos,
    velocityMPerS: vel,
    gmM3PerS2: gm,
    primaryIndex: 0,
    testParticleCount: p,
    ...(options.dtTrialS !== undefined ? { dtTrialS: options.dtTrialS } : {}),
  };
}

function sameBits(a: Float64Array, b: Float64Array): boolean {
  if (a.length !== b.length) return false;
  for (let i = 0; i < a.length; i++) if (!Object.is(a[i], b[i])) return false;
  return true;
}

function sameState(a: IntegratorState, b: IntegratorState): boolean {
  return (
    Object.is(a.tTdbS, b.tTdbS) &&
    Object.is(a.dtNextS, b.dtNextS) &&
    a.stepCount === b.stepCount &&
    sameBits(a.positionM, b.positionM) &&
    sameBits(a.velocityMPerS, b.velocityMPerS)
  );
}

export function describeIntegratorContract(name: string, create: () => Integrator): void {
  describe(`Integrator contract: ${name}`, () => {
    const fresh = (particles = 2): Integrator => {
      const it = create();
      it.reset(makeSolarInitialState({ particles }));
      return it;
    };

    it("reset sets counts and state; state() returns copies", () => {
      const it = fresh();
      expect(it.massiveCount).toBe(3);
      expect(it.testParticleCount).toBe(2);
      const s = it.state();
      expect(s.positionM.length).toBe(15);
      expect(s.gmM3PerS2.length).toBe(3);
      expect(s.primaryIndex).toBe(0);
      s.positionM[0] = 123;
      expect(it.state().positionM[0]).toBe(0);
    });

    it("reset accepts a different body count (events: spawn / remove) and rejects inconsistent input", () => {
      const it = fresh(2);
      const smaller = makeSolarInitialState({ particles: 0 });
      it.reset({
        ...smaller,
        positionM: smaller.positionM.slice(0, 6),
        velocityMPerS: smaller.velocityMPerS.slice(0, 6),
        gmM3PerS2: smaller.gmM3PerS2.slice(0, 2),
      });
      expect(it.massiveCount).toBe(2);
      expect(it.testParticleCount).toBe(0);
      it.step();
      expect(() => it.reset({ ...smaller, gmM3PerS2: new Float64Array(2) })).toThrow(RangeError);
      expect(() => it.reset({ ...smaller, primaryIndex: 7 })).toThrow(RangeError);
    });

    it("step advances time monotonically; stepTo lands exactly and refuses non-future targets", () => {
      const it = fresh();
      const r1 = it.step();
      expect(r1.tEndTdbS).toBeGreaterThan(r1.tStartTdbS);
      expect(it.state().tTdbS).toBe(r1.tEndTdbS);
      const target = it.state().tTdbS + 0.37 * r1.dtS;
      const r2 = it.stepTo(target);
      expect(it.state().tTdbS).toBe(target);
      expect(r2.tEndTdbS).toBe(target);
      expect(() => it.stepTo(target)).toThrow(RangeError);
      expect(() => it.stepTo(target - 1)).toThrow(RangeError);
    });

    it("test particles feel the massive bodies and exert nothing on them", () => {
      const withParticles = fresh(2);
      const without = fresh(0);
      for (let i = 0; i < 20; i++) {
        withParticles.step();
        without.step();
      }
      const a = withParticles.state();
      const b = without.state();
      // Fixed or adaptive, the massive bodies must not move differently by more than rounding of the
      // step control (exactly equal for fixed-step schemes; option A of ADR-0008 may differ at rounding level).
      for (let i = 0; i < 9; i++) expect(a.positionM[i]).toBeCloseTo(b.positionM[i]!, 3);
      // Particle 0 started at 2 au with a circular speed: it has moved.
      expect(a.positionM[9]).not.toBe(0);
    });

    it("snapshot is structured-clone-able and restore gives a bit-identical continuation", () => {
      const a = fresh();
      for (let i = 0; i < 7; i++) a.step();
      const snap = structuredClone(a.snapshot());
      const tail = (it: Integrator): IntegratorState => {
        for (let i = 0; i < 25; i++) it.step();
        it.stepTo(it.state().tTdbS + 1234.5);
        for (let i = 0; i < 5; i++) it.step();
        return it.state();
      };
      const expected = tail(a);

      // Same instance, rewound.
      a.restore(snap);
      expect(sameState(tail(a), expected)).toBe(true);

      // Another instance in a different configuration (other body counts, other time).
      const b = create();
      b.reset({ ...makeSolarInitialState({ particles: 0 }), tTdbS: 1 });
      b.restore(snap);
      expect(b.massiveCount).toBe(3);
      expect(b.testParticleCount).toBe(2);
      expect(sameState(tail(b), expected)).toBe(true);
    });

    it("restore then stepTo(t_c) is reproducible (reject-step-then-cut, EF-24)", () => {
      const it = fresh();
      for (let i = 0; i < 3; i++) it.step();
      const snap = it.snapshot();
      const accepted = it.step();
      const tc = accepted.tStartTdbS + 0.42 * accepted.dtS;
      it.restore(snap);
      it.stepTo(tc);
      const first = it.state();
      it.restore(snap);
      it.stepTo(tc);
      expect(sameState(it.state(), first)).toBe(true);
      expect(first.tTdbS).toBe(tc);
    });

    it("restore rejects a snapshot of another kind or version", () => {
      const it = fresh();
      const snap = it.snapshot();
      expect(() => it.restore({ ...snap, kind: "other" })).toThrow(TypeError);
      expect(() => it.restore({ ...snap, version: snap.version + 1 })).toThrow(TypeError);
    });

    it("dense output: start of step is exact, end of step matches the state, outside throws", () => {
      const it = fresh();
      expect(() => it.denseOutputInto(it.state().tTdbS, new Float64Array(15), new Float64Array(15))).toThrow(RangeError);
      const before = it.state();
      const r = it.step();
      const after = it.state();
      const pos = new Float64Array(15);
      const vel = new Float64Array(15);
      it.denseOutputInto(r.tStartTdbS, pos, vel);
      expect(sameBits(pos, before.positionM)).toBe(true);
      expect(sameBits(vel, before.velocityMPerS)).toBe(true);
      it.denseOutputInto(r.tEndTdbS, pos, vel);
      for (let i = 0; i < 15; i++) {
        expect(Math.abs(pos[i]! - after.positionM[i]!)).toBeLessThanOrEqual(DENSE_END_POINT_ROUNDING_MARGIN * (Math.abs(after.positionM[i]!) + 1));
        expect(Math.abs(vel[i]! - after.velocityMPerS[i]!)).toBeLessThanOrEqual(DENSE_END_POINT_ROUNDING_MARGIN * (Math.abs(after.velocityMPerS[i]!) + 1));
      }
      const mid = it.denseOutput(r.tStartTdbS + 0.5 * r.dtS);
      expect(mid.positionM.length).toBe(15);
      expect(() => it.denseOutputInto(r.tEndTdbS + 1, pos, vel)).toThrow(RangeError);
      expect(() => it.denseOutputInto(r.tStartTdbS - 1, pos, vel)).toThrow(RangeError);
    });

    it("stepPolynomial covers the massive bodies and reproduces the dense output", () => {
      const it = fresh();
      const r = it.step();
      const poly = it.stepPolynomial();
      expect(poly.bodyCount).toBe(3);
      expect(poly.t0TdbS).toBe(r.tStartTdbS);
      expect(poly.dtS).toBe(r.dtS);
      expect(poly.b.length).toBe(7 * 9);
      const t = r.tStartTdbS + 0.3 * r.dtS;
      const dense = it.denseOutput(t);
      // Evaluate with the pure function through a dynamic import to keep the testkit implementation-agnostic.
      return import("./step-polynomial.ts").then(({ evaluateStepPolynomial }) => {
        const pos = new Float64Array(9);
        const vel = new Float64Array(9);
        evaluateStepPolynomial(poly, t, pos, vel);
        for (let i = 0; i < 9; i++) {
          expect(pos[i]).toBe(dense.positionM[i]);
          expect(vel[i]).toBe(dense.velocityMPerS[i]);
        }
      });
    });

    it("methods throw before any reset", () => {
      const it = create();
      expect(() => it.step()).toThrow();
    });
  });
}
