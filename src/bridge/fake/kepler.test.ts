import { describe, expect, it } from "vitest";
import { AU_M, keplerState, orbitFromEclipticElements, solveKepler } from "./kepler.ts";

const GM_SUN = 1.32712440018e20; // indicative, only used to build self-consistent test orbits

function earthLikeOrbit(e: number, inclinationDeg = 0) {
  const aM = AU_M;
  return orbitFromEclipticElements({
    aM,
    e,
    inclinationRad: (inclinationDeg * Math.PI) / 180,
    ascendingNodeRad: 0.7,
    argPeriapsisRad: 1.9,
    meanAnomalyAtEpochRad: 0.3,
    tEpochTdbS: 0,
    meanMotionRadPerS: Math.sqrt(GM_SUN / aM ** 3),
  });
}

describe("solveKepler", () => {
  it("satisfies Kepler's equation for a range of e and M", () => {
    for (const e of [0, 0.1, 0.5, 0.9, 0.99]) {
      for (let m = -7; m <= 7; m += 0.37) {
        const big = solveKepler(m, e);
        const wrapped = ((m + Math.PI) % (2 * Math.PI) + 2 * Math.PI) % (2 * Math.PI) - Math.PI;
        expect(big - e * Math.sin(big)).toBeCloseTo(wrapped, 10);
      }
    }
  });
});

describe("keplerState", () => {
  it("conserves the vis-viva energy and angular momentum", () => {
    const orbit = earthLikeOrbit(0.3, 12);
    const s = new Float64Array(6);
    let h0 = Number.NaN;
    for (let t = 0; t < 4e7; t += 1.3e6) {
      keplerState(orbit, t, s, 0, 3);
      const r = Math.hypot(s[0], s[1], s[2]);
      const v2 = s[3] ** 2 + s[4] ** 2 + s[5] ** 2;
      expect(v2 / 2 - GM_SUN / r).toBeCloseTo(-GM_SUN / (2 * orbit.aM), -3); // |diff| < 500 J/kg on ~4.4e8 J/kg (1e-6)
      const hx = s[1] * s[5] - s[2] * s[4];
      const hy = s[2] * s[3] - s[0] * s[5];
      const hz = s[0] * s[4] - s[1] * s[3];
      const h = Math.hypot(hx, hy, hz);
      if (Number.isNaN(h0)) h0 = h;
      expect(Math.abs(h / h0 - 1)).toBeLessThan(1e-12);
    }
  });

  it("velocity is the time derivative of position", () => {
    const orbit = earthLikeOrbit(0.55, 30);
    const a = new Float64Array(6);
    const lo = new Float64Array(3);
    const hi = new Float64Array(3);
    const dt = 10;
    for (const t of [0, 5e6, 1.7e7]) {
      keplerState(orbit, t, a, 0, 3);
      keplerState(orbit, t - dt, lo, 0, -1);
      keplerState(orbit, t + dt, hi, 0, -1);
      for (let c = 0; c < 3; c++) expect(a[3 + c]).toBeCloseTo((hi[c] - lo[c]) / (2 * dt), 4);
    }
  });

  it("returns to the same point after one period and honours the plane inclination", () => {
    const orbit = earthLikeOrbit(0.2, 20);
    const period = (2 * Math.PI) / orbit.meanMotionRadPerS;
    const a = new Float64Array(3);
    const b = new Float64Array(3);
    keplerState(orbit, 1e6, a, 0, -1);
    keplerState(orbit, 1e6 + period, b, 0, -1);
    for (let c = 0; c < 3; c++) expect(b[c]).toBeCloseTo(a[c], 0);
    // orbit normal (p x q) makes angle 20 deg with the ecliptic normal (0, -sin eps, cos eps)
    const ny = orbit.pz * orbit.qx - orbit.px * orbit.qz;
    const nz = orbit.px * orbit.qy - orbit.py * orbit.qx;
    const eps = (84381.406 / 3600) * (Math.PI / 180);
    const cosAngle = -ny * Math.sin(eps) + nz * Math.cos(eps);
    expect((Math.acos(cosAngle) * 180) / Math.PI).toBeCloseTo(20, 6);
  });
});
