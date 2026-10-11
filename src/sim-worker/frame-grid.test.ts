import { describe, expect, it } from "vitest";
import { FrameGrid } from "./frame-grid.ts";

describe("FrameGrid (sequences.md 2.1)", () => {
  it("has no production while warp = 0, then t_k = T0 + k * warp / rate from k = 1", () => {
    const g = new FrameGrid(1000, 60);
    expect(g.nextTimeTdbS()).toBeNull();
    g.setWarp(6000, 1000);
    expect(g.deltaS).toBe(100);
    expect(g.nextTimeTdbS()).toBe(1100);
    g.advance();
    expect(g.nextTimeTdbS()).toBe(1200);
  });

  it("computes t_k from the anchor, never by accumulation (no drift)", () => {
    const g = new FrameGrid(0, 60);
    g.setWarp(0.1 * 60, 0);
    for (let i = 0; i < 99_999; i++) g.advance();
    expect(g.nextTimeTdbS()).toBe(100_000 * 0.1);
  });

  it("re-anchors at the last emitted frame on a warp change, and only then", () => {
    const g = new FrameGrid(0, 10);
    g.setWarp(10, 0); // delta = 1
    g.advance();
    g.advance(); // frames at 1, 2 produced; next would be 3
    g.setWarp(10, 2); // unchanged warp: grid untouched
    expect(g.nextTimeTdbS()).toBe(3);
    g.setWarp(30, 2); // delta = 3, anchor 2
    expect(g.nextTimeTdbS()).toBe(5);
    g.setWarp(0, 5);
    expect(g.nextTimeTdbS()).toBeNull();
    g.setWarp(10, 5);
    expect(g.nextTimeTdbS()).toBe(6);
  });

  it("targets present + lead frames", () => {
    const g = new FrameGrid(0, 60);
    g.setWarp(60, 0);
    expect(g.targetTdbS(10, 2)).toBe(12);
  });

  it("validates its inputs", () => {
    expect(() => new FrameGrid(Number.NaN, 60)).toThrow(RangeError);
    expect(() => new FrameGrid(0, 0)).toThrow(RangeError);
    const g = new FrameGrid(0, 60);
    expect(() => g.setWarp(-1, 0)).toThrow(RangeError);
    expect(() => g.setWarp(Number.NaN, 0)).toThrow(RangeError);
  });
});
