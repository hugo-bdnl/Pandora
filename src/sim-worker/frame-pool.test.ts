import { describe, expect, it } from "vitest";
import { FramePool } from "./frame-pool.ts";

describe("FramePool (ADR-0007)", () => {
  it("preallocates, reuses released buffers and counts only real allocations", () => {
    const pool = new FramePool(80, 3);
    expect(pool.allocationCount).toBe(3);
    const a = pool.acquire();
    const b = pool.acquire();
    const c = pool.acquire();
    expect(pool.freeCount).toBe(0);
    const d = pool.acquire(); // pool exhausted: counted allocation
    expect(pool.allocationCount).toBe(4);
    for (const x of [a, b, c, d]) expect(pool.release(x)).toBe(true);
    pool.acquire();
    pool.acquire();
    pool.acquire();
    pool.acquire();
    expect(pool.allocationCount).toBe(4);
  });

  it("ignores buffers of another size (wrong layout or already transferred)", () => {
    const pool = new FramePool(80, 1);
    expect(pool.release(new ArrayBuffer(16))).toBe(false);
    const buffer = pool.acquire();
    structuredClone(buffer, { transfer: [buffer] });
    expect(pool.release(buffer)).toBe(false);
    expect(pool.freeCount).toBe(0);
  });

  it("validates construction", () => {
    expect(() => new FramePool(7, 1)).toThrow(RangeError);
    expect(() => new FramePool(8, -1)).toThrow(RangeError);
  });
});
