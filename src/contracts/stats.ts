/**
 * Worker statistics (interface I1), sent once per second in the `stats` message and consumed by
 * PerfProbe / qa harness. Unit suffixes in names. No executable code.
 */

/** Role of a simulation Worker. */
export type WorkerRole = "massive" | "particles";

/** Busy ratio of one Worker over the last stats window. */
export interface WorkerBusy {
  /** 0 for the massive-body Worker, 1..k for particle shards (mode C). */
  readonly workerId: number;
  readonly role: WorkerRole;
  /** Fraction of wall-clock time spent computing over the window, 0..1 (CA-23: must stay <= 0.8). */
  readonly busyRatio: number;
}

export interface WorkerStats {
  /** Simulated years (Julian, 365.25 d) produced per real second over the window (CA-33: >= 1.0). */
  readonly simYearsPerS: number;
  /** One entry per Worker. */
  readonly busyRatio: readonly WorkerBusy[];
  /** Mean accepted massive IAS15 steps per simulated Julian year over the window (CA-16: expect 229..358). */
  readonly stepsPerSimYear: number;
  /** Mean IAS15 corrector iterations per massive step over the window. */
  readonly meanIterationsPerStep: number;
  /** Force evaluations per real second, summed over Workers (one evaluation = one full acceleration pass). */
  readonly forceEvalsPerS: number;
  /** Cumulative count of ArrayBuffer allocations by the Worker since start (ADR-0007: 0 after warm-up). */
  readonly bufferAllocCount: number;
  /** Send time, ms: `performance.timeOrigin + performance.now()` in the Worker. */
  readonly sentAtMs: number;
}
