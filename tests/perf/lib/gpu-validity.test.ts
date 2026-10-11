/** Test of the run-validity check itself: a software-rendered run must never be counted. */
import { describe, expect, it } from "vitest";
import { checkRenderer } from "./gpu-validity.ts";
import { renderInvalidRuns, renderPerfRows, renderSynthesis } from "./run-record.ts";
import type { RunRecord } from "./run-record.ts";
import { analyzeRun } from "./probe-analysis.ts";

describe("GPU validity of a perf run", () => {
  it("accepts the reference GPU through ANGLE/D3D11", () => {
    expect(checkRenderer("ANGLE (AMD, AMD Radeon RX 6700 (0x000073DF) Direct3D11 vs_5_0 ps_5_0, D3D11)").valid).toBe(true);
  });
  it.each([
    "ANGLE (Google, Vulkan 1.3.0 (SwiftShader Device (Subzero) (0x0000C0DE)), SwiftShader driver)",
    "llvmpipe (LLVM 15.0.7, 256 bits)",
    "ANGLE (Microsoft, Microsoft Basic Render Driver Direct3D11 vs_5_0 ps_5_0, D3D11)",
    "ANGLE (Google, SwiftShader RX 6700 trap)",
  ])("rejects software rendering: %s", (r) => {
    expect(checkRenderer(r).valid).toBe(false);
  });
  it("rejects another GPU and a missing renderer", () => {
    expect(checkRenderer("ANGLE (NVIDIA, GeForce GTX 1660, D3D11)").valid).toBe(false);
    expect(checkRenderer(null).valid).toBe(false);
    expect(checkRenderer("").valid).toBe(false);
  });

  it("invalid runs are excluded from the tables and reported", () => {
    const base = {
      schema: 1 as const, kind: "perf" as const, scene: "bench" as const, option: "B" as const, k: null, run: 1, url: "u", query: {}, commit: "c", dirtyWorkingTree: false, startedAt: "", chromeVersion: "x", chromeFlags: [],
      probeDone: true, perturbedByScreenshots: false, probeExport: null, ownLongTasks: [], consoleErrors: [],
      vram: { gpuPid: 1, baselineMaxBytes: 1, peakBytes: 2, deltaBytes: 1, csvFile: null, note: "" }, heaps: { mainMaxBytes: 1, workers: [] }, metrics: analyzeRun({}),
      rows: [{ ca: "CA-32", criterion: "c", threshold: "t", measured: "m", verdict: "PASS" as const }],
    };
    const soft: RunRecord = { ...base, gpu: { unmaskedRenderer: "SwiftShader", unmaskedVendor: null, featureStatus: {}, devices: [], ...checkRenderer("SwiftShader") } };
    const hard: RunRecord = { ...base, run: 2, gpu: { unmaskedRenderer: "ANGLE (AMD, AMD Radeon RX 6700)", unmaskedVendor: null, featureStatus: {}, devices: [], ...checkRenderer("ANGLE (AMD, AMD Radeon RX 6700)") } };
    expect(renderPerfRows([soft, hard])).not.toContain("| bench | B | 1 |");
    expect(renderPerfRows([soft, hard])).toContain("| bench | B | 2 |");
    expect(renderSynthesis([soft])).not.toContain("CA-32");
    expect(renderInvalidRuns([soft, hard])).toContain("INVALIDE (non compté) bench_B_run1");
    expect(renderInvalidRuns([hard])).toBe("Aucun run invalide.");
  });
});
