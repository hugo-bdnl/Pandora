/**
 * Unit tests of the harness libraries (statistics, probe analysis, VRAM parsing, verdict logic). They protect the
 * measurement code itself: a wrong median or a "missing counts as pass" bug would silently corrupt the verdict.
 * Included by vitest.config.ts (the tests/perf glob).
 */
import { describe, expect, it } from "vitest";
import { analyzeRun, evaluateCappedRun, evaluateRun, isVsyncLocked, worstOf } from "./probe-analysis.ts";
import type { PerfReportLike, WorkerStatsLike } from "./probe-analysis.ts";
import { commitProblems, exclusionReasons, gateProblems, isCounted, renderInvalidRuns, renderPerfRows, renderSynthesis, rowsFor, synthesize, workerHeapMaxima } from "./run-record.ts";
import type { PhysicsResult, RunRecord } from "./run-record.ts";
import { max, median, percentile, shareAbove } from "./stats.ts";
import * as T from "./thresholds.ts";
import { counterPath, parseTypeperfLine, vramDeltaBytes } from "./vram-sampler.ts";

describe("stats", () => {
  it("percentile follows numpy type 7", () => {
    expect(percentile([1, 2, 3, 4], 50)).toBe(2.5);
    expect(percentile([1, 2, 3, 4, 5], 99)).toBeCloseTo(4.96, 12);
    expect(median([5, 1, 3])).toBe(3);
    expect(percentile([7], 99)).toBe(7);
    expect(percentile([], 50)).toBeNaN();
    expect(() => percentile([1], 101)).toThrow(RangeError);
  });
  it("shareAbove is strict", () => {
    expect(shareAbove([1, 2, 3, 4], 2)).toBe(0.5);
    expect(max([1, 9, 3])).toBe(9);
  });
});

describe("thresholds are the documented ones", () => {
  it("GPU median limit is 16.67 / 1.65 ms", () => {
    expect(T.GPU_MEDIAN_MAX_MS).toBeCloseTo(10.1, 1);
    expect(T.FRAME_MEDIAN_MAX_MS).toBeCloseTo(16.667, 3);
    expect(T.MISSED_FRAME_DELTA_MS).toBeCloseTo(25, 3);
  });
});

const goodStats = (alloc: number): WorkerStatsLike => ({ simYearsPerS: 1.2, busyRatio: [{ workerId: 0, role: "massive", busyRatio: 0.5 }], stepsPerSimYear: 290, meanIterationsPerStep: 2, bufferAllocCount: alloc });

interface ReportOptions {
  readonly warmup?: number;
  readonly measured?: number;
  readonly raf?: (i: number) => number;
  readonly gpu?: number | null;
  readonly onmessage?: number;
  /** Clock clamps inside the window (summary.clockClampsInWindow and the cumulative column after the warm-up). */
  readonly clamps?: number;
  /** Clamps during the warm-up (phase 0): the cumulative counter is high, the window count stays 0. */
  readonly warmupClamps?: number;
  /** Gap losses inside the window; null = field absent (old export). */
  readonly gapLosses?: number | null;
  readonly years?: number | null;
  readonly warp?: number;
  /** null = summary.latencyMsInWindow absent (old export). */
  readonly latencyInWindow?: null;
  readonly truncated?: boolean;
  readonly stats?: readonly { atMs: number; stats: WorkerStatsLike }[];
  readonly longTasks?: readonly { startMs: number; durationMs: number }[];
  readonly latencyP99?: number | null;
}

