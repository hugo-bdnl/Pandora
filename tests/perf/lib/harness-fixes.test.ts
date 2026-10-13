/**
 * Harness fixes of 2026-10-14: gate accepted at an earlier code-identical commit, microbench.json not a run, campaign
 * plan (B and C only, k = 9, information runs), eps in file labels, aggregates CSV, conditions parsing.
 */
import { describe, expect, it } from "vitest";
import { isRunRecord, renderAggregates } from "./aggregates.ts";
import { DEFAULT_C_K, epsTag, optionLabel, planCampaign } from "./campaign-plan.ts";
import { analyzeRun } from "./probe-analysis.ts";
import { analyzeGate, gateProblems, isNonCodePath, renderSynthesis, rowsFor, synthesize } from "./run-record.ts";
import type { PhysicsResult, RunRecord } from "./run-record.ts";
import { parseTopProcesses } from "./system-info.ts";

const CAMPAIGN = "aea5077";
const GATE_COMMIT = "6be20eb1234567890";
const gate = (commit = GATE_COMMIT): PhysicsResult[] =>
  ["CA-10", "CA-11", "CA-12", "CA-13", "CA-14", "CA-15"].map((ca) => ({ id: ca, ca, pass: true, commit, dirtyWorkingTree: false }));

describe("gate accepted at an earlier commit (diff limited to non-code paths)", () => {
  it("classifies paths", () => {
    expect(["docs/a.md", "tests/physics/results/x.json", "tests/perf/results/d/summary.md", "tests/perf/run-campaign.ts", "tests/perf/lib/run-record.ts", ".claude/agents/a.md"].every(isNonCodePath)).toBe(true);
    expect(["src/a.ts", "tools/a.ts", "public/a.png", "tests/physics/helpers/record.ts", "tests/perfx/a.ts", "package.json", "docsx/a.md"].some(isNonCodePath)).toBe(false);
  });
  it("accepts and lists the compared files when the diff is docs/results/.claude only", () => {
    const files = ["docs/STATUS.md", "tests/physics/results/CA-10.json"];
    const a = analyzeGate(gate(), [CAMPAIGN], () => files);
    expect(a.problems).toEqual([]);
    expect(a.notes).toHaveLength(1);
    expect(a.notes[0]).toContain("docs/STATUS.md");
    expect(a.notes[0]).toContain("tests/physics/results/CA-10.json");
  });
  it("blocks when the diff touches code, and lists the code files", () => {
    const p = gateProblems(gate(), [CAMPAIGN], () => ["docs/a.md", "src/sim/force.ts"]);
    expect(p).toHaveLength(1);
    expect(p[0]).toMatch(/touche du code/);
    expect(p[0]).toContain("src/sim/force.ts");
  });
  it("blocks when git cannot compare, or when no diff function is given", () => {
    expect(gateProblems(gate(), [CAMPAIGN], () => null).join(" ")).toMatch(/diff indisponible/);
    expect(gateProblems(gate(), [CAMPAIGN]).join(" ")).toMatch(/≠ campagne/);
  });
  it("still blocks a dirty or failed gate even when the diff is clean", () => {
    const dirty = gate().map((p) => ({ ...p, dirtyWorkingTree: true }));
    expect(gateProblems(dirty, [CAMPAIGN], () => []).join(" ")).toMatch(/arbre modifié/);
    const failed = gate().map((p) => ({ ...p, pass: false }));
    expect(gateProblems(failed, [CAMPAIGN], () => []).join(" ")).toMatch(/en échec/);
  });
  it("an identical commit needs no diff", () => {
    expect(analyzeGate(gate(CAMPAIGN + "ffff"), [CAMPAIGN], () => { throw new Error("not called"); })).toEqual({ problems: [], notes: [] });
  });
  it("synthesis renders the notes and has no commit blocker", () => {
    const ctx = { physics: gate(), hasConfig: true, diffFiles: () => ["docs/STATUS.md"] };
    const s = synthesize([], ctx);
    expect(s.blockers.join(" ")).not.toMatch(/≠ campagne/);
    expect(renderSynthesis([], ctx)).not.toMatch(/≠ campagne/);
  });
});

