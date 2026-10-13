/**
 * Pure analysis of a `window.__pandoraPerf` export (interface I3, schema "pandora-perf/1", src/diagnostics/perf-probe.ts)
 * and of the raw data collected by the Playwright harness. No browser here: unit-tested (perf-lib.test.ts) and
 * replayable offline on the raw JSON files of tests/perf/results/.
 *
 * Export shape used (columnar): frames.columns.{tMs, rafDeltaMs, cpuTotalMs, gpuMs, onmessageMs, latencyMs, simTimeTdbS,
 * phase, bridgeMs, navigationMs, renderUpdateMs, renderRenderMs}, messages.{handlerMs, latencyMs} distributions,
 * longTasks[], workerStats[{receivedAtMs, stats}], counters{clockClamps, ...}, summary.presentedSimYearsPerS.
 * `phase` is 0 warm-up, 1 measurement, 2 after: only phase-1 frames are analysed (the harness never slices by time).
 * A field that is absent or null is reported in `missing` and its metric is null: a missing metric is never a PASS.
 */
import { finiteNumbers, max, median, percentile, shareAbove } from "./stats.ts";
import * as T from "./thresholds.ts";

export interface Dist {
  readonly count: number;
  readonly mean: number | null;
  readonly median: number | null;
  readonly p95: number | null;
  readonly p99: number | null;
  readonly min: number | null;
  readonly max: number | null;
}

export interface WorkerStatsLike {
  readonly simYearsPerS?: number;
  readonly busyRatio?: readonly { readonly workerId: number; readonly role: string; readonly busyRatio: number }[];
  readonly stepsPerSimYear?: number;
  readonly meanIterationsPerStep?: number;
  readonly forceEvalsPerS?: number;
  readonly bufferAllocCount?: number;
}

export interface PerfReportLike {
  readonly schema?: string;
  readonly meta?: Readonly<Record<string, unknown>>;
  readonly truncated?: boolean;
  readonly frames?: { readonly count?: number; readonly columns?: Readonly<Record<string, readonly (number | null)[]>> };
  readonly messages?: { readonly count?: number; readonly handlerMs?: Dist; readonly latencyMs?: Dist };
  readonly longTasks?: readonly { readonly startMs: number; readonly durationMs: number }[];
  readonly workerStats?: readonly { readonly receivedAtMs: number; readonly stats: WorkerStatsLike }[];
  readonly counters?: Readonly<Record<string, number>>;
  readonly summary?: {
    readonly presentedSimYearsPerS?: number | null;
    /** Clock clamps inside phase 1 (probe summary). */
    readonly clockClampsInWindow?: number | null | undefined;
    /** Informative (A16): clamp events (ticks closer than 50 ms count once) inside phase 1. Absent in older exports. */
    readonly clockClampEventsInWindow?: number | null | undefined;
    /** Presentation-clock gaps > 250 ms whose simulated time was dropped, inside phase 1 (count of losses). */
    readonly clockGapLossesInWindow?: number | null;
    /** Worker -> main latency of the messages received in phase 1 only. */
    readonly latencyMsInWindow?: { readonly count?: number; readonly p50?: number | null; readonly p99?: number | null; readonly max?: number | null } | null;
  };
}

export interface AnalyzeOptions {
  /** Refresh rate of the screen, Hz (the reference machine has a 60 Hz 1920x1080 screen). Used by the vsync-lock detector. */
  readonly displayHz?: number;
  /** Requested warp, simulated years per real second, when the export has no `meta.params.warpYearsPerS`. */
  readonly warpYearsPerS?: number;
}

/** Display refresh of the reference screen (budget 1), Hz. */
export const DEFAULT_DISPLAY_HZ = 60;
/** Tolerance around a multiple of the display period for an interval to count as "vsync-grouped", ms. */
export const VSYNC_GROUP_TOLERANCE_MS = 1.5;
/** Share of rAF intervals that must be vsync-grouped to call the rAF loop vsync-locked. */
export const VSYNC_GROUP_MIN_SHARE = 0.9;

