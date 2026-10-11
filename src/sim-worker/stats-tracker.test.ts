import { describe, expect, it } from "vitest";
import { JULIAN_YEAR_S } from "../sim-core/constants/constants.ts";
import { StatsTracker } from "./stats-tracker.ts";

describe("StatsTracker (I1 stats)", () => {
  it("computes rates over the window and resets", () => {
    const t = new StatsTracker(1000, 2, 100);
    t.addMassiveBusy(250);
    t.addShardBusy(0, 500);
    t.addShardBusy(1, 3000); // more than the window: clamped to 1
    for (let i = 0; i < 100; i++) t.recordMassiveStep(3, 22, JULIAN_YEAR_S / 200);
    t.recordParticleEvals(100 * 50);
    t.recordEmittedSimSeconds(2 * JULIAN_YEAR_S);
    const s = t.closeWindow(3000, 1_700_000_000_000, 7);
    expect(s.simYearsPerS).toBeCloseTo(1, 12);
    expect(s.busyRatio).toEqual([
      { workerId: 0, role: "massive", busyRatio: 0.125 },
      { workerId: 1, role: "particles", busyRatio: 0.25 },
      { workerId: 2, role: "particles", busyRatio: 1 },
    ]);
    expect(s.stepsPerSimYear).toBeCloseTo(200, 9);
    expect(s.meanIterationsPerStep).toBe(3);
    expect(s.forceEvalsPerS).toBeCloseTo((100 * 22 + 50) / 2, 9);
    expect(s.bufferAllocCount).toBe(7);
    expect(s.sentAtMs).toBe(1_700_000_003_000);
    const idle = t.closeWindow(4000, 0, 7);
    expect(idle.simYearsPerS).toBe(0);
    expect(idle.stepsPerSimYear).toBe(0);
    expect(idle.meanIterationsPerStep).toBe(0);
    expect(idle.busyRatio[0]!.busyRatio).toBe(0);
  });

  it("handles a zero-length window and no particles", () => {
    const t = new StatsTracker(5, 0, 0);
    t.recordParticleEvals(10);
    const s = t.closeWindow(5, 0, 0);
    expect(Number.isFinite(s.forceEvalsPerS)).toBe(true);
    expect(s.forceEvalsPerS).toBe(0);
    expect(s.busyRatio).toHaveLength(1);
  });
});