describe("run records vs other JSON files", () => {
  it("microbench.json and config.json are not run records", () => {
    expect(isRunRecord({ ca: "CA-31", nodeMain: [] })).toBe(false);
    expect(isRunRecord({ ca: "CA-30", host: {} })).toBe(false);
    expect(isRunRecord(null)).toBe(false);
  });
});

describe("campaign plan", () => {
  it("is B and C only, 3 runs each, C with k = 9 by default", () => {
    const plan = planCampaign();
    expect(plan).toHaveLength(12);
    expect(new Set(plan.map((p) => p.mode))).toEqual(new Set(["B", "C"]));
    expect(plan.filter((p) => p.mode === "C").every((p) => p.k === DEFAULT_C_K && p.k === 9)).toBe(true);
    expect(plan.filter((p) => p.mode === "B").every((p) => p.k === null)).toBe(true);
  });
  it("k is a parameter, validated", () => {
    expect(planCampaign({ k: 7 }).filter((p) => p.mode === "C").every((p) => p.k === 7)).toBe(true);
    expect(() => planCampaign({ k: 0 })).toThrow(RangeError);
    expect(() => planCampaign({ k: 2.5 })).toThrow(RangeError);
  });
  it("information runs go to a sub-directory and stay apart", () => {
    const plan = planCampaign({ infoK: 2 });
    const info = plan.filter((p) => p.subdir !== "");
    expect(info).toHaveLength(3);
    expect(info.every((p) => p.subdir === "info-k2" && p.mode === "C" && p.k === 2 && p.scene === "r1")).toBe(true);
    expect(plan.filter((p) => p.subdir === "")).toHaveLength(12);
    expect(planCampaign({ infoK: 2, infoScene: "both" }).filter((p) => p.subdir !== "")).toHaveLength(6);
    expect(() => planCampaign({ infoK: 2, infoScene: "x" as "r1" })).toThrow(RangeError);
  });
});

describe("file labels", () => {
  const base = { scene: "bench", mode: "C", k: 9, capped: false, path: "full", logdepth: "1", eps: null, run: 1 };
  it("omits eps at the default and includes it otherwise", () => {
    expect(epsTag(null)).toBe("");
    expect(epsTag("1e-9")).toBe("");
    expect(epsTag("1e-7")).toBe("-eps1e-7");
    expect(optionLabel(base)).toBe("bench_Ck9_run1");
    expect(optionLabel({ ...base, eps: "1e-7" })).toBe("bench_Ck9-eps1e-7_run1");
    expect(optionLabel({ ...base, mode: "B", k: null, eps: "1e-8" })).toBe("bench_B-eps1e-8_run1");
    expect(optionLabel({ ...base, k: null })).toBe("bench_Ck9_run1");
  });
  it("rejects a non-numeric eps", () => {
    expect(() => epsTag("abc")).toThrow(RangeError);
  });
});

describe("aggregates", () => {
  const metrics = analyzeRun({});
  const mkRecord = (over: Partial<RunRecord>): RunRecord => {
    const base = {
      schema: 1 as const, kind: "perf" as const, scene: "bench" as const, option: "C" as const, k: 9, run: 1, url: "u", query: { eps: "1e-7" }, commit: CAMPAIGN, dirtyWorkingTree: false, startedAt: "t",
      chromeVersion: "x", chromeFlags: [], gpu: { unmaskedRenderer: "RX 6700", unmaskedVendor: null, featureStatus: {}, devices: [], valid: true, reason: "ok" }, probeDone: true, perturbedByScreenshots: false,
      probeExport: null, ownLongTasks: [], consoleErrors: [], vram: { gpuPid: 1, baselineMaxBytes: 1, peakBytes: 2, deltaBytes: 1, csvFile: null, note: "" }, heaps: { mainMaxBytes: 5, workers: [] }, metrics, ...over,
    };
    return { ...base, rows: rowsFor(metrics, base), file: "f,\"x\".json" };
  };
  it("one line per run, header first, CSV quoting, eps and folder columns", () => {
    const csv = renderAggregates([{ record: mkRecord({}), folder: "" }, { record: mkRecord({ run: 2, k: 2 }), folder: "info-k2" }]).trimEnd().split("\n");
    expect(csv).toHaveLength(3);
    const head = csv[0]!.split(",");
    expect(head.slice(0, 3)).toEqual(["folder", "file", "scene"]);
    expect(csv[1]).toContain('"f,""x"".json"');
    expect(csv[1]).toContain(",1e-7,");
    expect(csv[2]!.startsWith("info-k2,")).toBe(true);
  });
});

