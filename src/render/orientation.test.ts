import { describe, expect, it } from "vitest";
import { Quaternion, Vector3 } from "three";
import { ROTATION_ELEMENTS, poleDirection, primeMeridianRad, sphereToIcrf } from "./orientation.ts";

const apply = (q: Quaternion, x: number, y: number, z: number) => new Vector3(x, y, z).applyQuaternion(q);

describe("orientation", () => {
  it("maps the Three sphere pole (+Y) to the IAU pole for every catalogued body", () => {
    for (const [name, el] of Object.entries(ROTATION_ELEMENTS)) {
      const q = sphereToIcrf(new Quaternion(), el, 1.234);
      const y = apply(q, 0, 1, 0);
      const pole = poleDirection(el);
      expect(y.x, name).toBeCloseTo(pole[0], 12);
      expect(y.y, name).toBeCloseTo(pole[1], 12);
      expect(y.z, name).toBeCloseTo(pole[2], 12);
    }
  });

  it("Earth's pole is ICRF +Z and the prime meridian at W=0 points to RA 90 deg (IAU node convention)", () => {
    const q = sphereToIcrf(new Quaternion(), ROTATION_ELEMENTS.earth, 0);
    const y = apply(q, 0, 1, 0);
    expect(y.z).toBeCloseTo(1, 12);
    const x = apply(q, 1, 0, 0);
    expect(x.x).toBeCloseTo(0, 12);
    expect(x.y).toBeCloseTo(1, 12);
  });

  it("longitude 0 rotates eastward (counter-clockwise about the pole) as W increases", () => {
    const el = ROTATION_ELEMENTS.saturn;
    const pole = new Vector3(...poleDirection(el));
    const x0 = apply(sphereToIcrf(new Quaternion(), el, 0), 1, 0, 0);
    const x90 = apply(sphereToIcrf(new Quaternion(), el, Math.PI / 2), 1, 0, 0);
    const expected = new Vector3().crossVectors(pole, x0);
    expect(x90.distanceTo(expected)).toBeLessThan(1e-12);
  });

  it("east is the -Z direction of the Three sphere (texture u increases eastward)", () => {
    const el = ROTATION_ELEMENTS.earth;
    const q = sphereToIcrf(new Quaternion(), el, 0.7);
    const pole = new Vector3(0, 0, 1);
    const lon0 = apply(q, 1, 0, 0);
    const east = apply(q, 0, 0, -1);
    expect(east.distanceTo(new Vector3().crossVectors(pole, lon0))).toBeLessThan(1e-12);
  });

  it("primeMeridianRad matches W = W0 + rate d, wrapped to [0, 2 pi)", () => {
    const el = ROTATION_ELEMENTS.earth;
    const days = 9496.5; // T0 = JD 2461041.5 vs J2000
    const expectedDeg = (190.147 + 360.9856235 * days) % 360;
    expect((primeMeridianRad(el, days * 86400) * 180) / Math.PI).toBeCloseTo(expectedDeg, 6);
    const retro = primeMeridianRad(ROTATION_ELEMENTS.venus, 1e9);
    expect(retro).toBeGreaterThanOrEqual(0);
    expect(retro).toBeLessThan(2 * Math.PI);
  });
});
