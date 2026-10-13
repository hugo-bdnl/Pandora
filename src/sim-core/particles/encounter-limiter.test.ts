import { describe, expect, it } from "vitest";
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { AU_M, ENCOUNTER_MARGIN_M, GM_SUN_M3_PER_S2 } from "../constants/constants.ts";
import { computeBodyShells, encounterStepLimitS, osculatingShell, shellsOverlap } from "./encounter-limiter.ts";

const MU = GM_SUN_M3_PER_S2;

/** Osculating shell of a Keplerian orbit of semi-major axis a and eccentricity e, at perihelion. */
function shellAtPerihelion(a: number, e: number): [number, number] {
  const rp = a * (1 - e);
  const vp = Math.sqrt((MU * (1 + e)) / rp);
  const out = new Float64Array(2);
  osculatingShell(MU, rp, 0, 0, 0, vp, 0, out);
  return [out[0]!, out[1]!];
}

describe("osculatingShell (schema 2.5: perihelion q and aphelion Q)", () => {
  it("circular orbit: q = Q = a", () => {
    const [q, Q] = shellAtPerihelion(AU_M, 0);
    expect(q / AU_M).toBeCloseTo(1, 12);
    expect(Q / AU_M).toBeCloseTo(1, 12);
  });

  it("elliptic orbit: q = a (1 - e), Q = a (1 + e), from any point of the orbit", () => {
    const [q, Q] = shellAtPerihelion(2.5 * AU_M, 0.3);
    expect(q / (2.5 * AU_M)).toBeCloseTo(0.7, 12);
    expect(Q / (2.5 * AU_M)).toBeCloseTo(1.3, 12);
    // Same orbit seen at the aphelion (velocity reversed in direction).
    const ra = 2.5 * AU_M * 1.3;
    const va = Math.sqrt((MU * (1 - 0.3)) / ra);
    const out = new Float64Array(2);
    osculatingShell(MU, -ra, 0, 0, 0, -va, 0, out);
    expect(out[0]! / (2.5 * AU_M)).toBeCloseTo(0.7, 10);
    expect(out[1]! / (2.5 * AU_M)).toBeCloseTo(1.3, 10);
  });

  it("unbound orbit: Q is infinite and q is the periapsis of the hyperbola", () => {
    // Hyperbola with periapsis 1 au and speed at periapsis 1.5 x escape speed: e = 2 (1.5^2) - 1 = 1.25.
    const rp = AU_M;
    const vp = 1.5 * Math.sqrt((2 * MU) / rp);
    const out = new Float64Array(2);
    osculatingShell(MU, rp, 0, 0, 0, vp, 0, out);
    expect(out[0]).toBeCloseTo(rp, -1);
    expect(out[1]).toBe(Number.POSITIVE_INFINITY);
  });
});

describe("shellsOverlap: [q_p - m, Q_p + m] meets [q_j, Q_j]", () => {
  it("is true when the shells intersect, false when separated by more than the margin", () => {
    const m = 0.05 * AU_M;
    expect(shellsOverlap(2.0 * AU_M, 2.5 * AU_M, 2.4 * AU_M, 3.0 * AU_M, m)).toBe(true);
    expect(shellsOverlap(2.0 * AU_M, 2.5 * AU_M, 2.54 * AU_M, 3.0 * AU_M, m)).toBe(true); // within the margin
    expect(shellsOverlap(2.0 * AU_M, 2.5 * AU_M, 2.6 * AU_M, 3.0 * AU_M, m)).toBe(false);
    expect(shellsOverlap(3.0 * AU_M, 3.5 * AU_M, 1.0 * AU_M, 2.9 * AU_M, m)).toBe(false);
    expect(shellsOverlap(3.0 * AU_M, 3.5 * AU_M, 1.0 * AU_M, 2.96 * AU_M, m)).toBe(true);
    // An unbound particle (Q = infinity) overlaps everything beyond its periapsis.
    expect(shellsOverlap(1.0 * AU_M, Number.POSITIVE_INFINITY, 5 * AU_M, 5 * AU_M, m)).toBe(true);
  });
});

describe("encounterStepLimitS: dt <= eta (|d| - R) / |v_rel|, eta = 0.5", () => {
  it("scales with the distance to the surface and the relative speed", () => {
    expect(encounterStepLimitS(1e9, 1e8, 1e4)).toBeCloseTo(0.5 * 9e8 / 1e4, 6);
    expect(encounterStepLimitS(1e9, 0, 2e4)).toBeCloseTo(0.5 * 1e9 / 2e4, 6);
  });
  it("is zero inside the body and infinite for a zero relative speed", () => {
    expect(encounterStepLimitS(5e7, 1e8, 1e4)).toBe(0);
    expect(encounterStepLimitS(1e9, 1e8, 0)).toBe(Number.POSITIVE_INFINITY);
  });
});

describe("computeBodyShells: shells of the massive bodies from a step polynomial", () => {
  function system(): { poly: MassiveStepPolynomial; gm: Float64Array } {
    const gm = new Float64Array([MU, 3.986e14, 1.267e17]);
    const vc = (r: number): number => Math.sqrt(MU / r);
    return {
      gm,
      poly: {
        t0TdbS: 0,
        dtS: 86_400,
        bodyCount: 3,
        positionM: new Float64Array([0, 0, 0, AU_M, 0, 0, 0, 5.2 * AU_M, 0]),
        velocityMPerS: new Float64Array([0, 0, 0, 0, vc(AU_M), 0, -vc(5.2 * AU_M), 0, 0]),
        accelerationMPerS2: new Float64Array(9),
        b: new Float64Array(63),
      },
    };
  }

  it("gives the primary no shell, circular planets q = Q = a and a margin of 3 Hill radii + 0.01 au", () => {
    const { poly, gm } = system();
    const out = new Float64Array(9);
    computeBodyShells(poly, gm, 0, out);
    expect(out[0]).toBe(Number.POSITIVE_INFINITY); // primary: q = +inf, Q = -inf (never a candidate)
    expect(out[1]).toBe(Number.NEGATIVE_INFINITY);
    expect(out[3]! / AU_M).toBeCloseTo(1, 4);
    expect(out[4]! / AU_M).toBeCloseTo(1, 4);
    const hillEarth = AU_M * Math.cbrt(gm[1]! / (3 * (MU + 0)));
    expect(out[5]!).toBeCloseTo(3 * hillEarth + ENCOUNTER_MARGIN_M, -5);
    expect(out[6]! / (5.2 * AU_M)).toBeCloseTo(1, 2); // v_circ built with mu_sun alone: a is off by ~mu_j/mu_sun
    const jupiterMargin = out[8]!;
    expect(jupiterMargin).toBeGreaterThan(0.3 * AU_M); // 3 R_H(Jupiter) ~ 0.9 au
  });

  it("a massless body (GM = 0) is never a candidate", () => {
    const { poly, gm } = system();
    gm[1] = 0;
    const out = new Float64Array(9);
    computeBodyShells(poly, gm, 0, out);
    expect(out[3]).toBe(Number.POSITIVE_INFINITY);
    expect(out[4]).toBe(Number.NEGATIVE_INFINITY);
  });
});