describe("run conditions parsing", () => {
  it("parses an array, a single object, and drops malformed entries", () => {
    expect(parseTopProcesses('[{"name":"chrome","cpuPercent":12.5},{"name":"x"}]')).toEqual([{ name: "chrome", cpuPercent: 12.5 }]);
    expect(parseTopProcesses('{"name":"node","cpuPercent":3}')).toEqual([{ name: "node", cpuPercent: 3 }]);
    expect(parseTopProcesses("[]")).toEqual([]);
  });
});

describe("clockClampEvents (informative, A16)", () => {
  const frames = (events: (number | null)[] | undefined) => ({
    schema: "pandora-perf/1",
    frames: { count: 6, columns: { tMs: [0, 1, 2, 3, 4, 5], phase: [0, 0, 1, 1, 1, 2], clockClamps: [2, 2, 5, 9, 9, 9], ...(events === undefined ? {} : { clockClampEvents: events }) } },
  });
  it("is the column difference over the measurement window, like clockClamps", () => {
    const m = analyzeRun(frames([1, 1, 2, 3, 3, 3]));
    expect(m.clockClamps).toBe(7);
    expect(m.clockClampEvents).toBe(2); // 3 (last frame of phase 1) - 1 (frame before the window)
  });
  it("is absent (null) without the column, without error, and does not change the threshold or `missing`", () => {
    const old = analyzeRun(frames(undefined));
    expect(old.clockClampEvents).toBeNull();
    expect(old.clockClamps).toBe(7);
    expect(old.missing.join(" ")).not.toMatch(/clampEvents/i);
    expect(analyzeRun(frames([1, 1, 2, 3, 3, 3])).missing).toEqual(old.missing);
  });
  it("is written to aggregates.csv and tolerates old records that lack the field", () => {
    const withIt = analyzeRun(frames([1, 1, 2, 3, 3, 3]));
    const { clockClampEvents: _drop, ...legacy } = withIt;
    const rec = (metrics: RunRecord["metrics"]): RunRecord => {
      const base = { schema: 1 as const, kind: "perf" as const, scene: "bench" as const, option: "B" as const, k: null, run: 1, url: "u", query: {}, commit: "c", dirtyWorkingTree: false, startedAt: "t", chromeVersion: "x", chromeFlags: [], gpu: { unmaskedRenderer: "RX 6700", unmaskedVendor: null, featureStatus: {}, devices: [], valid: true, reason: "ok" }, probeDone: true, perturbedByScreenshots: false, probeExport: null, ownLongTasks: [], consoleErrors: [], vram: { gpuPid: 1, baselineMaxBytes: 1, peakBytes: 2, deltaBytes: 1, csvFile: null, note: "" }, heaps: { mainMaxBytes: 5, workers: [] }, metrics };
      return { ...base, rows: [], file: "f.json" };
    };
    const lines = renderAggregates([{ record: rec(withIt), folder: "" }, { record: rec(legacy as RunRecord["metrics"]), folder: "" }]).trimEnd().split("\n");
    const col = lines[0]!.split(",").indexOf("clockClampEvents");
    expect(col).toBeGreaterThan(-1);
    expect(lines[1]!.split(",")[col]).toBe("2");
    expect(lines[2]!.split(",")[col]).toBe("");
  });
});
