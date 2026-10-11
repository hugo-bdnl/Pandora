import { describe, expect, it } from "vitest";
import { massiveFloatOffset, particleFloatOffset, stateFrameFloatCount } from "../../contracts/index.ts";
import { packStateFrame } from "./pack-state-frame.ts";

describe("packStateFrame (StateFrame layout of contracts)", () => {
  const massiveCount = 2;
  const particleCount = 3;
  // body i, component c -> 100 i + c; particle k -> 1000 + 10 k + c
  const pos = Float64Array.from({ length: 15 }, (_, q) => {
    const e = Math.floor(q / 3);
    return (e < 2 ? 100 * e : 1000 + 10 * (e - 2)) + (q % 3);
  });
  const vel = Float64Array.from({ length: 15 }, (_, q) => -1 - q);

  it("interleaves massive position+velocity then particle positions", () => {
    const out = new Float64Array(stateFrameFloatCount(massiveCount, particleCount)).fill(NaN);
    packStateFrame(pos, vel, massiveCount, particleCount, out);
    const o1 = massiveFloatOffset(1);
    expect(Array.from(out.slice(o1, o1 + 6))).toEqual([100, 101, 102, -4, -5, -6]);
    const o2 = particleFloatOffset(massiveCount, 2);
    expect(Array.from(out.slice(o2, o2 + 3))).toEqual([1020, 1021, 1022]);
    expect(out.every(Number.isFinite)).toBe(true);
  });

  it("accepts an oversized output and rejects a short one", () => {
    const need = stateFrameFloatCount(massiveCount, particleCount);
    expect(() => packStateFrame(pos, vel, massiveCount, particleCount, new Float64Array(need + 5))).not.toThrow();
    expect(() => packStateFrame(pos, vel, massiveCount, particleCount, new Float64Array(need - 1))).toThrow(RangeError);
    expect(() => packStateFrame(pos.slice(0, 6), vel, massiveCount, particleCount, new Float64Array(need))).toThrow(RangeError);
  });
});
