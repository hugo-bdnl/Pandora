import { describe, expect, it } from "vitest";
import { PresentationClock } from "./presentation-clock.ts";

describe("PresentationClock", () => {
  it("advances by warp x real time", () => {
    const c = new PresentationClock(1000, 10);
    c.start(0);
    expect(c.tick(100, 1e9)).toBeCloseTo(1001, 9);
    expect(c.tick(200, 1e9)).toBeCloseTo(1002, 9);
    expect(c.clampCount).toBe(0);
  });

  it("clamps to the latest frame, counts the clamp and never goes backwards", () => {
    const c = new PresentationClock(0, 100);
    c.start(0);
    expect(c.tick(100, 5)).toBe(5); // wanted 10
    expect(c.clampCount).toBe(1);
    expect(c.tick(200, 3)).toBe(5); // newest frame older than presented time
    expect(c.clampCount).toBe(2);
    expect(c.tick(300, 100)).toBe(15);
  });

  it("holds when paused or warp is zero", () => {
    const c = new PresentationClock(7, 5);
    c.start(0);
    c.setPaused(true);
    expect(c.tick(100, 1e9)).toBe(7);
    c.setPaused(false);
    c.setWarp(0);
    expect(c.tick(200, 1e9)).toBe(7);
    expect(c.clampCount).toBe(0);
  });

  it("ignores very long real gaps (hidden tab)", () => {
    const c = new PresentationClock(0, 1);
    c.start(0);
    expect(c.tick(60_000, 1e9)).toBeCloseTo(0.25, 9);
  });

  it("counts a gap above 250 ms as lost time, but not a normal step nor a gap while paused", () => {
    const c = new PresentationClock(0, 1);
    c.start(0);
    c.tick(250, 1e9); // exactly the limit: not a loss
    expect(c.gapLossCount).toBe(0);
    c.tick(251 + 250, 1e9); // 251 ms
    expect(c.gapLossCount).toBe(1);
    c.tick(5_000, 1e9);
    expect(c.gapLossCount).toBe(2);
    c.setPaused(true);
    c.tick(20_000, 1e9);
    expect(c.gapLossCount).toBe(2);
  });
  it("groups clamped ticks less than 50 ms apart into one event (clockClampEvents, A16)", () => {
    const c = new PresentationClock(0, 1);
    c.start(0);
    c.tick(16, 0); // clamp 1 (event 1)
    c.tick(32, 0); // 16 ms later: same event
    c.tick(70, 0); // 38 ms later: same event
    expect(c.clampCount).toBe(3);
    expect(c.clampEventCount).toBe(1);
    c.tick(120, 0); // 50 ms after the last clamp: new event
    c.tick(136, 0);
    expect(c.clampCount).toBe(5);
    expect(c.clampEventCount).toBe(2);
    c.tick(5_000, 1e9); // free tick: no clamp
    c.tick(5_016, 1e9);
    expect(c.clampEventCount).toBe(2);
    c.tick(10_000, 0);
    expect(c.clampCount).toBe(6);
    expect(c.clampEventCount).toBe(3);
  });
});
