/**
 * `Simulation` facade, API I2 (spec 001 8.2). Signatures are frozen; the implementation arrives with
 * IAS15 and the particle propagators in lot L2. Pure: no DOM, no Worker, no clock, no randomness.
 *
 * Units: SI, float64, time in s TDB since J2000 (ADR-0003). Body order = `SceneDescription.bodies`.
 */
import type { ParticleMode, SceneDescription, SimulationOptions } from "../../contracts/index.ts";
import { DEFAULT_EPS } from "../../contracts/index.ts";

/** Thrown by parts of the API that exist only as signatures until their lot is delivered. */
export class NotImplementedError extends Error {
  constructor(what: string) {
    super(`Not implemented yet: ${what}`);
    this.name = "NotImplementedError";
  }
}

/** Options with every default applied. */
export interface ResolvedSimulationOptions {
  readonly mode: ParticleMode;
  /** Particle shards, integer >= 1; forced to 1 unless mode "C". */
  readonly k: number;
  /** IAS15 epsilon, dimensionless. */
  readonly eps: number;
  readonly pn: boolean;
}

/**
 * Validates options at the boundary and applies defaults (eps = 1e-9, pn = true, k = 1).
 * Throws RangeError on invalid input; never falls back silently.
 */
export function resolveSimulationOptions(options: SimulationOptions): ResolvedSimulationOptions {
  const { mode } = options;
  if (mode !== "A" && mode !== "B" && mode !== "C") {
    throw new RangeError(`mode must be "A", "B" or "C", got ${String(mode)}`);
  }
  const k = options.k ?? 1;
  if (!Number.isInteger(k) || k < 1) throw new RangeError(`k must be an integer >= 1, got ${k}`);
  const eps = options.eps ?? DEFAULT_EPS;
  if (!Number.isFinite(eps) || eps <= 0) throw new RangeError(`eps must be finite and > 0, got ${eps}`);
  return { mode, k: mode === "C" ? k : 1, eps, pn: options.pn ?? true };
}

/**
 * State of the simulation at one instant. All arrays are fresh copies owned by the caller
 * (immutable snapshot at the module boundary). Vectors interleaved [x0,y0,z0,x1,...].
 */
export interface SimulationFrame {
  /** Instant of the state, s TDB. */
  readonly tTdbS: number;
  /** Massive body positions, m, length 3 x bodyIds.length. */
  readonly massivePositionM: Float64Array;
  /** Massive body velocities, m/s. */
  readonly massiveVelocityMPerS: Float64Array;
  /** Particle positions, m, length 3 x particleCount. */
  readonly particlePositionM: Float64Array;
  /** Particle velocities, m/s. */
  readonly particleVelocityMPerS: Float64Array;
}

export interface Simulation {
  /** Ids of the massive bodies in state order. */
  readonly bodyIds: readonly string[];
  readonly particleCount: number;
  /** Current integration time of the massive bodies, s TDB (>= last `advanceTo` target). */
  readonly tTdbS: number;
  /** Accepted massive IAS15 steps so far (CA-15 / CA-16). */
  readonly stepCount: number;
  /** Corrector iterations summed over accepted massive steps (CA-16: mean = iterationCount / stepCount). */
  readonly iterationCount: number;
  /** Full acceleration evaluations of the massive system so far. */
  readonly forceEvalCount: number;

  /**
   * Takes adaptive steps until the integration time is >= `tTargetTdbS`; never shortens a step to hit
   * the target, so the step sequence is independent of how calls are sliced (ENF-08, CA-15).
   * Particles are propagated over the same span. No-op if already past the target.
   * Throws RangeError if the target is not finite.
   */
  advanceTo(tTargetTdbS: number): void;

  /**
   * Snapshot of the state. Without argument: the exact state at the current integration time
   * (what CA-15 hashes). With `tTdbS`: the state sampled from the dense output, valid for the span
   * of the last accepted step only (RangeError otherwise); used by the Worker to produce frames.
   */
  frame(tTdbS?: number): SimulationFrame;

  /**
   * Allocation-free sampling for the Worker: writes the state at `tTdbS` (dense output of the last
   * accepted step, no step cut; RangeError outside it) directly in the StateFrame binary layout of
   * `contracts/state-frame.ts` (massive position+velocity interleaved, then particle positions) into
   * `out`, whose length must be >= `stateFrameFloatCount(bodyIds.length, particleCount)`
   * (RangeError otherwise). Must not allocate in steady state (ADR-0007: bufferAllocCount = 0).
   */
  frameInto(tTdbS: number, out: Float64Array): void;
}

export const Simulation = {
  /**
   * Builds a simulation from `scene` at `scene.epochTdbS`. Validates `options` (RangeError) and,
   * from L2, the scene (SceneInvalidError). `options.mode` selects the particle strategy of ADR-0008.
   */
  create(_scene: SceneDescription, options: SimulationOptions): Simulation {
    resolveSimulationOptions(options);
    throw new NotImplementedError("Simulation.create requires Ias15Integrator (lot L2)");
  },
} as const;