/**
 * M2: is the rAF loop locked on the display refresh (uncapped flags inoperative)? True when the frame rate does not
 * exceed the display rate + 1 Hz AND >= 90 % of the intervals lie within 1.5 ms of an integer multiple of the display
 * period. A genuinely slow uncapped run (e.g. 20 ms frames) is not grouped on the period and is not flagged.
 */
export function isVsyncLocked(rafDeltasMs: readonly number[], displayHz: number): boolean {
  if (rafDeltasMs.length < 10 || !(displayHz > 0)) return false;
  const period = 1000 / displayHz;
  const fps = 1000 / median(rafDeltasMs);
  if (!(fps <= displayHz + 1)) return false;
  const grouped = rafDeltasMs.filter((d) => {
    const k = Math.max(1, Math.round(d / period));
    return Math.abs(d - k * period) <= VSYNC_GROUP_TOLERANCE_MS;
  }).length;
  return grouped / rafDeltasMs.length >= VSYNC_GROUP_MIN_SHARE;
}

export interface LongTask {
  readonly startMs: number;
  readonly durationMs: number;
}

export interface RunMetrics {
  readonly frameCount: number;
  readonly truncated: boolean;
  readonly frameMedianMs: number | null;
  readonly frameP99Ms: number | null;
  readonly gpuMedianMs: number | null;
  readonly gpuSource: "probe" | "none";
  /** Median of max(CPU total, GPU) per frame: the spec CA-32 fallback when the uncapped flags are inoperative. */
  readonly inferredFrameMedianMs: number | null;
  readonly missedFrameShare: number | null;
  readonly sectionMediansMs: Readonly<Record<string, number>>;
  readonly cpuTotalMedianMs: number | null;
  readonly onmessageMaxMs: number | null;
  /** p99 of the Worker -> main latency over the messages received in the measurement window (summary.latencyMsInWindow). */
  readonly latencyP99Ms: number | null;
  readonly longTaskMaxMs: number | null;
  readonly longTaskCount: number;
  /** Clock clamps INSIDE the measurement window (phase 1), never the cumulative counter. */
  readonly clockClamps: number | null;
  /** Informative only (A16, never a threshold): clamp events inside the window, from the cumulative `clockClampEvents` column or summary. Absent/null in older records. */
  readonly clockClampEvents?: number | null;
  /** Presentation-clock gaps > 250 ms with lost simulated time, inside the window. */
  readonly clockGapLosses: number | null;
  /** Requested warp, simulated years per real second (P2 target: presented rate >= warp x (1 - 1e-9)). */
  readonly warpYearsPerS: number;
  /** M2: rAF loop locked on the display refresh; P1 then uses the inferred max(CPU, GPU) frame time. */
  readonly vsyncLocked: boolean;
  readonly displayHz: number;
  /** p99 of max(CPU total, GPU) per frame (used for CA-34 when the rAF loop is vsync-locked). */
  readonly inferredFrameP99Ms: number | null;
  /** Reasons that make the run unusable for the verdict (run not counted). */
  readonly invalidReasons: readonly string[];
  /** Simulated years presented per real second over the window (PerfProbe summary): P2. */
  readonly simYearsPerS: number | null;
  /** Worker production rate, mean of the stats messages inside the window (informative). */
  readonly workerSimYearsPerS: number | null;
  readonly busyRatioMaxByWorker: Readonly<Record<string, number>>;
  readonly busyRatioMax: number | null;
  readonly stepsPerSimYear: number | null;
  readonly meanIterationsPerStep: number | null;
  /** Increase of the Worker `bufferAllocCount` during the window (must be 0 after warm-up, ADR-0007). */
  readonly bufferAllocCountDelta: number | null;
  readonly missing: readonly string[];
}

function mean(values: readonly number[]): number | null {
  return values.length === 0 ? null : values.reduce((a, b) => a + b, 0) / values.length;
}

