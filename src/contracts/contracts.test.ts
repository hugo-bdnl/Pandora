import { describe, expect, it } from "vitest";
import {
  BYTES_PER_FLOAT64,
  massiveFloatOffset,
  particleFloatOffset,
  stateFrameByteLength,
  stateFrameFloatCount,
} from "./index.ts";

describe("StateFrame layout", () => {
  it("R1 scene: 14 bodies + 10^4 particles = 6*14 + 3*10^4 floats (~240 kB, ADR-0007)", () => {
    expect(stateFrameFloatCount(14, 10_000)).toBe(84 + 30_000);
    expect(stateFrameByteLength(14, 10_000)).toBe(8 * 30_084);
  });

  it("places bodies then particles without overlap", () => {
    expect(massiveFloatOffset(0)).toBe(0);
    expect(massiveFloatOffset(13)).toBe(78);
    expect(particleFloatOffset(14, 0)).toBe(84);
    expect(particleFloatOffset(14, 9_999)).toBe(84 + 3 * 9_999);
    // last particle's z is the last float of the frame
    expect(particleFloatOffset(14, 9_999) + 3).toBe(stateFrameFloatCount(14, 10_000));
    expect(BYTES_PER_FLOAT64).toBe(Float64Array.BYTES_PER_ELEMENT);
  });
});
