import { describe, expect, it } from "vitest";
import {
  createInterpolatedState,
  hermiteDerivative,
  hermiteValue,
  interpolateFrames,
} from "./interpolator.ts";

/** Frame with one body following p(t) = c0 + c1 t + c2 t^2 + c3 t^3 per axis, plus one particle. */
function cubicFrame(t: number, coeffs: readonly (readonly number[])[], particle: readonly number[]): Float64Array {
  const f = new Float64Array(6 + 3);
  for (let c = 0; c < 3; c++) {
    const [c0, c1, c2, c3] = coeffs[c];
    f[c] = c0 + c1 * t + c2 * t * t + c3 * t * t * t;
    f[3 + c] = c1 + 2 * c2 * t + 3 * c3 * t * t;
    f[6 + c] = particle[c];
  }
  return f;
}

describe("hermite", () => {
  it("is exact for cubic polynomials (value and derivative)", () => {
    const poly = (t: number) => 3 - 2 * t + 0.5 * t * t + 0.1 * t ** 3;
    const dpoly = (t: number) => -2 + t + 0.3 * t * t;
    const t0 = 2;
    const t1 = 9;
    for (const t of [2, 3.3, 5.5, 8.9, 9]) {
      const s = (t - t0) / (t1 - t0);
      expect(hermiteValue(poly(t0), dpoly(t0), poly(t1), dpoly(t1), t1 - t0, s)).toBeCloseTo(poly(t), 11);
      expect(hermiteDerivative(poly(t0), dpoly(t0), poly(t1), dpoly(t1), t1 - t0, s)).toBeCloseTo(dpoly(t), 11);
    }
  });

  it("reproduces the end points exactly", () => {
    expect(hermiteValue(1, 5, 7, -3, 10, 0)).toBe(1);
    expect(hermiteValue(1, 5, 7, -3, 10, 1)).toBe(7);
  });
});

describe("interpolateFrames", () => {
  const coeffs = [
    [1e9, 3e4, -2e-3, 1e-10],
    [-4e9, 1e4, 1e-3, 0],
    [2e8, 0, 5e-4, -2e-11],
  ];

  it("interpolates a cubic trajectory exactly and particles linearly", () => {
    const a = cubicFrame(0, coeffs, [0, 0, 0]);
    const b = cubicFrame(5e5, coeffs, [10, 20, 30]);
    const out = createInterpolatedState(1, 1);
    interpolateFrames(out, a, 0, b, 5e5, 1.25e5);
    const expected = cubicFrame(1.25e5, coeffs, [0, 0, 0]);
    for (let c = 0; c < 3; c++) {
      expect(out.bodyPositionM[c]).toBeCloseTo(expected[c], 3);
      expect(out.bodyVelocityMPerS[c]).toBeCloseTo(expected[3 + c], 9);
      expect(out.particlePositionM[c]).toBeCloseTo([2.5, 5, 7.5][c], 12);
    }
    expect(out.tTdbS).toBe(1.25e5);
  });

  it("beats linear interpolation on a Moon-like orbit at 1 yr/s spacing (about 6 days)", () => {
    // Circular orbit radius 3.844e8 m, period 27.32 d, frames 6.09 d apart.
    const r = 3.844e8;
    const w = (2 * Math.PI) / (27.32 * 86400);
    const frame = (t: number) => {
      const f = new Float64Array(6);
      f[0] = r * Math.cos(w * t);
      f[1] = r * Math.sin(w * t);
      f[3] = -r * w * Math.sin(w * t);
      f[4] = r * w * Math.cos(w * t);
      return f;
    };
    const h = 5.26e5;
    const tMid = h / 2;
    const out = createInterpolatedState(1, 0);
    interpolateFrames(out, frame(0), 0, frame(h), h, tMid);
    const truth = frame(tMid);
    const hermiteErr = Math.hypot(out.bodyPositionM[0] - truth[0], out.bodyPositionM[1] - truth[1]);
    const a = frame(0);
    const b = frame(h);
    const linErr = Math.hypot((a[0] + b[0]) / 2 - truth[0], (a[1] + b[1]) / 2 - truth[1]);
    // The Moon turns 80 degrees between two frames at 1 yr/s: linear is off by 23 % of the orbit radius
    // (about 90 000 km), Hermite by about 1 % (about 3 700 km, measured 2026-10-11).
    expect(linErr).toBeGreaterThan(5e7);
    expect(hermiteErr).toBeLessThan(linErr / 20);
    expect(hermiteErr / r).toBeLessThan(0.015);
  });

  it("clamps outside the interval and handles a degenerate interval without NaN", () => {
    const a = cubicFrame(0, coeffs, [1, 1, 1]);
    const b = cubicFrame(100, coeffs, [2, 2, 2]);
    const out = createInterpolatedState(1, 1);
    interpolateFrames(out, a, 0, b, 100, -50);
    expect(out.tTdbS).toBe(0);
    expect(out.bodyPositionM[0]).toBe(a[0]);
    interpolateFrames(out, a, 0, b, 100, 500);
    expect(out.tTdbS).toBe(100);
    expect(out.bodyPositionM[0]).toBeCloseTo(b[0], 6);
    interpolateFrames(out, a, 7, a, 7, 7);
    expect(Number.isNaN(out.bodyPositionM[0])).toBe(false);
    expect(out.bodyPositionM[0]).toBe(a[0]);
  });

  it("accepts non uniform spacing", () => {
    const a = cubicFrame(0, coeffs, [0, 0, 0]);
    const b = cubicFrame(3e5, coeffs, [0, 0, 0]);
    const out = createInterpolatedState(1, 1);
    interpolateFrames(out, a, 0, b, 3e5, 1e5);
    expect(out.bodyPositionM[0]).toBeCloseTo(cubicFrame(1e5, coeffs, [0, 0, 0])[0], 3);
  });
});
