/**
 * PerfProbe (interface I3, spec 001): per-frame instrumentation of the prototype, exported as JSON.
 *
 * Per frame (columns of equal length): rAF timestamp and delta, CPU sections (bridge, navigation,
 * render.update, render.render, ms), total CPU, GPU time (ms, null when no timer query), per-section GPU
 * time, longest `onmessage` handler and largest worker -> main latency among the messages received since the
 * previous frame, presented simulation time, and the protocol phase (0 warm-up, 1 measurement, 2 after).
 * Aggregates: long tasks, clock clamps, worker `stats` history, message-level handler / latency series,
 * JS heap samples, renderer facts. The summary is computed over phase 1 only.
 *
 * Storage is preallocated typed arrays: recording a frame allocates nothing.
 */
import { GPU_SECTIONS } from "../render/gpu-timer.ts";
import type { WorkerStats } from "../contracts/index.ts";
import { distribution, type Distribution } from "./stats.ts";

export const CPU_SECTIONS = ["bridge", "navigation", "renderUpdate", "renderRender"] as const;
export type CpuSection = (typeof CPU_SECTIONS)[number];

export const PERF_SCHEMA = "pandora-perf/1";

/** Frame period at 60 Hz, ms; a frame "misses" when its rAF delta exceeds 1.5 x this (CA-35). */
const FRAME_60HZ_MS = 1000 / 60;

export interface PerfProbeOptions {
  /** Protocol: warm-up excluded from the summary, then measured window (spec 001 section 5). */
  readonly warmupS: number;
  readonly measureS: number;
  /** Maximum number of recorded frames; recording stops (and `truncated` is set) beyond it. */
  readonly capacityFrames?: number;
  readonly capacityMessages?: number;
  /** Monotonic clock, ms. */
  readonly now?: () => number;
}

export interface LongTaskRecord {
  readonly startMs: number;
  readonly durationMs: number;
}

export interface HeapSample {
  readonly tMs: number;
  readonly usedBytes: number;
}

export interface WorkerStatsRecord {
  readonly receivedAtMs: number;
  readonly stats: WorkerStats;
}

/** Surface used by the application loop; `NoopProbe` implements it without cost when `perf=0`. */
export interface FrameProbe {
  readonly enabled: boolean;
  now(): number;
  /** Starts a frame at the rAF timestamp; returns the frame index. */
  beginFrame(rafTimestampMs: number): number;
  endSection(section: CpuSection, startMs: number): void;
  /** `clockClamps` is the cumulative bridge counter, `pathTimeS` the camera path time (NaN when not started). */
  endFrame(simTimeTdbS: number, clockClamps: number, pathTimeS: number, clockGapLosses?: number, clockClampEvents?: number): void;
  onMessage(type: string, handlerMs: number, latencyMs: number | null): void;
  onWorkerStats(stats: WorkerStats): void;
  onGpuResult(frameIndex: number, totalMs: number, sectionMs: Float64Array): void;
  onLongTask(startMs: number, durationMs: number): void;
  /** True once the measurement window has elapsed. */
  readonly done: boolean;
}

export const NOOP_PROBE: FrameProbe = {
  enabled: false,
  done: false,
  now: () => performance.now(),
  beginFrame: () => 0,
  endSection: () => undefined,
  endFrame: () => undefined,
  onMessage: () => undefined,
  onWorkerStats: () => undefined,
  onGpuResult: () => undefined,
  onLongTask: () => undefined,
};

export interface PerfReport {
  readonly schema: typeof PERF_SCHEMA;
  readonly meta: Readonly<Record<string, unknown>>;
  readonly protocol: { readonly warmupS: number; readonly measureS: number };
  readonly truncated: boolean;
  readonly frames: {
    readonly count: number;
    readonly columns: Readonly<Record<string, readonly (number | null)[]>>;
    readonly gpuSectionsMs: Readonly<Record<string, readonly (number | null)[]>>;
  };
  readonly messages: {
    readonly count: number;
    readonly handlerMs: Distribution;
    readonly latencyMs: Distribution;
  };
  readonly longTasks: readonly LongTaskRecord[];
  readonly workerStats: readonly WorkerStatsRecord[];
  readonly heapSamples: readonly HeapSample[];
  readonly counters: Readonly<Record<string, number>>;
  readonly summary: PerfSummary;
}