/** Names of the CPU sections of the probe and the column that holds them. */
export const SECTION_COLUMNS: Readonly<Record<string, string>> = {
  bridge: "bridgeMs",
  navigation: "navigationMs",
  renderUpdate: "renderUpdateMs",
  renderRender: "renderRenderMs",
};

/**
 * Count of events that happened INSIDE the window (phase 1). The probe summary is used when present; the cumulative
 * per-frame column is differenced as a cross-check (last window frame minus the frame before the window, or 0 at the
 * start). When both exist the larger one is kept: a clamp can never be hidden. The run-wide counter is never used.
 */
function countInWindow(column: string, fromSummary: number | null | undefined, cols: Readonly<Record<string, readonly (number | null)[]>>, inWindow: readonly number[]): number | null {
  const candidates: number[] = [];
  if (typeof fromSummary === "number" && Number.isFinite(fromSummary)) candidates.push(fromSummary);
  const c = cols[column];
  if (c !== undefined && inWindow.length > 0) {
    const last = c[inWindow[inWindow.length - 1]!];
    const first = inWindow[0]!;
    const baseline = first === 0 ? 0 : c[first - 1];
    if (typeof last === "number" && typeof baseline === "number") candidates.push(last - baseline);
  }
  return candidates.length > 0 ? Math.max(...candidates) : null;
}

/**
 * @param report       parsed `window.__pandoraPerf.toJSON()` (or `{}` when the probe is absent: everything is "missing")
 * @param ownLongTasks long tasks seen by the harness' own PerformanceObserver (cross-check of the probe's list)
 */
