import { describe, expect, it } from "vitest";
import { AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S } from "../constants/constants.ts";
import { describeIntegratorContract } from "./integrator-contract.testkit.ts";
import { LeapfrogIntegrator } from "./leapfrog.ts";

describeIntegratorContract("LeapfrogIntegrator", () => new LeapfrogIntegrator({ dtS: 0.25 * DAY_S, pn: true }));

describe("LeapfrogIntegrator", () => {
  it("passes a circular Kepler orbit test with its own order-2 tolerance (ENF-10)", () => {
    // Order-2 scheme: phase error ~ (n dt)^2 / 24 per radian; with dt = P/2000 the radius stays within 1e-5 a
    // over 10 periods (own tolerance of the second integrator, not a TOL-xx of IAS15).
    const lf = new LeapfrogIntegrator({ dtS: JULIAN_YEAR_S / 2000, pn: false });
    const v = Math.sqrt(GM_SUN_M3_PER_S2 / AU_M);
    lf.reset({
      tTdbS: 0,
      positionM: new Float64Array([0, 0, 0, AU_M, 0, 0]),
      velocityMPerS: new Float64Array([0, 0, 0, 0, v, 0]),
      gmM3PerS2: new Float64Array([GM_SUN_M3_PER_S2, 1]),
      primaryIndex: 0,
    });
    let maxErr = 0;
    for (let i = 0; i < 20_000; i++) {
      lf.step();
      const s = lf.state();
      const r = Math.hypot(s.positionM[3]! - s.positionM[0]!, s.positionM[4]! - s.positionM[1]!);
      maxErr = Math.max(maxErr, Math.abs(r - AU_M) / AU_M);
    }
    expect(maxErr).toBeLessThan(1e-5);
  });

  it("massive bodies are bit-identical with or without test particles (fixed step)", () => {
    const a = new LeapfrogIntegrator({ dtS: DAY_S, pn: true });
    const b = new LeapfrogIntegrator({ dtS: DAY_S, pn: true });
    const s0 = {
      tTdbS: 0,
      positionM: new Float64Array([0, 0, 0, AU_M, 0, 0, 2 * AU_M, 0, 0]),
      velocityMPerS: new Float64Array([0, 0, 0, 0, 29780, 0, 0, 21000, 0]),
      gmM3PerS2: new Float64Array([GM_SUN_M3_PER_S2, 3.986e14]),
      primaryIndex: 0,
    };
    a.reset({ ...s0, testParticleCount: 1 });
    b.reset({ ...s0, positionM: s0.positionM.slice(0, 6), velocityMPerS: s0.velocityMPerS.slice(0, 6) });
    for (let i = 0; i < 500; i++) {
      a.step();
      b.step();
    }
    const sa = a.state();
    const sb = b.state();
    for (let i = 0; i < 6; i++) {
      expect(Object.is(sa.positionM[i], sb.positionM[i])).toBe(true);
      expect(Object.is(sa.velocityMPerS[i], sb.velocityMPerS[i])).toBe(true);
    }
  });
});