/** Report in the pandora-perf/1 columnar shape: `warmup` frames of phase 0, `measured` frames of phase 1, 5 of phase 2. */
function makeReport(o: ReportOptions = {}): PerfReportLike {
  const warmup = o.warmup ?? 10;
  const measured = o.measured ?? 100;
  const n = warmup + measured + 5;
  const idx = Array.from({ length: n }, (_, i) => i);
  const col = (f: (i: number) => number | null): (number | null)[] => idx.map(f);
  const warmupClamps = o.warmupClamps ?? 0;
  const windowClamps = o.clamps ?? 0;
  return {
    schema: "pandora-perf/1",
    meta: o.warp === undefined ? {} : { params: { warpYearsPerS: o.warp } },
    truncated: o.truncated ?? false,
    frames: {
      count: n,
      columns: {
        tMs: col((i) => 1000 + i * 10),
        phase: col((i) => (i < warmup ? 0 : i < warmup + measured ? 1 : 2)),
        clockClamps: col((i) => (i < warmup ? (i === warmup - 1 ? warmupClamps : 0) : warmupClamps + (i >= warmup + 1 ? windowClamps : 0))),
        rafDeltaMs: col((i) => (o.raf ? o.raf(i) : i < warmup ? 100 : 10)),
        cpuTotalMs: col(() => 4.1),
        gpuMs: col(() => (o.gpu === undefined ? 8 : o.gpu)),
        onmessageMs: col(() => o.onmessage ?? 0.5),
        latencyMs: col(() => 1),
        bridgeMs: col(() => 0.3),
        navigationMs: col(() => 0.1),
        renderUpdateMs: col(() => 0.8),
        renderRenderMs: col(() => 2.9),
      },
    },
    messages: { count: 100, handlerMs: { count: 100, mean: 0.2, median: 0.2, p95: 0.4, p99: 0.5, min: 0.1, max: 0.6 }, latencyMs: { count: 100, mean: 0.5, median: 0.5, p95: 1, p99: 99, min: 0.2, max: 300 } },
    longTasks: o.longTasks ?? [],
    workerStats: (o.stats ?? [{ atMs: 500, stats: goodStats(12) }, { atMs: 1500, stats: goodStats(12) }, { atMs: 1900, stats: goodStats(12) }]).map((s) => ({ receivedAtMs: s.atMs, stats: s.stats })),
    // The run-wide counter includes the warm-up: the analysis must never read it.
    counters: { framesReceived: 100, clockClamps: warmupClamps + windowClamps },
    summary: {
      presentedSimYearsPerS: o.years === undefined ? (o.warp ?? 1) : o.years,
      clockClampsInWindow: windowClamps,
      ...(o.gapLosses === null ? {} : { clockGapLossesInWindow: o.gapLosses ?? 0 }),
      ...(o.latencyInWindow === null ? {} : { latencyMsInWindow: { count: 80, p50: 0.5, p99: o.latencyP99 === undefined ? 1.2 : o.latencyP99, max: 3 } }),
    },
  };
}

const EXTRA_OK = { vramDeltaBytes: 1e8, mainHeapMaxBytes: 1e8, simWorkerHeapMaxBytes: 1e8, particleWorkerHeapMaxBytes: null };