export function analyzeRun(report: PerfReportLike, ownLongTasks: readonly LongTask[] = [], options: AnalyzeOptions = {}): RunMetrics {
  const missing: string[] = [];
  const invalidReasons: string[] = [];
  const cols = report.frames?.columns ?? {};
  const phase = cols["phase"] ?? [];
  const inWindow: number[] = [];
  phase.forEach((p, i) => p === 1 && inWindow.push(i));
  if (inWindow.length === 0) missing.push("frames in the measurement window (phase 1)");
  const col = (name: string): number[] => finiteNumbers(inWindow.map((i) => cols[name]?.[i]));

  const raf = col("rafDeltaMs");
  const gpu = col("gpuMs");
  const onmsg = col("onmessageMs");
  if (inWindow.length > 0 && raf.length === 0) missing.push("rafDeltaMs");
  if (inWindow.length > 0 && gpu.length === 0) missing.push("gpuMs (no timer query: use the DevTools GPU track, spec CA-32)");
  if (inWindow.length > 0 && onmsg.length === 0) missing.push("onmessageMs");

  const sectionMedians: Record<string, number> = {};
  for (const [name, column] of Object.entries(SECTION_COLUMNS)) {
    const v = col(column);
    if (v.length > 0) sectionMedians[name] = median(v);
    else if (inWindow.length > 0) missing.push(`section ${name}`);
  }
  const cpuTotals = col("cpuTotalMs");
  const inferred = inWindow.map((i) => {
    const cpu = cols["cpuTotalMs"]?.[i];
    const g = cols["gpuMs"]?.[i];
    return Math.max(typeof cpu === "number" ? cpu : 0, typeof g === "number" ? g : 0);
  });

  // Time window of phase 1, ms on the rAF clock (same clock as long tasks and worker stats `receivedAtMs`).
  const tMs = inWindow.map((i) => cols["tMs"]?.[i]).filter((x): x is number => typeof x === "number");
  const t0 = tMs.length > 0 ? tMs[0]! : Number.NaN;
  const t1 = tMs.length > 0 ? tMs[tMs.length - 1]! : Number.NaN;
  const allStats = report.workerStats ?? [];
  const stats = allStats.filter((s) => s.receivedAtMs >= t0 && s.receivedAtMs <= t1);
  const before = allStats.filter((s) => s.receivedAtMs < t0).pop();
  if (stats.length === 0) missing.push("worker stats inside the window");

  const busyByWorker: Record<string, number> = {};
  for (const s of stats) {
    for (const b of s.stats.busyRatio ?? []) {
      const key = `${b.role}#${b.workerId}`;
      busyByWorker[key] = Math.max(busyByWorker[key] ?? 0, b.busyRatio);
    }
  }
  const busyMax = Object.values(busyByWorker);
  const allocInWindow = finiteNumbers(stats.map((s) => s.stats.bufferAllocCount));
  const allocBefore = before?.stats.bufferAllocCount;
  let allocDelta: number | null = null;
  if (allocInWindow.length > 0) allocDelta = Math.max(...allocInWindow) - (typeof allocBefore === "number" ? allocBefore : Math.min(...allocInWindow));

  const probeTasks = (report.longTasks ?? []).filter((t) => t.startMs >= t0 && t.startMs <= t1);
  const ownTasks = ownLongTasks.filter((t) => t.startMs >= t0 && t.startMs <= t1);
  const tasks = [...probeTasks, ...ownTasks];

  const clamps = countInWindow("clockClamps", report.summary?.clockClampsInWindow, cols, inWindow);
  if (clamps === null) missing.push("clock clamps in the window (summary.clockClampsInWindow or clockClamps column)");
  // Informative: same windowing as clockClamps; a missing column is not an error and not listed in `missing`.
  const clampEvents = countInWindow("clockClampEvents", report.summary?.clockClampEventsInWindow, cols, inWindow);
  const gapLosses = countInWindow("clockGapLosses", report.summary?.clockGapLossesInWindow, cols, inWindow);
  if (gapLosses === null) missing.push("clock gap losses in the window (summary.clockGapLossesInWindow: old export?)");
  const lat = report.summary?.latencyMsInWindow;
  const latencyP99 = lat !== undefined && lat !== null && (lat.count ?? 0) > 0 && typeof lat.p99 === "number" ? lat.p99 : null;
  if (latencyP99 === null) missing.push("latency p99 in the window (summary.latencyMsInWindow: old export?)");
  const presented = report.summary?.presentedSimYearsPerS;
  if (typeof presented !== "number") missing.push("presentedSimYearsPerS");
  const metaWarp = (report.meta?.["params"] as { warpYearsPerS?: unknown } | undefined)?.warpYearsPerS;
  const warp = typeof metaWarp === "number" && metaWarp > 0 ? metaWarp : (options.warpYearsPerS ?? 1);
  const displayHz = options.displayHz ?? DEFAULT_DISPLAY_HZ;
  const vsyncLocked = isVsyncLocked(raf, displayHz);
  if (vsyncLocked) {
    missing.push(`rAF locked on vsync (${displayHz} Hz): frame time inferred as max(CPU, GPU)`);
    if (gpu.length === 0) invalidReasons.push("rAF locked on vsync and no GPU time: P1 cannot be measured (run invalid, spec CA-32)");
  }
  if (report.truncated === true) invalidReasons.push("probe export truncated (frame buffer full)");
  const inferredSeries = inWindow.length > 0 && cpuTotals.length > 0 ? inferred : [];

  return {
    frameCount: inWindow.length,
    truncated: report.truncated === true,
    frameMedianMs: raf.length > 0 ? median(raf) : null,
    frameP99Ms: raf.length > 0 ? percentile(raf, 99) : null,
    gpuMedianMs: gpu.length > 0 ? median(gpu) : null,
    gpuSource: gpu.length > 0 ? "probe" : "none",
    inferredFrameMedianMs: inferredSeries.length > 0 ? median(inferredSeries) : null,
    inferredFrameP99Ms: inferredSeries.length > 0 ? percentile(inferredSeries, 99) : null,
    vsyncLocked,
    displayHz,
    warpYearsPerS: warp,
    clockGapLosses: gapLosses,
    invalidReasons,
    missedFrameShare: raf.length > 0 ? shareAbove(raf, T.MISSED_FRAME_DELTA_MS) : null,
    sectionMediansMs: sectionMedians,
    cpuTotalMedianMs: cpuTotals.length > 0 ? median(cpuTotals) : null,
    onmessageMaxMs: onmsg.length > 0 ? max(onmsg) : null,
    latencyP99Ms: latencyP99,
    longTaskMaxMs: inWindow.length > 0 ? (tasks.length > 0 ? max(tasks.map((t) => t.durationMs)) : 0) : null,
    longTaskCount: tasks.length,
    clockClamps: clamps,
    clockClampEvents: clampEvents,
    simYearsPerS: typeof presented === "number" ? presented : null,
    workerSimYearsPerS: mean(finiteNumbers(stats.map((s) => s.stats.simYearsPerS))),
    busyRatioMaxByWorker: busyByWorker,
    busyRatioMax: busyMax.length > 0 ? max(busyMax) : null,
    stepsPerSimYear: mean(finiteNumbers(stats.map((s) => s.stats.stepsPerSimYear))),
    meanIterationsPerStep: mean(finiteNumbers(stats.map((s) => s.stats.meanIterationsPerStep))),
    bufferAllocCountDelta: allocDelta,
    missing,
  };
}

