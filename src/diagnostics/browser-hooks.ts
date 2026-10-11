/** Browser-only glue of the PerfProbe: long task observer and the `window.__pandoraPerf` export (I3). */
import type { PerfProbe, PerfReport } from "./perf-probe.ts";

export interface PandoraPerfGlobal {
  readonly schema: string;
  /** True once the measurement window (warm-up + measure) has elapsed. */
  readonly done: boolean;
  /** Full report as an object. */
  getReport(): PerfReport;
  /** Full report as JSON text (what qa saves). */
  toJSON(): string;
}

declare global {
  interface Window {
    __pandoraPerf?: PandoraPerfGlobal;
  }
}

/** Records tasks longer than 50 ms on the main thread (P3). Returns false when unsupported. */
export function observeLongTasks(probe: PerfProbe): boolean {
  if (typeof PerformanceObserver === "undefined" || !PerformanceObserver.supportedEntryTypes.includes("longtask")) {
    return false;
  }
  new PerformanceObserver((list) => {
    for (const e of list.getEntries()) probe.onLongTask(e.startTime, e.duration);
  }).observe({ type: "longtask", buffered: true });
  return true;
}

export function installPerfGlobal(probe: PerfProbe, schema: string): void {
  window.__pandoraPerf = {
    schema,
    get done() {
      return probe.done;
    },
    getReport: () => probe.report(),
    toJSON: () => JSON.stringify(probe.report()),
  };
}
