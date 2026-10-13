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
  /**
   * Mean accepted test-particle sub-steps per simulated Julian year and per test particle over the window (modes B and C;
   * CA-17 alert outside [10, 16] on `r1`). Informative: never changes a result (ADR-0009 rule 9). Optional for older producers.
   */
  readonly particleSubstepsPerSimYear?: number;
  /** Mean single-particle force evaluations per accepted sub-step over the window (CA-17 alert above 30). */
  readonly particleForceEvalsPerSubstep?: number;
  /** Polynomials held in the massive ring of the simulation Worker at the end of the window. */
  readonly ringLength?: number;
  /** t_M - t_V at the end of the window, s: how far the massive integrator is ahead of the validated time. */
  readonly validatedLagS?: number;
  /**
   * Cumulative count since start of frames that were due but whose particle block was not validated yet (a frame waited
   * for a block, modes B and C; ADR-0009 rule 4). Informative: 0 after start-up at constant warp.
   */
  readonly framesDelayedByBlocks?: number;
  /** Send time, ms: `performance.timeOrigin + performance.now()` in the Worker. */
  readonly sentAtMs: number;
}
