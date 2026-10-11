import { describe, expect, it } from "vitest";
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { evaluateStepPolynomial } from "./step-polynomial.ts";

function poly(overrides: Partial<MassiveStepPolynomial> = {}): MassiveStepPolynomial {
  return {
    t0TdbS: 1000,
    dtS: 100,
    bodyCount: 1,
    positionM: new Float64Array([1, 2, 3]),
    velocityMPerS: new Float64Array([4, 5, 6]),
    accelerationMPerS2: new Float64Array([0.1, 0.2, 0.3]),
    b: new Float64Array(21),
    ...overrides,
  };
}

describe("evaluateStepPolynomial", () => {
  it("returns the initial state at t0 exactly", () => {
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    evaluateStepPolynomial(poly(), 1000, pos, vel);
    expect(Array.from(pos)).toEqual([1, 2, 3]);
    expect(Array.from(vel)).toEqual([4, 5, 6]);
  });

  it("constant acceleration: x = x0 + v0 s + a s^2/2, v = v0 + a s", () => {
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    evaluateStepPolynomial(poly(), 1040, pos, vel); // s = 40 s
    expect(pos[0]).toBeCloseTo(1 + 4 * 40 + 0.5 * 0.1 * 1600, 12);
    expect(vel[1]).toBeCloseTo(5 + 0.2 * 40, 12);
  });

  it("first-order term b0: a(h) = a0 + b0 h gives x += b0 dt^2 h^3 / 6, v += b0 dt h^2 / 2", () => {
    const b = new Float64Array(21);
    b[0] = 0.6; // b0, x component of body 0
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    evaluateStepPolynomial(poly({ b }), 1100, pos, vel); // h = 1
    expect(pos[0]).toBeCloseTo(1 + 4 * 100 + 0.5 * 0.1 * 1e4 + (0.6 * 1e4) / 6, 10);
    expect(vel[0]).toBeCloseTo(4 + 0.1 * 100 + (0.6 * 100) / 2, 12);
  });

  it("highest term b6: x += b6 dt^2 h^9 / 72, v += b6 dt h^8 / 8", () => {
    const b = new Float64Array(21);
    b[6 * 3 + 2] = 2; // b6, z component
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    evaluateStepPolynomial(poly({ b }), 1100, pos, vel);
    expect(pos[2]).toBeCloseTo(3 + 6 * 100 + 0.5 * 0.3 * 1e4 + (2 * 1e4) / 72, 9);
    expect(vel[2]).toBeCloseTo(6 + 0.3 * 100 + (2 * 100) / 8, 12);
  });

  it("rejects instants outside the step and inconsistent array lengths", () => {
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    expect(() => evaluateStepPolynomial(poly(), 999, pos, vel)).toThrow(RangeError);
    expect(() => evaluateStepPolynomial(poly(), 1100.5, pos, vel)).toThrow(RangeError);
    expect(() => evaluateStepPolynomial(poly(), 1050, new Float64Array(2), vel)).toThrow(RangeError);
    expect(() => evaluateStepPolynomial(poly({ b: new Float64Array(3) }), 1050, pos, vel)).toThrow(RangeError);
  });
});