export interface PerfSummary {
  readonly measuredFrames: number;
  readonly measuredDurationS: number;
  readonly fps: number | null;
  readonly frameMs: Distribution;
  readonly cpuTotalMs: Distribution;
  readonly gpuMs: Distribution;
  /** max(CPU total, GPU) per frame: the spec's fallback frame time when the flags are inoperative. */
  readonly effectiveFrameMs: Distribution;
  readonly cpuSectionMs: Readonly<Record<CpuSection, Distribution>>;
  readonly gpuSectionMs: Readonly<Record<string, Distribution>>;
  readonly onmessageMs: Distribution;
  readonly latencyMs: Distribution;
  /** Worker -> main latency of the messages received during phase 1 only (warm-up excluded), ms. */
  readonly latencyMsInWindow: LatencyInWindow;
  readonly missedFramesAt60HzRatio: number | null;
  readonly longTaskCount: number;
  readonly longTaskMaxMs: number | null;
  /** Clock clamps (Worker late) during the measured window; P2 requires 0. */
  readonly clockClampsInWindow: number | null;
  /** Presentation-clock gaps > 250 ms whose simulated time was dropped, during the measured window. */
  readonly clockGapLossesInWindow: number | null;
  /** Simulated Julian years presented per real second over the window (P2). */
  readonly presentedSimYearsPerS: number | null;
}

export interface LatencyInWindow {
  readonly count: number;
  readonly p50: number;
  readonly p99: number;
  readonly max: number;
}

const JULIAN_YEAR_S = 365.25 * 86_400;

export class PerfProbe implements FrameProbe {
  readonly enabled = true;
  private readonly options: PerfProbeOptions;
  private readonly clock: () => number;
  private readonly capacity: number;
  private count = 0;
  private truncated = false;

  private readonly tMs: Float64Array;
  private readonly rafDeltaMs: Float64Array;
  private readonly sections: Float64Array[];
  private readonly cpuTotalMs: Float64Array;
  private readonly gpuMs: Float64Array;
  private readonly gpuSections: Float64Array[];
  private readonly onmessageMs: Float64Array;
  private readonly latencyMs: Float64Array;
  private readonly simTimeTdbS: Float64Array;
  private readonly clockClamps: Float64Array;
  private readonly clockGapLosses: Float64Array;
  private readonly clockClampEvents: Float64Array;
  private readonly pathTimeS: Float64Array;
  private readonly phase: Uint8Array;

  private readonly msgHandlerMs: Float64Array;
  private readonly msgLatencyMs: Float64Array;
  /** Protocol phase current when each latency sample was received. */
  private readonly msgLatencyPhase: Uint8Array;
  private msgCount = 0;
  private msgLatencyCount = 0;

  private currentPhase = 0;
  private lastRafMs = Number.NaN;
  private currentIndex = -1;
  private pendingHandlerMax = Number.NaN;
  private pendingLatencyMax = Number.NaN;
  private doneFlag = false;
  private measureStartIndex = -1;
  private measureEndIndex = -1;

  private readonly longTasks: LongTaskRecord[] = [];
  private readonly workerStats: WorkerStatsRecord[] = [];
  private readonly heap: HeapSample[] = [];
  private lastHeapMs = -Infinity;
  private meta: Record<string, unknown> = {};
  private counters: () => Record<string, number> = () => ({});

  constructor(options: PerfProbeOptions) {
    this.options = options;
    this.clock = options.now ?? (() => performance.now());
    const n = options.capacityFrames ?? 200_000;
    this.capacity = n;
    this.tMs = new Float64Array(n);
    this.rafDeltaMs = new Float64Array(n).fill(Number.NaN);
    this.sections = CPU_SECTIONS.map(() => new Float64Array(n));
    this.cpuTotalMs = new Float64Array(n);
    this.gpuMs = new Float64Array(n).fill(Number.NaN);
    this.gpuSections = GPU_SECTIONS.map(() => new Float64Array(n).fill(Number.NaN));
    this.onmessageMs = new Float64Array(n).fill(Number.NaN);
    this.latencyMs = new Float64Array(n).fill(Number.NaN);
    this.simTimeTdbS = new Float64Array(n);
    this.clockClamps = new Float64Array(n);
    this.clockGapLosses = new Float64Array(n);
    this.clockClampEvents = new Float64Array(n);
    this.pathTimeS = new Float64Array(n).fill(Number.NaN);
    this.phase = new Uint8Array(n);
    const m = options.capacityMessages ?? 400_000;
    this.msgHandlerMs = new Float64Array(m);
    this.msgLatencyMs = new Float64Array(m);
    this.msgLatencyPhase = new Uint8Array(m);
  }

  get done(): boolean {
    return this.doneFlag;
  }

  now(): number {
    return this.clock();
  }

  /** Metadata merged into the export (URL parameters, GL facts, configuration). */
  setMeta(meta: Record<string, unknown>): void {
    this.meta = { ...this.meta, ...meta };
  }

  /** Counters read at export time (e.g. bridge clock clamps). */
  setCounters(read: () => Record<string, number>): void {
    this.counters = read;
  }