export type Verdict = "PASS" | "FAIL" | "non mesuré";

export interface CaRow {
  readonly ca: string;
  readonly criterion: string;
  readonly threshold: string;
  readonly measured: string;
  readonly verdict: Verdict;
}

const fmt = (x: number | null, digits = 2): string => (x === null ? "n/a" : x.toFixed(digits));
const le = (x: number | null, limit: number): Verdict => (x === null ? "non mesuré" : x <= limit ? "PASS" : "FAIL");

export interface ExtraMeasures {
  readonly vramDeltaBytes: number | null;
  readonly mainHeapMaxBytes: number | null;
  readonly simWorkerHeapMaxBytes: number | null;
  readonly particleWorkerHeapMaxBytes: number | null;
  /** Mode C: shard heaps are required, absence is "non mesuré". */
  readonly requireParticleWorkerHeap?: boolean;
}

/** Per-run CA rows (CA-23/24, CA-32..CA-42) for a run with the standard flags; VRAM and heaps are passed in. */
export function evaluateRun(m: RunMetrics, extra: ExtraMeasures): CaRow[] {
  // M2: on a vsync-locked rAF loop the rAF interval is the display period, not the cost: use max(CPU, GPU).
  const frameForP1 = m.vsyncLocked ? (m.gpuMedianMs === null ? null : m.inferredFrameMedianMs) : (m.frameMedianMs ?? m.inferredFrameMedianMs);
  const frameP99 = m.vsyncLocked ? (m.gpuMedianMs === null ? null : m.inferredFrameP99Ms) : m.frameP99Ms;
  const p1Frame = le(frameForP1, T.FRAME_MEDIAN_MAX_MS);
  const p1Gpu = le(m.gpuMedianMs, T.GPU_MEDIAN_MAX_MS);
  const p1: Verdict = p1Frame === "FAIL" || p1Gpu === "FAIL" ? "FAIL" : p1Frame === "PASS" && p1Gpu === "PASS" ? "PASS" : "non mesuré";
  const p2 = p2Verdict(m);
  const budgeted = Object.entries(T.SECTION_MEDIAN_BUDGET_MS).map(([name, budget]) => ({ name, value: m.sectionMediansMs[name] ?? null, budget }));
  const sectionsOk: Verdict = budgeted.some((s) => s.value === null) || m.cpuTotalMedianMs === null ? "non mesuré" : budgeted.every((s) => s.value! <= s.budget) && m.cpuTotalMedianMs <= T.CPU_TOTAL_BUDGET_MS ? "PASS" : "FAIL";
  const allocVerdict: Verdict = m.bufferAllocCountDelta === null ? "non mesuré" : m.bufferAllocCountDelta === 0 ? "PASS" : "FAIL";
  const ca41: Verdict = sectionsOk === "FAIL" || allocVerdict === "FAIL" ? "FAIL" : sectionsOk === "PASS" && allocVerdict === "PASS" ? "PASS" : "non mesuré";
  return [
    { ca: "CA-32", criterion: "P1 fluidité", threshold: `frame médian <= ${T.FRAME_MEDIAN_MAX_MS.toFixed(2)} ms ET GPU médian <= ${T.GPU_MEDIAN_MAX_MS.toFixed(2)} ms`, measured: `frame ${fmt(frameForP1)} ms${m.vsyncLocked ? ` (inféré max(CPU,GPU) : rAF verrouillé vsync ${m.displayHz} Hz)` : m.frameMedianMs === null ? " (inféré)" : ""}; GPU ${fmt(m.gpuMedianMs)} ms (${m.gpuSource})`, verdict: p1 },
    { ca: "CA-33", criterion: "P2 débit", threshold: `0 bornage en fenêtre ET 0 perte sur trou > 250 ms ET débit présenté >= warp x (1 - ${T.P2_RELATIVE_TOLERANCE.toExponential(0)}) = ${fmt(requiredYearsPerS(m), 9)} an/s`, measured: `${fmt(m.simYearsPerS, 9)} an/s présenté (Worker ${fmt(m.workerSimYearsPerS, 3)}); bornages en fenêtre ${m.clockClamps ?? "n/a"}; pertes sur trou ${m.clockGapLosses ?? "n/a"}`, verdict: p2 },
    { ca: "CA-34", criterion: "P1+ régularité", threshold: `p99 <= ${T.FRAME_P99_MAX_MS} ms`, measured: `${fmt(frameP99)} ms${m.vsyncLocked ? " (inféré, rAF verrouillé vsync)" : ""}`, verdict: le(frameP99, T.FRAME_P99_MAX_MS) },
    { ca: "CA-36", criterion: "P3 thread principal", threshold: `tâche longue <= ${T.LONG_TASK_MAX_MS} ms ET onmessage max <= ${T.ONMESSAGE_MAX_MS} ms`, measured: `tâche longue max ${fmt(m.longTaskMaxMs)} ms (${m.longTaskCount}); onmessage max ${fmt(m.onmessageMaxMs)} ms`, verdict: m.onmessageMaxMs === null || m.longTaskMaxMs === null ? "non mesuré" : m.longTaskMaxMs <= T.LONG_TASK_MAX_MS && m.onmessageMaxMs <= T.ONMESSAGE_MAX_MS ? "PASS" : "FAIL" },
    { ca: "CA-37", criterion: "P4 VRAM", threshold: `pic - base < ${(T.VRAM_DELTA_MAX_BYTES / 1e9).toFixed(1)} Go`, measured: extra.vramDeltaBytes === null ? "n/a" : `${(extra.vramDeltaBytes / 1e9).toFixed(3)} Go`, verdict: extra.vramDeltaBytes === null ? "non mesuré" : extra.vramDeltaBytes < T.VRAM_DELTA_MAX_BYTES ? "PASS" : "FAIL" },
    { ca: "CA-39", criterion: "M1 transfert", threshold: `latence p99 (fenêtre de mesure) <= ${T.LATENCY_P99_MAX_MS} ms`, measured: `${m.latencyP99Ms === null ? "non mesurée (export sans summary.latencyMsInWindow)" : `${fmt(m.latencyP99Ms)} ms`}`, verdict: le(m.latencyP99Ms, T.LATENCY_P99_MAX_MS) },
    { ca: "CA-41", criterion: "Sections CPU", threshold: `bridge <= 0,5, render.update <= 1,0, render.render <= 4,0, total <= ${T.CPU_TOTAL_BUDGET_MS} ms ; allocations de tampons après chauffe = 0`, measured: `${Object.entries(m.sectionMediansMs).map(([k, v]) => `${k} ${v.toFixed(2)}`).join(", ") || "n/a"}; total ${fmt(m.cpuTotalMedianMs)} ms; allocs ${m.bufferAllocCountDelta ?? "n/a"}`, verdict: ca41 },
    { ca: "CA-42", criterion: "Mémoire JS", threshold: "tas principal <= 300 Mo ; Worker simulation <= 300 Mo ; Worker masses-tests <= 50 Mo", measured: `principal ${mb(extra.mainHeapMaxBytes)}; simulation ${mb(extra.simWorkerHeapMaxBytes)}; masses-tests ${mb(extra.particleWorkerHeapMaxBytes)}`, verdict: heapVerdict(extra) },
    { ca: "CA-23/24", criterion: "Occupation Workers", threshold: `<= ${T.WORKER_BUSY_MAX * 100} % par Worker`, measured: `max ${m.busyRatioMax === null ? "n/a" : `${(m.busyRatioMax * 100).toFixed(1)} %`} (${Object.entries(m.busyRatioMaxByWorker).map(([k, v]) => `${k} ${(v * 100).toFixed(0)} %`).join(", ")})`, verdict: le(m.busyRatioMax, T.WORKER_BUSY_MAX) },
  ];
}

