import { describe, expect, it } from "vitest";
import { distribution, percentileSorted } from "./stats.ts";

describe("stats", () => {
  it("computes interpolated percentiles", () => {
    const s = Float64Array.from([1, 2, 3, 4, 5]);
    expect(percentileSorted(s, 50)).toBe(3);
    expect(percentileSorted(s, 0)).toBe(1);
    expect(percentileSorted(s, 100)).toBe(5);
    expect(percentileSorted(s, 25)).toBe(2);
    expect(percentileSorted(s, 99)).toBeCloseTo(4.96, 12);
    expect(percentileSorted(new Float64Array(0), 50)).toBeNull();
  });

  it("ignores NaN and honours the range", () => {
    const d = distribution([100, Number.NaN, 1, 2, 3, 4, Number.NaN, 5, 100], 2, 8);
    expect(d.count).toBe(5);
    expect(d.median).toBe(3);
    expect(d.min).toBe(1);
    expect(d.max).toBe(5);
    expect(d.mean).toBe(3);
  });

  it("returns nulls when nothing was measured", () => {
    const d = distribution([Number.NaN, Number.NaN]);
    expect(d.count).toBe(0);
    expect(d.median).toBeNull();
    expect(d.p99).toBeNull();
  });
});