  beginFrame(rafTimestampMs: number): number {
    if (this.count >= this.capacity) {
      this.truncated = true;
      this.currentIndex = -1;
      return -1;
    }
    const i = this.count;
    this.currentIndex = i;
    this.tMs[i] = rafTimestampMs;
    this.rafDeltaMs[i] = Number.isNaN(this.lastRafMs) ? Number.NaN : rafTimestampMs - this.lastRafMs;
    this.lastRafMs = rafTimestampMs;
    const elapsedS = (rafTimestampMs - this.tMs[0]) / 1000;
    const phase = elapsedS < this.options.warmupS ? 0 : elapsedS < this.options.warmupS + this.options.measureS ? 1 : 2;
    this.phase[i] = phase;
    this.currentPhase = phase;
    if (phase === 1 && this.measureStartIndex < 0) this.measureStartIndex = i;
    if (phase === 2 && this.measureEndIndex < 0) {
      this.measureEndIndex = i;
      this.doneFlag = true;
    }
    for (const s of this.sections) s[i] = 0;
    return i;
  }

  endSection(section: CpuSection, startMs: number): void {
    const i = this.currentIndex;
    if (i < 0) return;
    this.sections[CPU_SECTIONS.indexOf(section)][i] += this.clock() - startMs;
  }

  endFrame(simTimeTdbS: number, clockClamps: number, pathTimeS: number, clockGapLosses = 0, clockClampEvents = 0): void {
    const i = this.currentIndex;
    if (i < 0) return;
    this.clockClamps[i] = clockClamps;
    this.pathTimeS[i] = pathTimeS;
    this.clockGapLosses[i] = clockGapLosses;
    this.clockClampEvents[i] = clockClampEvents;
    let total = 0;
    for (const s of this.sections) total += s[i];
    this.cpuTotalMs[i] = total;
    this.simTimeTdbS[i] = simTimeTdbS;
    this.onmessageMs[i] = this.pendingHandlerMax;
    this.latencyMs[i] = this.pendingLatencyMax;
    this.pendingHandlerMax = Number.NaN;
    this.pendingLatencyMax = Number.NaN;
    this.count = i + 1;
    this.sampleHeap();
  }

  onMessage(type: string, handlerMs: number, latencyMs: number | null): void {
    if (type !== "frame") return;
    if (this.msgCount < this.msgHandlerMs.length) this.msgHandlerMs[this.msgCount++] = handlerMs;
    if (!(handlerMs <= this.pendingHandlerMax)) this.pendingHandlerMax = handlerMs;
    if (latencyMs !== null) {
      if (this.msgLatencyCount < this.msgLatencyMs.length) {
        this.msgLatencyPhase[this.msgLatencyCount] = this.currentPhase;
        this.msgLatencyMs[this.msgLatencyCount++] = latencyMs;
      }
      if (!(latencyMs <= this.pendingLatencyMax)) this.pendingLatencyMax = latencyMs;
    }
  }

  onWorkerStats(stats: WorkerStats): void {
    this.workerStats.push({ receivedAtMs: this.clock(), stats });
  }

  onGpuResult(frameIndex: number, totalMs: number, sectionMs: Float64Array): void {
    if (frameIndex < 0 || frameIndex >= this.capacity) return;
    this.gpuMs[frameIndex] = totalMs;
    for (let k = 0; k < this.gpuSections.length; k++) this.gpuSections[k][frameIndex] = sectionMs[k];
  }

  onLongTask(startMs: number, durationMs: number): void {
    this.longTasks.push({ startMs, durationMs });
  }

  report(): PerfReport {
    const n = this.count;
    const col = (a: Float64Array) => toNullable(a, n);
    const columns: Record<string, readonly (number | null)[]> = {
      tMs: col(this.tMs),
      rafDeltaMs: col(this.rafDeltaMs),
      cpuTotalMs: col(this.cpuTotalMs),
      gpuMs: col(this.gpuMs),
      onmessageMs: col(this.onmessageMs),
      latencyMs: col(this.latencyMs),
      simTimeTdbS: col(this.simTimeTdbS),
      clockClamps: col(this.clockClamps),
      clockClampEvents: col(this.clockClampEvents),
      pathTimeS: col(this.pathTimeS),
      phase: Array.from(this.phase.subarray(0, n)),
    };
    CPU_SECTIONS.forEach((name, k) => {
      columns[`${name}Ms`] = col(this.sections[k]);
    });
    const gpuSectionsMs: Record<string, readonly (number | null)[]> = {};
    GPU_SECTIONS.forEach((name, k) => {
      gpuSectionsMs[name] = col(this.gpuSections[k]);
    });
    return {
      schema: PERF_SCHEMA,
      meta: this.meta,
      protocol: { warmupS: this.options.warmupS, measureS: this.options.measureS },
      truncated: this.truncated,
      frames: { count: n, columns, gpuSectionsMs },
      messages: {
        count: this.msgCount,
        handlerMs: distribution(this.msgHandlerMs, 0, this.msgCount),
        latencyMs: distribution(this.msgLatencyMs, 0, this.msgLatencyCount),
      },
      longTasks: this.longTasks,
      workerStats: this.workerStats,
      heapSamples: this.heap,
      counters: this.counters(),
      summary: this.summarize(),
    };
  }

