import { describe, expect, it } from "vitest";
import { PerfProbe } from "./perf-probe.ts";

/** Runs a synthetic 71 s session at 100 fps: 10 s warm-up, 60 s measured, 1 s after. */
function run(probe: PerfProbe, clock: { t: number }, opts: { gpu?: boolean; slowEvery?: number } = {}) {
  const dt = 10;
  for (let f = 0; f < 7100; f++) {
    const raf = f * dt;
    clock.t = raf;
    const i = probe.beginFrame(raf);
    let s = probe.now();
    clock.t += 0.4;
    probe.endSection("bridge", s);
    s = probe.now();
    clock.t += 1.0;
    probe.endSection("renderUpdate", s);
    s = probe.now();
    clock.t += opts.slowEvery !== undefined && f % opts.slowEvery === 0 ? 9 : 3;
    probe.endSection("renderRender", s);
    probe.endFrame(1e9 + (f * dt) / 1000 * 31_557_600, f >= 2000 && f < 2010 ? 3 : f >= 2010 ? 5 : 0, f / 100);
    if (opts.gpu === true) probe.onGpuResult(i, 5, Float64Array.from([0.1, 2, 0.3, 1, 0.5, 0.1, 1]));
    if (f % 100 === 0) probe.onMessage("frame", 0.3, 1.2);
  }
}

describe("PerfProbe", () => {
  it("separates warm-up from the 60 s measurement and summarises medians", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 10, measureS: 60, now: () => clock.t });
    run(probe, clock, { gpu: true });
    const r = probe.report();
    expect(probe.done).toBe(true);
    expect(r.schema).toBe("pandora-perf/1");
    expect(r.frames.count).toBe(7100);
    const phases = r.frames.columns.phase as number[];
    expect(phases.filter((p) => p === 0)).toHaveLength(1000);
    expect(phases.filter((p) => p === 1)).toHaveLength(6000);
    expect(phases.filter((p) => p === 2)).toHaveLength(100);
    expect(r.summary.measuredFrames).toBe(6000);
    expect(r.summary.frameMs.median).toBeCloseTo(10, 9);
    expect(r.summary.cpuSectionMs.bridge.median).toBeCloseTo(0.4, 9);
    expect(r.summary.cpuSectionMs.renderRender.median).toBeCloseTo(3, 9);
    expect(r.summary.cpuTotalMs.median).toBeCloseTo(4.4, 9);
    expect(r.summary.gpuMs.median).toBe(5);
    expect(r.summary.gpuSectionMs.atmosphere.median).toBe(1);
    expect(r.summary.effectiveFrameMs.median).toBe(5); // max(cpu 4.4, gpu 5)
    expect(r.summary.fps).toBeCloseTo(100, 1);
    expect(r.summary.clockClampsInWindow).toBe(5); // 3 then 5 inside the window (cumulative counter)
    expect(r.summary.presentedSimYearsPerS).toBeCloseTo(1, 3);
  });

  it("computes latency over phase 1 messages only and counts clock gap losses in the window", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 1, measureS: 2, now: () => clock.t });
    for (let f = 0; f < 400; f++) {
      const raf = f * 10; // phase 0 until 1000 ms, phase 1 until 3000 ms, then phase 2
      clock.t = raf;
      probe.beginFrame(raf);
      const phase = raf < 1000 ? 0 : raf < 3000 ? 1 : 2;
      probe.onMessage("frame", 0.1, phase === 1 ? 2 : 500); // outliers outside the window
      const losses = f < 50 ? 4 : f < 150 ? 5 : f < 250 ? 6 : f < 300 ? 7 : 9; // 4 in warm-up, +1 and +1 in window, +2 after
      probe.endFrame(0, 0, 0, losses, losses * 2);
    }
    const s = probe.report().summary;
    expect(s.latencyMsInWindow).toEqual({ count: 200, p50: 2, p99: 2, max: 2 });
    expect(probe.report().messages.latencyMs.max).toBe(500); // run-wide aggregate still includes warm-up and tail
    expect(s.clockGapLossesInWindow).toBe(2);
    expect(s.clockClampsInWindow).toBe(0);
    const events = probe.report().frames.columns["clockClampEvents"];
    expect(events[0]).toBe(8); // per-frame cumulative column (A16)
    expect(events[399]).toBe(18);
  });

  it("reports an empty latency window as zeros with count 0", () => {
    const probe = new PerfProbe({ warmupS: 0, measureS: 1, now: () => 0 });
    probe.beginFrame(0);
    probe.endFrame(0, 0, 0);
    expect(probe.report().summary.latencyMsInWindow).toEqual({ count: 0, p50: 0, p99: 0, max: 0 });
  });

  it("exports null for GPU time when no timer query reported and falls back to CPU for the effective frame time", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 1, measureS: 5, now: () => clock.t });
    run(probe, clock);
    const r = probe.report();
    expect(r.frames.columns.gpuMs.every((v) => v === null)).toBe(true);
    expect(r.summary.gpuMs.count).toBe(0);
    expect(r.summary.gpuMs.median).toBeNull();
    expect(r.summary.effectiveFrameMs.median).toBeCloseTo(4.4, 9);
  });

  it("records message handler time and latency per frame and in aggregate", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 1, measureS: 5, now: () => clock.t });
    run(probe, clock);
    const r = probe.report();
    expect(r.messages.count).toBe(71);
    expect(r.messages.handlerMs.max).toBeCloseTo(0.3, 12);
    expect(r.messages.latencyMs.p99).toBeCloseTo(1.2, 12);
    const withMsg = r.frames.columns.onmessageMs.filter((v) => v !== null);
    expect(withMsg).toHaveLength(71);
  });

  it("counts frames above 1.5 x 16.67 ms as missed and tracks long tasks inside the window only", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 1, measureS: 5, now: () => clock.t });
    for (let f = 0; f < 700; f++) {
      const raf = f * 16.67 + (f === 300 ? 40 : 0) + (f > 300 ? 40 : 0);
      clock.t = raf;
      probe.beginFrame(raf);
      probe.endFrame(0, 0, 0);
    }
    probe.onLongTask(500, 80); // warm-up: excluded
    probe.onLongTask(3000, 120); // inside the window
    const s = probe.report().summary;
    expect(s.missedFramesAt60HzRatio).toBeCloseTo(1 / s.frameMs.count, 6);
    expect(s.longTaskCount).toBe(1);
    expect(s.longTaskMaxMs).toBe(120);
  });

  it("stops recording at capacity and flags truncation without throwing", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 0, measureS: 100, capacityFrames: 5, now: () => clock.t });
    for (let f = 0; f < 9; f++) {
      probe.beginFrame(f);
      probe.endFrame(0, 0, 0);
    }
    const r = probe.report();
    expect(r.frames.count).toBe(5);
    expect(r.truncated).toBe(true);
  });

  it("serialises to JSON", () => {
    const clock = { t: 0 };
    const probe = new PerfProbe({ warmupS: 0, measureS: 1, now: () => clock.t });
    probe.setMeta({ scene: "r1" });
    probe.setCounters(() => ({ clockClamps: 0 }));
    probe.beginFrame(0);
    probe.endFrame(0, 0, 0);
    const parsed = JSON.parse(JSON.stringify(probe.report())) as { meta: { scene: string }; counters: { clockClamps: number } };
    expect(parsed.meta.scene).toBe("r1");
    expect(parsed.counters.clockClamps).toBe(0);
  });
});
