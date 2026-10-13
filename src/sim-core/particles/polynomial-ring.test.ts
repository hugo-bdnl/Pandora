import { describe, expect, it } from "vitest";
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { IAS15_H } from "../integrators/ias15-coefficients.ts";
import { PolynomialRing, packPolynomial, packedPolynomialLength, unpackPolynomial } from "./polynomial-ring.ts";

/** One body, constant position `x` (b = 0, v = 0, a = 0): the position read identifies the polynomial. */
function flatPoly(t0TdbS: number, dtS: number, x: number): MassiveStepPolynomial {
  return {
    t0TdbS,
    dtS,
    bodyCount: 1,
    positionM: new Float64Array([x, 0, 0]),
    velocityMPerS: new Float64Array(3),
    accelerationMPerS2: new Float64Array(3),
    b: new Float64Array(21),
  };
}

function ringOf(t0s: number[], dt: number): PolynomialRing {
  const ring = new PolynomialRing(1);
  t0s.forEach((t0, i) => ring.push(flatPoly(t0, dt, 100 * (i + 1))));
  return ring;
}

describe("packed polynomial layout", () => {
  it("round-trips through pack / unpack and has the documented length", () => {
    const poly = flatPoly(10, 5, 7);
    const packed = packPolynomial(poly, new Float64Array(packedPolynomialLength(1)));
    expect(packed.length).toBe(33);
    const back = unpackPolynomial(packed);
    expect(back.t0TdbS).toBe(10);
    expect(back.dtS).toBe(5);
    expect(back.positionM[0]).toBe(7);
    expect(back.b.length).toBe(21);
  });
});

describe("PolynomialRing", () => {
  it("copies what it is given: later changes of the source do not reach the ring", () => {
    const poly = flatPoly(0, 10, 5);
    const ring = new PolynomialRing(1);
    ring.push(poly);
    (poly.positionM as Float64Array)[0] = 999;
    expect(ring.entry(0).poly.positionM[0]).toBe(5);
  });

  it("indexAt follows t0_k <= t < t0_k + dt_k, the last entry includes its end", () => {
    const ring = ringOf([0, 10, 20, 30], 10);
    expect(ring.indexAt(-1e-9)).toBe(-1);
    expect(ring.indexAt(0)).toBe(0);
    expect(ring.indexAt(9.999999)).toBe(0);
    expect(ring.indexAt(10)).toBe(1);
    expect(ring.indexAt(30)).toBe(3);
    expect(ring.indexAt(40)).toBe(3);
    expect(ring.indexAt(40.5)).toBe(-1);
  });

  it("reads the polynomial that contains the instant, also exactly on a frontier (relative times)", () => {
    const ring = ringOf([0, 10, 20, 30], 10);
    const pos = new Float64Array(3);
    const vel = new Float64Array(3);
    const at = (tRel: number): number => {
      ring.stateAtRelInto(tRel, 0, pos, vel);
      return pos[0]!;
    };
    expect(at(0)).toBe(100);
    expect(at(10 - 1e-9)).toBe(100);
    expect(at(10)).toBe(200);
    expect(at(20)).toBe(300);
    expect(at(40)).toBe(400);
    expect(() => at(40.5)).toThrow(RangeError);
    expect(() => at(-1)).toThrow(RangeError);
  });

  it("dropBefore keeps the entry that contains the instant; truncateFrom removes the tail", () => {
    const ring = ringOf([0, 10, 20, 30], 10);
    expect(ring.dropBefore(15)).toBe(1);
    expect(ring.length).toBe(3);
    expect(ring.entry(0).t0TdbS).toBe(10);
    expect(ring.dropBefore(10)).toBe(0);
    ring.truncateFrom(30);
    expect(ring.length).toBe(2);
    expect(ring.endTdbS).toBe(30);
    ring.truncateFrom(0);
    expect(ring.length).toBe(0);
  });

  it("refuses a polynomial that leaves a gap or has another body count", () => {
    const ring = ringOf([0, 10], 10);
    expect(() => ring.push(flatPoly(25, 10, 1))).toThrow(RangeError);
    expect(() => ring.push({ ...flatPoly(20, 10, 1), bodyCount: 2 })).toThrow(RangeError);
  });

  it("time bound (schema 2.2): with an epoch of 3e9 s, node times from relative times are exact to < 1 microsecond", () => {
    const tg = 3.0e9 + 0.123456789; // ~95 yr after J2000: ulp = 4.8e-7 s
    const dt = 1.6 * 86_400 + 0.37; // massive steps, deliberately not round
    const ring = new PolynomialRing(1);
    for (let j = 0; j < 40; j++) ring.push(flatPoly(tg + j * dt, dt, j));
    const dtStep = 32 * 86_400;
    let worst = 0;
    for (let n = 0; n < 8; n++) {
      const tNodeRel = (n === 0 ? 0 : IAS15_H[n]!) * dtStep;
      const { index, h } = ring.locateRel(tNodeRel, tg);
      const e = ring.entry(index);
      worst = Math.max(worst, Math.abs(e.t0TdbS - tg + h * e.dtS - tNodeRel));
    }
    for (let j = 1; j < 38; j++) {
      const tNodeRel = j * dt + 0.5 * dt;
      const { index, h } = ring.locateRel(tNodeRel, tg);
      const e = ring.entry(index);
      worst = Math.max(worst, Math.abs(e.t0TdbS - tg + h * e.dtS - tNodeRel));
    }
    expect(worst).toBeLessThanOrEqual(1e-6);
  });
});