/** Presented-rate floor of P2: the larger of the spec's 1.0 year/s and the requested warp, minus a float tolerance. */
export function requiredYearsPerS(m: Pick<RunMetrics, "warpYearsPerS">): number {
  return Math.max(T.SIM_YEARS_PER_S_MIN, m.warpYearsPerS) * (1 - T.P2_RELATIVE_TOLERANCE);
}

/**
 * P2 (orchestrator decision, B1): held iff 0 clock clamp in the window AND 0 time lost on a > 250 ms gap in the window
 * AND presented rate >= warp x (1 - 1e-9). The presentation clock advances by exactly warp x dt and never overtakes the
 * last frame, so the presented rate is <= warp up to float noise: ">= 1.0" would fail perfect runs.
 */
export function p2Verdict(m: RunMetrics): Verdict {
  const failing = (m.clockClamps !== null && m.clockClamps > 0) || (m.clockGapLosses !== null && m.clockGapLosses > 0) || (m.simYearsPerS !== null && m.simYearsPerS < requiredYearsPerS(m));
  if (failing) return "FAIL";
  return m.clockClamps === null || m.clockGapLosses === null || m.simYearsPerS === null ? "non mesuré" : "PASS";
}

const mb = (b: number | null): string => (b === null ? "n/a" : `${(b / 1e6).toFixed(0)} Mo`);

