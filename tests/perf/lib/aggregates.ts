/**
 * Per-run aggregates: one CSV line per run with every value of the synthesis. Versioned in git, while the raw per-frame
 * JSON/CSV of tests/perf/results/** is not (about 289 MB per campaign). Pure: no fs (unit-tested in perf-lib.test.ts).
 */
import { exclusionReasons, runName, workerHeapMaxima } from "./run-record.ts";
import type { RunRecord } from "./run-record.ts";

/** A record plus the sub-directory it was read from ("" = the campaign directory itself, e.g. "info-k2"). */
export interface LocatedRecord {
  readonly record: RunRecord;
  readonly folder: string;
}

const csvCell = (v: string | number | boolean | null | undefined): string => {
  if (v === null || v === undefined) return "";
  const t = String(v);
  return /[",\n;]/.test(t) ? `"${t.replaceAll('"', '""')}"` : t;
};

/** True for a harness run record; false for microbench.json, config.json, summary files... */
export function isRunRecord(x: unknown): x is RunRecord {
  const r = x as Partial<RunRecord> | null;
  return typeof r === "object" && r !== null && r.schema === 1 && typeof r.scene === "string" && typeof r.option === "string" && typeof r.gpu === "object" && r.gpu !== null && typeof r.metrics === "object" && r.metrics !== null && Array.isArray(r.rows);
}

const COLUMNS = [
  "folder", "file", "scene", "option", "k", "eps", "run", "kind", "commit", "dirty", "startedAt", "counted", "exclusion",
  "frameMedianMs", "inferredFrameMedianMs", "vsyncLocked", "frameP99Ms", "inferredFrameP99Ms", "gpuMedianMs", "cpuTotalMedianMs", "missedFrameShare",
  "simYearsPerS", "workerSimYearsPerS", "clockClamps", "clockClampEvents", "clockGapLosses", "busyRatioMax", "longTaskMaxMs", "longTaskCount", "onmessageMaxMs", "latencyP99Ms",
  "stepsPerSimYear", "meanIterationsPerStep", "bufferAllocCountDelta", "vramPeakBytes", "vramDeltaBytes", "heapMainMaxBytes", "heapSimWorkerMaxBytes", "heapParticleWorkerMaxBytes",
] as const;

/** CSV (header + one line per run, counted or not) with metrics, VRAM, heaps and, per CA, measured value and verdict. */
export function renderAggregates(items: readonly LocatedRecord[]): string {
  const cas = [...new Set(items.flatMap((i) => i.record.rows.map((r) => r.ca)))].sort();
  const header = [...COLUMNS, ...cas.flatMap((ca) => [`${ca}_verdict`, `${ca}_measured`])];
  const lines = items.map(({ record: r, folder }) => {
    const m = r.metrics;
    const w = workerHeapMaxima(r.heaps.workers);
    const why = exclusionReasons(r);
    const cells: (string | number | boolean | null)[] = [
      folder, runName(r), r.scene, r.option, r.k, r.query["eps"] ?? "", r.run, r.kind, r.commit, r.dirtyWorkingTree, r.startedAt, why.length === 0, why.join(" | "),
      m.frameMedianMs, m.inferredFrameMedianMs, m.vsyncLocked, m.frameP99Ms, m.inferredFrameP99Ms, m.gpuMedianMs, m.cpuTotalMedianMs, m.missedFrameShare,
      m.simYearsPerS, m.workerSimYearsPerS, m.clockClamps, m.clockClampEvents ?? null, m.clockGapLosses, m.busyRatioMax, m.longTaskMaxMs, m.longTaskCount, m.onmessageMaxMs, m.latencyP99Ms,
      m.stepsPerSimYear, m.meanIterationsPerStep, m.bufferAllocCountDelta, r.vram.peakBytes, r.vram.deltaBytes, r.heaps.mainMaxBytes, w.sim, w.particles,
      ...cas.flatMap((ca) => {
        const row = r.rows.find((x) => x.ca === ca);
        return [row?.verdict ?? "", row?.measured ?? ""];
      }),
    ];
    return cells.map(csvCell).join(",");
  });
  return `${[header.join(","), ...lines].join("\n")}\n`;
}
