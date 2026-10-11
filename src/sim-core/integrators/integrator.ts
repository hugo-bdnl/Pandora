/**
 * `Integrator` interface (ADR-0002, ENF-10; I2). `Ias15Integrator` is lot L2; `LeapfrogIntegrator`
 * (fixed step, second integrator of ENF-10) implements the same contract and is the reference for
 * the contract test kit (`integrator-contract.testkit.ts`).
 *
 * Authority: docs/physics/modele-dynamique.md, sections "Interface Integrator", "Application des
 * evenements", "Snapshots et reprise". SI, float64, TDB.
 *
 * Body layout: the first `massiveCount` entries are massive bodies (they exert gravity); the next
 * `testParticleCount` entries are test particles (they receive acceleration and exert none: option A
 * of ADR-0008, no GM = 0 pairs). Vectors are interleaved [x0,y0,z0,x1,...], length 3 x (massive + particles).
 *
 * Immutability: values returned by `state`, `snapshot`, `stepPolynomial`, `denseOutput` are fresh
 * copies. The `...Into` methods write into caller buffers and must not allocate in steady state.
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";

/** Initial or restart state. Arrays are copied by `reset`. Body counts may differ from the previous state. */
export interface IntegratorInitialState {
  /** Time, s TDB since J2000. */
  readonly tTdbS: number;
  /** Positions, m, length 3 x (massiveCount + testParticleCount); massive bodies first. */
  readonly positionM: Float64Array;
  /** Velocities, m/s, same length as positions. */
  readonly velocityMPerS: Float64Array;
  /** GM of the massive bodies only, m^3/s^2, length massiveCount (= gmM3PerS2.length). */
  readonly gmM3PerS2: Float64Array;
  /** Index of the primary carrying the 1PN term, or -1 for none (Sun removed, EF-20). */
  readonly primaryIndex: number;
  /** Test particles propagated inside this integrator (option A). Default 0. */
  readonly testParticleCount?: number;
  /** Trial first step, s. Optional; implementation default otherwise (0.01 d proposed). */
  readonly dtTrialS?: number;
}

/** Observable state after any call. All arrays are copies owned by the caller. */
export interface IntegratorState {
  readonly tTdbS: number;
  readonly massiveCount: number;
  readonly testParticleCount: number;
  readonly positionM: Float64Array;
  readonly velocityMPerS: Float64Array;
  readonly gmM3PerS2: Float64Array;
  readonly primaryIndex: number;
  /** Step size proposed for the next step, s. */
  readonly dtNextS: number;
  /** Accepted steps since the last `reset` (restored by `restore`). */
  readonly stepCount: number;
}

/** What one accepted step did. */
export interface StepResult {
  readonly tStartTdbS: number;
  readonly tEndTdbS: number;
  /** Duration of the accepted step, s. */
  readonly dtS: number;
  /** Corrector iterations used by the accepted step (1 for fixed-step schemes). */
  readonly iterations: number;
  /** Rejected attempts before acceptance. */
  readonly rejections: number;
}

/** Value types allowed in a snapshot: structured-cloneable, no functions, no class instances. */
export type SnapshotValue = number | boolean | string | null | Float64Array;

/**
 * Opaque, structured-clone-able DTO holding the COMPLETE internal state of an integrator:
 * compensated-summation residuals on t, positions and velocities, predicted coefficients b and e
 * (and br, er if used), step size, "first step" flag, counters, body configuration. Restoring it
 * and continuing gives a bit-identical step sequence (EF-08, EF-15). Consumers must not read or
 * edit `payload`; only the integrator that produced it (same `kind` and `version`) interprets it.
 */
export interface IntegratorSnapshot {
  /** Producer identifier, e.g. "ias15" or "leapfrog". */
  readonly kind: string;
  /** Payload format version of that producer. */
  readonly version: number;
  readonly payload: Readonly<Record<string, SnapshotValue>>;
}

export interface Integrator {
  readonly massiveCount: number;
  readonly testParticleCount: number;

  /** Advances one step. The step sequence depends only on state, never on the clock. */
  step(): StepResult;

  /**
   * Advances exactly to `tTdbS` by shortening the last step. Only for event or contact instants,
   * never for the render clock (ENF-08). Throws RangeError if `tTdbS` is not after the current time.
   */
  stepTo(tTdbS: number): StepResult;

  /** Copy of the current state. */
  state(): IntegratorState;

  /**
   * Restarts from `initial` (any body counts): clears predicted coefficients (b = e = 0), marks
   * "first step", keeps `dtTrialS` (or the current dt) as trial. Called after every event.
   */
  reset(initial: IntegratorInitialState): void;

  /** Complete internal state, taken at the end of an accepted step (or right after `reset`). */
  snapshot(): IntegratorSnapshot;

  /**
   * Replaces the whole internal state (including body counts) from a snapshot of the same
   * `kind`/`version`; throws TypeError otherwise. Continuation is bit-identical to the producer.
   */
  restore(snapshot: IntegratorSnapshot): void;

  /**
   * Writes the state at `tTdbS` from the polynomial of the last accepted step into the first
   * 3 x (massive + particles) entries of the outputs, without cutting a step (Rein & Spiegel 2015
   * eq. 6-7). No allocation. Throws RangeError outside [tStart, tEnd] of the last accepted step,
   * or if no step has been taken yet.
   */
  denseOutputInto(tTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): void;

  /** Allocating convenience form of `denseOutputInto`. */
  denseOutput(tTdbS: number): { readonly tTdbS: number; readonly positionM: Float64Array; readonly velocityMPerS: Float64Array };

  /**
   * Polynomial of the last accepted step for the MASSIVE bodies only (feeds test-particle Workers,
   * mode C). Allocates; called once per accepted step at most. Throws if no step was taken.
   */
  stepPolynomial(): MassiveStepPolynomial;
}