  private summarize(): PerfSummary {
    const from = this.measureStartIndex;
    const to = this.measureEndIndex >= 0 ? this.measureEndIndex : this.count;
    const hasWindow = from >= 0 && to > from;
    const a = hasWindow ? from : 0;
    const b = hasWindow ? to : 0;
    const dist = (x: Float64Array) => distribution(x, a, b);
    const effective = new Float64Array(b - a);
    for (let i = a; i < b; i++) {
      const g = this.gpuMs[i];
      effective[i - a] = Number.isFinite(g) ? Math.max(this.cpuTotalMs[i], g) : this.cpuTotalMs[i];
    }
    let missed = 0;
    let withDelta = 0;
    for (let i = a; i < b; i++) {
      const d = this.rafDeltaMs[i];
      if (Number.isFinite(d)) {
        withDelta++;
        if (d > 1.5 * FRAME_60HZ_MS) missed++;
      }
    }
    const durationS = hasWindow ? (this.tMs[b - 1] - this.tMs[a]) / 1000 : 0;
    const cpuSectionMs = Object.fromEntries(CPU_SECTIONS.map((name, k) => [name, dist(this.sections[k])])) as Record<CpuSection, Distribution>;
    const gpuSectionMs = Object.fromEntries(GPU_SECTIONS.map((name, k) => [name, dist(this.gpuSections[k])]));
    const windowStartMs = hasWindow ? this.tMs[a] : 0;
    const windowEndMs = hasWindow ? this.tMs[b - 1] : 0;
    const tasks = this.longTasks.filter((t) => hasWindow && t.startMs >= windowStartMs && t.startMs <= windowEndMs);
    return {
      measuredFrames: b - a,
      measuredDurationS: durationS,
      fps: durationS > 0 ? (b - a - 1) / durationS : null,
      frameMs: dist(this.rafDeltaMs),
      cpuTotalMs: dist(this.cpuTotalMs),
      gpuMs: dist(this.gpuMs),
      effectiveFrameMs: distribution(effective),
      cpuSectionMs,
      gpuSectionMs,
      onmessageMs: dist(this.onmessageMs),
      latencyMs: dist(this.latencyMs),
      latencyMsInWindow: this.latencyInWindow(),
      missedFramesAt60HzRatio: withDelta > 0 ? missed / withDelta : null,
      longTaskCount: tasks.length,
      longTaskMaxMs: tasks.length > 0 ? Math.max(...tasks.map((t) => t.durationMs)) : null,
      clockClampsInWindow: hasWindow ? this.clockClamps[b - 1] - (a > 0 ? this.clockClamps[a - 1] : 0) : null,
      clockGapLossesInWindow: hasWindow ? this.clockGapLosses[b - 1] - (a > 0 ? this.clockGapLosses[a - 1] : 0) : null,
      presentedSimYearsPerS:
        durationS > 0 ? (this.simTimeTdbS[b - 1] - this.simTimeTdbS[a]) / JULIAN_YEAR_S / durationS : null,
    };
  }

  /** Latency of the messages received while the current frame was in phase 1. Zeros when none. */
  private latencyInWindow(): LatencyInWindow {
    const inWindow = new Float64Array(this.msgLatencyCount);
    let n = 0;
    for (let k = 0; k < this.msgLatencyCount; k++) {
      if (this.msgLatencyPhase[k] === 1) inWindow[n++] = this.msgLatencyMs[k];
    }
    const d = distribution(inWindow, 0, n);
    return { count: d.count, p50: d.median ?? 0, p99: d.p99 ?? 0, max: d.max ?? 0 };
  }

  private sampleHeap(): void {
    const t = this.clock();
    if (t - this.lastHeapMs < 1000) return;
    this.lastHeapMs = t;
    const memory = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
    if (memory !== undefined) this.heap.push({ tMs: t, usedBytes: memory.usedJSHeapSize });
  }
}

function toNullable(a: Float64Array, n: number): (number | null)[] {
  const out = new Array<number | null>(n);
  for (let i = 0; i < n; i++) out[i] = Number.isFinite(a[i]) ? a[i] : null;
  return out;
}
