import { describe, expect, it } from "vitest";
import { RENDER_UNIT_M, relativeUnits, writeCameraRelative } from "./camera-relative.ts";

describe("camera-relative float64 subtraction", () => {
  it("keeps metre-level precision 1 km from a camera sitting at 4.5e12 m (Neptune orbit)", () => {
    const cam = 4.5e12 + 0.123456789;
    const target = cam + 1000.5; // 1 km + 0.5 m away
    const out = new Float32Array(3);
    writeCameraRelative(out, 0, new Float64Array([target, 0, 0]), 0, 1, cam, 0, 0);
    expect(out[0] * RENDER_UNIT_M).toBeCloseTo(1000.5, 3);
  });

  it("is dramatically better than uploading absolute float32 positions", () => {
    const cam = 4.5e12 + 0.123456789;
    const target = cam + 1000.5;
    // Absolute float32 positions: resolution at 4.5e12 m is 2^(42-23) = 5.2e5 m.
    const naive = Math.fround(target) - Math.fround(cam);
    const relative = new Float32Array(1);
    writeCameraRelative(relative, 0, new Float64Array([target, 0, 0]), 0, 1, cam, 0, 0);
    const naiveErr = Math.abs(naive - 1000.5);
    const relErr = Math.abs(relative[0] * RENDER_UNIT_M - 1000.5);
    expect(naiveErr).toBeGreaterThan(1e3);
    expect(relErr).toBeLessThan(1e-3);
  });

  it("converts each triple independently with offsets", () => {
    const src = new Float64Array([9, 9, 9, 1000, 2000, 3000, 4000, 5000, 6000]);
    const out = new Float32Array(2 + 6);
    writeCameraRelative(out, 2, src, 3, 2, 1000, 1000, 1000);
    expect(Array.from(out.slice(2))).toEqual([0, 1, 2, 3, 4, 5]);
    expect(out[0]).toBe(0);
  });

  it("relativeUnits uses render units of 1 km", () => {
    expect(relativeUnits(3e9, 1e9)).toBe(2e6);
  });
});