describe("analyzeRun", () => {
  it("analyses phase-1 frames only and computes the documented statistics", () => {
    const m = analyzeRun(makeReport(), [{ startMs: 1500, durationMs: 20 }]);
    expect(m.frameCount).toBe(100);
    expect(m.frameMedianMs).toBe(10); // the 10 warm-up frames at 100 ms are excluded
    expect(m.gpuMedianMs).toBe(8);
    expect(m.cpuTotalMedianMs).toBe(4.1);
    expect(m.sectionMediansMs["renderRender"]).toBe(2.9);
    expect(m.longTaskMaxMs).toBe(20);
    expect(m.simYearsPerS).toBe(1);
    expect(m.busyRatioMax).toBe(0.5);
    expect(m.bufferAllocCountDelta).toBe(0);
    expect(m.latencyP99Ms).toBe(1.2);
    expect(m.missing).toEqual([]);
  });

  it("ignores long tasks and worker stats outside the window", () => {
    const m = analyzeRun(makeReport({ longTasks: [{ startMs: 1200, durationMs: 80 }, { startMs: 50, durationMs: 400 }] }));
    expect(m.longTaskMaxMs).toBe(80);
    const withEarly = analyzeRun(makeReport({ stats: [{ atMs: 500, stats: { ...goodStats(5), busyRatio: [{ workerId: 0, role: "massive", busyRatio: 0.99 }] } }, { atMs: 1500, stats: goodStats(5) }] }));
    expect(withEarly.busyRatioMax).toBe(0.5);
    expect(withEarly.bufferAllocCountDelta).toBe(0);
  });

  it("reports missing fields instead of inventing values (a missing metric is never a PASS)", () => {
    const m = analyzeRun({});
    expect(m.frameMedianMs).toBeNull();
    expect(m.missing).toContain("frames in the measurement window (phase 1)");
    expect(evaluateRun(m, { vramDeltaBytes: null, mainHeapMaxBytes: null, simWorkerHeapMaxBytes: null, particleWorkerHeapMaxBytes: null }).filter((r) => r.verdict === "PASS")).toEqual([]);
  });

  it("without timer query (gpuMs null) P1 is 'non mesuré', never PASS", () => {
    const m = analyzeRun(makeReport({ gpu: null }));
    expect(m.gpuMedianMs).toBeNull();
    expect(evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-32")!.verdict).toBe("non mesuré");
  });

  it("P1 fails on GPU median above 16.67/F even when the frame time passes", () => {
    const row = evaluateRun(analyzeRun(makeReport({ gpu: 12 })), EXTRA_OK).find((r) => r.ca === "CA-32")!;
    expect(row.verdict).toBe("FAIL");
  });

  it("P1 passes at frame 10 ms and GPU 8 ms", () => {
    expect(evaluateRun(analyzeRun(makeReport()), EXTRA_OK).find((r) => r.ca === "CA-32")!.verdict).toBe("PASS");
  });

  const ca33 = (o: ReportOptions) => evaluateRun(analyzeRun(makeReport(o)), EXTRA_OK).find((r) => r.ca === "CA-33")!;

  it("B1: P2 passes on a perfect run: presented rate is warp up to float noise, never above", () => {
    expect(ca33({ years: 1 }).verdict).toBe("PASS");
    expect(ca33({ years: 1 - 1e-12 }).verdict).toBe("PASS");
    expect(ca33({ warp: 2, years: 2 * (1 - 1e-12) }).verdict).toBe("PASS");
  });

  it("B1: P2 fails on a real throughput deficit, a clamp in the window, or a lost gap in the window", () => {
    expect(ca33({ years: 0.97 }).verdict).toBe("FAIL");
    expect(ca33({ years: 1 - 1e-6 }).verdict).toBe("FAIL");
    expect(ca33({ warp: 2, years: 1.5 }).verdict).toBe("FAIL");
    expect(ca33({ clamps: 1 }).verdict).toBe("FAIL");
    expect(ca33({ gapLosses: 1 }).verdict).toBe("FAIL");
  });

  it("B1: P2 is 'non mesuré' (never PASS) when the gap-loss field is absent (old export)", () => {
    expect(analyzeRun(makeReport({ gapLosses: null })).clockGapLosses).toBeNull();
    expect(ca33({ gapLosses: null }).verdict).toBe("non mesuré");
  });

  it("B2: a clamp during the warm-up (phase 0) does not fail P2; the cumulative counter is not read", () => {
    expect(analyzeRun(makeReport({ warmupClamps: 3 })).clockClamps).toBe(0);
    expect(ca33({ warmupClamps: 3 }).verdict).toBe("PASS");
    expect(ca33({ warmupClamps: 3, clamps: 1 }).verdict).toBe("FAIL");
  });

  it("B2: without summary.clockClampsInWindow the per-frame column difference is used", () => {
    const r = makeReport({ warmupClamps: 3, clamps: 2 });
    expect(analyzeRun({ ...r, summary: { ...r.summary, clockClampsInWindow: undefined } }).clockClamps).toBe(2);
    const quiet = makeReport({ warmupClamps: 3 });
    expect(analyzeRun({ ...quiet, summary: { ...quiet.summary, clockClampsInWindow: undefined } }).clockClamps).toBe(0);
  });

  it("M3: latency p99 above 2 ms in the window fails; the whole-run distribution (warm-up included) is ignored", () => {
    expect(evaluateRun(analyzeRun(makeReport({ latencyP99: 2.5 })), EXTRA_OK).find((r) => r.ca === "CA-39")!.verdict).toBe("FAIL");
    const m = analyzeRun(makeReport({ latencyP99: 1.2 })); // messages.latencyMs.p99 is 99 ms (warm-up outliers)
    expect(m.latencyP99Ms).toBe(1.2);
    expect(evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-39")!.verdict).toBe("PASS");
  });

  it("M3: an old export without summary.latencyMsInWindow is 'non mesuré', never PASS", () => {
    const m = analyzeRun(makeReport({ latencyInWindow: null }));
    expect(m.latencyP99Ms).toBeNull();
    expect(m.missing.join(" ")).toMatch(/latency p99/);
    expect(evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-39")!.verdict).toBe("non mesuré");
  });

  describe("M2: vsync-locked rAF loop", () => {
    const locked = (i: number): number => (i < 10 ? 100 : 16.67 + (i % 2 === 0 ? 0.3 : -0.3));
    it("detects intervals grouped on the display period", () => {
      expect(isVsyncLocked(Array.from({ length: 100 }, (_, i) => locked(i + 20)), 60)).toBe(true);
      expect(isVsyncLocked(Array.from({ length: 100 }, (_, i) => (i % 7 === 0 ? 33.4 : 16.7)), 60)).toBe(true); // dropped frames stay on multiples
    });
    it("does not flag an uncapped fast run nor a genuinely slow run", () => {
      expect(isVsyncLocked(Array.from({ length: 100 }, () => 6), 60)).toBe(false); // 166 fps
      expect(isVsyncLocked(Array.from({ length: 100 }, (_, i) => 22 + (i % 5)), 60)).toBe(false); // 22-26 ms, not on a multiple
      expect(isVsyncLocked([16.7, 16.7], 60)).toBe(false); // too few intervals
    });
    it("uses max(CPU, GPU) for P1 and flags it, instead of the 16.67 ms rAF period", () => {
      const m = analyzeRun(makeReport({ raf: locked, gpu: 12 }));
      expect(m.vsyncLocked).toBe(true);
      expect(m.inferredFrameMedianMs).toBe(12);
      const row = evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-32")!;
      expect(row.measured).toMatch(/vsync/);
      expect(row.verdict).toBe("FAIL"); // GPU 12 ms > 10.1 ms
      expect(evaluateRun(analyzeRun(makeReport({ raf: locked, gpu: 8 })), EXTRA_OK).find((r) => r.ca === "CA-32")!.verdict).toBe("PASS");
    });
    it("is 'non mesuré' and the run is invalid when the GPU time is missing", () => {
      const m = analyzeRun(makeReport({ raf: locked, gpu: null }));
      expect(m.invalidReasons.join(" ")).toMatch(/vsync/);
      expect(evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-32")!.verdict).toBe("non mesuré");
      expect(evaluateRun(m, EXTRA_OK).find((r) => r.ca === "CA-34")!.verdict).toBe("non mesuré");
    });
    it("honours the display refresh of the screen", () => {
      expect(isVsyncLocked(Array.from({ length: 100 }, () => 1000 / 144), 144)).toBe(true);
      expect(isVsyncLocked(Array.from({ length: 100 }, () => 1000 / 144), 60)).toBe(false);
    });
  });

  it("P3 fails on a 60 ms long task or a 3 ms handler; buffer allocations after warm-up fail CA-41", () => {
    const longTask = evaluateRun(analyzeRun(makeReport({ longTasks: [{ startMs: 1300, durationMs: 60 }] })), EXTRA_OK);
    expect(longTask.find((r) => r.ca === "CA-36")!.verdict).toBe("FAIL");
    const slow = evaluateRun(analyzeRun(makeReport({ onmessage: 3 })), EXTRA_OK);
    expect(slow.find((r) => r.ca === "CA-36")!.verdict).toBe("FAIL");
    const alloc = evaluateRun(analyzeRun(makeReport({ stats: [{ atMs: 500, stats: goodStats(12) }, { atMs: 1500, stats: goodStats(13) }] })), EXTRA_OK);
    expect(alloc.find((r) => r.ca === "CA-41")!.verdict).toBe("FAIL");
  });

  it("VRAM: 1.6 GB above baseline fails, 1.0 GB passes", () => {
    const m = analyzeRun(makeReport());
    expect(evaluateRun(m, { ...EXTRA_OK, vramDeltaBytes: 1.6e9 }).find((r) => r.ca === "CA-37")!.verdict).toBe("FAIL");
    expect(evaluateRun(m, { ...EXTRA_OK, vramDeltaBytes: 1.0e9 }).find((r) => r.ca === "CA-37")!.verdict).toBe("PASS");
  });

  it("mode C requires shard heaps: absence is 'non mesuré'", () => {
    const m = analyzeRun(makeReport());
    expect(evaluateRun(m, { ...EXTRA_OK, requireParticleWorkerHeap: true }).find((r) => r.ca === "CA-42")!.verdict).toBe("non mesuré");
    expect(evaluateRun(m, { ...EXTRA_OK, requireParticleWorkerHeap: true, particleWorkerHeapMaxBytes: 60e6 }).find((r) => r.ca === "CA-42")!.verdict).toBe("FAIL");
  });

  it("CA-35 counts frames above 25 ms", () => {
    const m = analyzeRun(makeReport({ warmup: 0, measured: 200, raf: (i) => (i < 3 ? 40 : 16.7) }));
    expect(m.missedFrameShare).toBeCloseTo(0.015, 12);
    expect(evaluateCappedRun(m).verdict).toBe("FAIL");
  });
});

describe("worstOf", () => {
  it("takes the max for lower-is-better, the min otherwise, and refuses to hide a missing run", () => {
    expect(worstOf([1, 3, 2], true)).toBe(3);
    expect(worstOf([1.2, 0.9, 1.1], false)).toBe(0.9);
    expect(worstOf([1, null, 2], true)).toBeNull();
  });
});

describe("VRAM sampler parsing", () => {
  it("builds the documented counter path", () => {
    expect(counterPath(4242)).toBe("\\GPU Process Memory(pid_4242*)\\Dedicated Usage");
    expect(() => counterPath(0)).toThrow(RangeError);
  });
  it("parses typeperf data lines and ignores headers/footers", () => {
    expect(parseTypeperfLine('"10/11/2026 20:00:01.123","123456","1000"')).toBe(124456);
    expect(parseTypeperfLine('"(PDH-CSV 4.0)","\\\\PC\\GPU Process Memory(pid_1*)\\Dedicated Usage"')).toBeNull();
    expect(parseTypeperfLine("Exiting, please wait...")).toBeNull();
    expect(parseTypeperfLine("")).toBeNull();
  });
  it("delta = peak(measured) - peak(baseline); null when a window is empty", () => {
    expect(vramDeltaBytes([{ tMs: 0, bytes: 100 }, { tMs: 1, bytes: 120 }], [{ tMs: 2, bytes: 500 }, { tMs: 3, bytes: 450 }])).toBe(380);
    expect(vramDeltaBytes([], [{ tMs: 0, bytes: 1 }])).toBeNull();
  });
});

describe("run records and section 7", () => {
  const COMMIT = "abc1234";
  const mk = (over: Partial<RunRecord> & { run: number; reportOptions?: ReportOptions }): RunRecord => {
    const { reportOptions, ...rest } = over;
    const metrics = analyzeRun(makeReport(reportOptions ?? {}));
    const base = {
      schema: 1 as const, kind: "perf" as const, scene: "bench" as const, option: "B" as const, k: null, url: "u", query: {}, commit: COMMIT, dirtyWorkingTree: false, startedAt: "", chromeVersion: "x", chromeFlags: [], gpu: { unmaskedRenderer: "ANGLE (AMD, AMD Radeon RX 6700)", unmaskedVendor: null, featureStatus: {}, devices: [], valid: true, reason: "ok" },
      probeDone: true, perturbedByScreenshots: false, probeExport: null, ownLongTasks: [], consoleErrors: [],
      vram: { gpuPid: 1, baselineMaxBytes: 1, peakBytes: 2e8, deltaBytes: 1e8, csvFile: null, note: "" }, heaps: { mainMaxBytes: 1e8, workers: [{ url: "sim-worker.js", maxUsedBytes: 1e8 }, { url: "particle-worker.js", maxUsedBytes: 1e7 }] }, metrics,
      ...rest,
    };
    return { ...base, rows: rowsFor(base.metrics, base), file: `${base.scene}_${base.option}_run${base.run}_t${base.run}.json` };
  };
  const gate = (over: Partial<PhysicsResult> = {}): PhysicsResult[] => [
    ...["CA-10", "CA-11", "CA-12", "CA-13", "CA-14", "CA-15"].map((ca): PhysicsResult => ({ id: ca, ca, pass: true, commit: `${COMMIT}ffff`, dirtyWorkingTree: false, ...over })),
    { id: "CA-20_A", ca: "CA-20", pass: false }, { id: "CA-21_B", ca: "CA-21", pass: true }, { id: "CA-21_C", ca: "CA-21", pass: true }, { id: "CA-22", ca: "CA-22", pass: true },
  ];
  /** Only option B is eligible: A fails CA-20 and C is not run in these small fixtures. */
  const gateB = (): PhysicsResult[] => gate().map((p) => (p.id === "CA-21_C" ? { ...p, pass: false } : p));
  const ctx = (physics: readonly PhysicsResult[] = gateB()) => ({ physics, hasConfig: true });
  /** Three runs for every scene of option B with the given report options per scene. */
  const campaign = (bench: ReportOptions = {}, r1: ReportOptions = {}): RunRecord[] =>
    (["r1", "bench"] as const).flatMap((scene) => [1, 2, 3].map((run) => mk({ run, scene, option: "B", reportOptions: scene === "r1" ? r1 : bench })));
  const rowOf = (s: ReturnType<typeof synthesize>, scene: "r1" | "bench", ca: string) => s.groups.find((g) => g.group.scene === scene)!.rows.find((x) => x.ca === ca)!;

  it("splits worker heaps by role", () => {
    expect(workerHeapMaxima([{ url: "a/sim-worker.js", maxUsedBytes: 5 }, { url: "a/particle-worker.js", maxUsedBytes: 3 }])).toEqual({ sim: 5, particles: 3 });
  });

  it("per-run table lists every counted run with its raw file", () => {
    expect(renderPerfRows([mk({ run: 1 })])).toContain("| bench | B | 1 |");
    expect(renderPerfRows([mk({ run: 1 })])).toContain("bench_B_run1_t1.json");
  });

  it("M1: counts only valid runs; each exclusion cause is reported", () => {
    const bad: [string, Partial<RunRecord>][] = [
      ["dry-run", { kind: "dry-run" }],
      ["probeDone", { probeDone: false }],
      ["sim=fake", { query: { sim: "fake" } }],
      ["dirty", { dirtyWorkingTree: true }],
      ["screenshots", { perturbedByScreenshots: true }],
      ["gpu", { gpu: { unmaskedRenderer: "SwiftShader", unmaskedVendor: null, featureStatus: {}, devices: [], valid: false, reason: "software" } }],
      ["truncated", { metrics: analyzeRun(makeReport({ truncated: true })) }],
      ["vsync without gpu", { metrics: analyzeRun(makeReport({ raf: (i) => (i < 10 ? 100 : 16.67), gpu: null })) }],
    ];
    expect(isCounted(mk({ run: 1 }))).toBe(true);
    for (const [name, over] of bad) {
      const r = mk({ run: 1, ...over });
      expect(isCounted(r), name).toBe(false);
      expect(exclusionReasons(r).length, name).toBeGreaterThan(0);
      expect(renderInvalidRuns([r]), name).toContain("INVALIDE (non compté)");
    }
  });

  it("M1: sim=fake is also detected in the probe meta (default is real)", () => {
    expect(isCounted(mk({ run: 1, probeExport: { meta: { params: { sim: "fake" } } } }))).toBe(false);
    expect(isCounted(mk({ run: 1, probeExport: { meta: { params: { sim: "real" } } } }))).toBe(true);
  });

  it("M1: the worst of the runs per (scene, option) applies; one bad run among three decides", () => {
    const records = [...campaign().filter((r) => r.scene === "r1"), mk({ run: 1 }), mk({ run: 2 }), mk({ run: 3, reportOptions: { gpu: 12 } })];
    const s = synthesize(records, ctx());
    expect(rowOf(s, "bench", "CA-32").verdict).toBe("FAIL");
    expect(renderSynthesis(records, ctx())).toMatch(/\| bench \| B \| CA-32 \|[^\n]*\| FAIL \|/);
  });

  it("M1: CA-32 is blocking on bench only; CA-33 is judged on r1 and bench separately", () => {
    expect(synthesize(campaign({}, { gpu: 12 }), ctx()).verdict).toBe("Go"); // r1 GPU too slow is informative
    expect(renderSynthesis(campaign({}, { gpu: 12 }), ctx())).toContain("FAIL (informatif sur r1)");
    expect(synthesize(campaign({ gpu: 12 }), ctx()).verdict).toBe("No-go rendu");
    expect(synthesize(campaign({ years: 0.9 }), ctx()).verdict).toBe("Go conditionnel");
    expect(synthesize(campaign({}, { years: 0.9 }), ctx()).verdict).toBe("No-go physique");
    // An eligible option that was not measured is not a No-go: the campaign is incomplete.
    expect(synthesize(campaign({}, { years: 0.9 }), ctx(gate())).verdict).toBe("Non concluant");
  });

  it("M1: CA-23/CA-24 = P2 held AND occupation <= 80 %, per option; the retained option follows ADR-0008", () => {
    const busy = { stats: [{ atMs: 500, stats: goodStats(12) }, { atMs: 1500, stats: { ...goodStats(12), busyRatio: [{ workerId: 0, role: "massive", busyRatio: 0.9 }] } }] };
    const s = synthesize(campaign({}, busy), ctx());
    expect(rowOf(s, "r1", "CA-23").verdict).toBe("FAIL");
    expect(rowOf(s, "bench", "CA-24").verdict).toBe("PASS");
    expect(s.retained).toBeNull();
    expect(s.verdict).toBe("No-go physique");
    // Option A is listed first but not eligible (CA-20_A fails): B is retained when it passes.
    expect(synthesize(campaign(), ctx()).retained).toBe("B");
  });

  it("M1: fewer than 3 counted runs, or mixed commits, block the verdict", () => {
    expect(synthesize(campaign().slice(1), ctx()).blockers.join(" ")).toMatch(/2 run\(s\) compté/);
    const mixed = [...campaign().slice(1), mk({ run: 1, scene: "r1", commit: "def5678" })];
    expect(commitProblems(mixed).join(" ")).toMatch(/commits différents/);
    expect(synthesize(mixed, ctx()).verdict).toBe("Non concluant");
  });

  it("M1: a rerun is kept (all runs listed), never overwritten; the worst applies and a warning is raised", () => {
    const s = synthesize([...campaign(), mk({ run: 1, scene: "bench", reportOptions: { gpu: 12 } })], ctx());
    expect(s.warnings.join(" ")).toMatch(/4 runs comptés/);
    expect(rowOf(s, "bench", "CA-32").verdict).toBe("FAIL");
  });

  it("M1: no verdict without the CA-30 config", () => {
    expect(synthesize(campaign(), { physics: gate(), hasConfig: false }).verdict).toBe("Non concluant");
  });

  it("M4: the physics gate must pass, exist, be clean and be on the campaign commit", () => {
    expect(gateProblems(gate(), [COMMIT])).toEqual([]);
    expect(gateProblems(undefined, [COMMIT]).length).toBe(1);
    expect(gateProblems(gate().filter((p) => p.ca !== "CA-14"), [COMMIT]).join(" ")).toMatch(/CA-14/);
    expect(gateProblems(gate({ pass: false }), [COMMIT]).join(" ")).toMatch(/en échec/);
    expect(gateProblems(gate({ commit: "0000000" }), [COMMIT]).join(" ")).toMatch(/≠ campagne/);
    expect(gateProblems(gate({ dirtyWorkingTree: true }), [COMMIT]).join(" ")).toMatch(/arbre modifié/);
    expect(gateProblems(gate({ commit: undefined }), [COMMIT]).join(" ")).toMatch(/sans commit/);
    expect(synthesize(campaign(), ctx(gate({ commit: "0000000" }))).verdict).toBe("Non concluant");
  });

  it("M4: CA-20/21/22 failures are not gate failures but remove the option from the eligible set", () => {
    const noB = gateB().map((p) => (p.id === "CA-21_B" ? { ...p, pass: false } : p));
    expect(gateProblems(noB, [COMMIT])).toEqual([]);
    expect(synthesize(campaign(), ctx(noB)).retained).toBeNull();
  });
});