function heapVerdict(e: ExtraMeasures): Verdict {
  const checks: Verdict[] = [
    le(e.mainHeapMaxBytes, T.MAIN_HEAP_MAX_BYTES),
    le(e.simWorkerHeapMaxBytes, T.SIM_WORKER_HEAP_MAX_BYTES),
    e.particleWorkerHeapMaxBytes === null && e.requireParticleWorkerHeap !== true ? "PASS" : le(e.particleWorkerHeapMaxBytes, T.PARTICLE_WORKER_HEAP_MAX_BYTES),
  ];
  if (checks.includes("FAIL")) return "FAIL";
  return checks.includes("non mesuré") ? "non mesuré" : "PASS";
}

/** Worst of several runs for one metric (spec 6 step 8): the largest for "lower is better", the smallest otherwise. */
export function worstOf(values: readonly (number | null)[], lowerIsBetter: boolean): number | null {
  const v = values.filter((x): x is number => x !== null);
  if (v.length < values.length || v.length === 0) return null; // a missing run is not a pass
  return lowerIsBetter ? Math.max(...v) : Math.min(...v);
}

/** CA-35: share of missed frames of a vsync-capped run (rAF delta > 1.5 x 16.67 ms) <= 1 %. */
export function evaluateCappedRun(m: RunMetrics): CaRow {
  return { ca: "CA-35", criterion: "60 Hz plafonné", threshold: `frames manquées <= ${T.MISSED_FRAME_MAX_SHARE * 100} %`, measured: m.missedFrameShare === null ? "n/a" : `${(m.missedFrameShare * 100).toFixed(2)} %`, verdict: le(m.missedFrameShare, T.MISSED_FRAME_MAX_SHARE) };
}
