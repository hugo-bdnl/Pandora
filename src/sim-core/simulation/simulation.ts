/**
 * `Simulation` facade, API I2 (spec 001 8.2). Pure: no DOM, no Worker, no clock, no randomness.
 *
 * Units: SI, float64, time in s TDB since J2000 (ADR-0003). Body order = `SceneDescription.bodies`.
 *
 * Strategies for the test particles (ADR-0008):
 * - A: particles are extra entries of the global `Ias15Integrator` (reference for tests; the massive
 *   trajectories then depend on the particles through the step control);
 * - B: one `ParticleShard` fed with the polynomial of every accepted massive step;
 * - C: the same particles split into `k` shards, run in sequence here (the simulation Worker runs
 *   them in parallel Workers with the same `ParticleShard` class; results are bit-identical).
 */
import type { ParticleMode, SceneDescription, SimulationOptions } from "../../contracts/index.ts";
import { DEFAULT_EPS, particleFloatOffset, stateFrameFloatCount } from "../../contracts/index.ts";
import { validateSceneDescription } from "../ephemeris/scene-validation.ts";
import { Ias15Integrator } from "../integrators/ias15.ts";
import { TestParticlePropagator } from "../particles/test-particle-propagator.ts";
import { packStateFrame } from "./pack-state-frame.ts";

export { SceneInvalidError } from "../ephemeris/scene-validation.ts";

/** Kept for API stability of the L1 signature; no longer thrown by `Simulation.create`. */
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

/**
 * Implementation of `Simulation` with a few extra read-only counters for the Worker and the benches.
 * Single-threaded and synchronous; in-place updates happen inside the integrators (documented there).
 */
export class SimulationCore implements Simulation {
  readonly bodyIds: readonly string[];
  readonly particleCount: number;
  readonly options: ResolvedSimulationOptions;
  readonly epochTdbS: number;

  private readonly integrator: Ias15Integrator;
  private readonly propagator: TestParticlePropagator | null;
  private readonly massiveCount: number;
  private readonly posScratch: Float64Array;
  private readonly velScratch: Float64Array;

  constructor(scene: SceneDescription, options: SimulationOptions) {
    this.options = resolveSimulationOptions(options);
    const valid = validateSceneDescription(scene);
    const n = valid.bodies.length;
    const p = valid.particles.count;
    this.massiveCount = n;
    this.particleCount = p;
    this.epochTdbS = valid.epochTdbS;
    this.bodyIds = valid.bodies.map((b) => b.id);
    const inIntegrator = this.options.mode === "A" ? p : 0;
    const pos = new Float64Array(3 * (n + inIntegrator));
    const vel = new Float64Array(3 * (n + inIntegrator));
    const gm = new Float64Array(n);
    valid.bodies.forEach((b, i) => {
      gm[i] = b.gmM3PerS2;
      pos.set(b.positionM, 3 * i);
      vel.set(b.velocityMPerS, 3 * i);
    });
    const particlePos = Float64Array.from(valid.particles.positionM);
    const particleVel = Float64Array.from(valid.particles.velocityMPerS);
    this.integrator = new Ias15Integrator({ eps: this.options.eps, pn: this.options.pn });
    if (this.options.mode === "A") {
      pos.set(particlePos, 3 * n);
      vel.set(particleVel, 3 * n);
      this.propagator = null;
    } else {
      this.propagator = new TestParticlePropagator({
        massiveCount: n,
        gmM3PerS2: gm,
        primaryIndex: valid.primaryIndex,
        eps: this.options.eps,
        pn: this.options.pn,
        shardCount: this.options.k,
      });
      this.propagator.load(particlePos, particleVel);
    }
    this.integrator.reset({
      tTdbS: valid.epochTdbS,
      positionM: pos,
      velocityMPerS: vel,
      gmM3PerS2: gm,
      primaryIndex: valid.primaryIndex,
      testParticleCount: inIntegrator,
    });
    this.posScratch = new Float64Array(3 * (n + inIntegrator));
    this.velScratch = new Float64Array(3 * (n + inIntegrator));
  }

  get tTdbS(): number {
    return this.integrator.timeTdbS;
  }

  get stepCount(): number {
    return this.integrator.acceptedStepCount;
  }

  get iterationCount(): number {
    return this.integrator.iterationCount;
  }

  get forceEvalCount(): number {
    return this.integrator.forceEvalCount;
  }

  /** Single-particle force evaluations of modes B and C (mode A: inside `forceEvalCount`). */
  get particleForceEvalCount(): number {
    return this.propagator?.forceEvalCount ?? 0;
  }

  /** Accepted particle sub-steps of modes B and C. */
  get particleStepCount(): number {
    return this.propagator?.stepCount ?? 0;
  }

  advanceTo(tTargetTdbS: number): void {
    if (!Number.isFinite(tTargetTdbS)) throw new RangeError(`target time must be finite, got ${tTargetTdbS}`);
    const propagator = this.propagator;
    while (this.integrator.timeTdbS < tTargetTdbS) {
      this.integrator.step();
      if (propagator !== null) propagator.advanceMassiveStep(this.integrator.livePolynomial());
    }
  }

  frame(tTdbS?: number): SimulationFrame {
    const n = this.massiveCount;
    const p = this.particleCount;
    if (tTdbS === undefined || this.integrator.acceptedStepCount === 0) {
      if (tTdbS !== undefined && tTdbS !== this.epochTdbS) throw new RangeError("no accepted step yet: only the epoch can be sampled");
      const s = this.integrator.state();
      const massivePositionM = s.positionM.slice(0, 3 * n);
      const massiveVelocityMPerS = s.velocityMPerS.slice(0, 3 * n);
      if (this.propagator === null) {
        return {
          tTdbS: s.tTdbS,
          massivePositionM,
          massiveVelocityMPerS,
          particlePositionM: s.positionM.slice(3 * n),
          particleVelocityMPerS: s.velocityMPerS.slice(3 * n),
        };
      }
      const particlePositionM = new Float64Array(3 * p);
      const particleVelocityMPerS = new Float64Array(3 * p);
      this.propagator.positionInto(particlePositionM, 0);
      this.propagator.velocityInto(particleVelocityMPerS, 0);
      return { tTdbS: s.tTdbS, massivePositionM, massiveVelocityMPerS, particlePositionM, particleVelocityMPerS };
    }
    const dense = this.integrator.denseOutput(tTdbS);
    const massivePositionM = dense.positionM.slice(0, 3 * n);
    const massiveVelocityMPerS = dense.velocityMPerS.slice(0, 3 * n);
    if (this.propagator === null) {
      return {
        tTdbS,
        massivePositionM,
        massiveVelocityMPerS,
        particlePositionM: dense.positionM.slice(3 * n),
        particleVelocityMPerS: dense.velocityMPerS.slice(3 * n),
      };
    }
    const particlePositionM = new Float64Array(3 * p);
    const particleVelocityMPerS = new Float64Array(3 * p);
    this.propagator.sampleInto(tTdbS, particlePositionM, 0, particleVelocityMPerS);
    return { tTdbS, massivePositionM, massiveVelocityMPerS, particlePositionM, particleVelocityMPerS };
  }

  frameInto(tTdbS: number, out: Float64Array): void {
    const n = this.massiveCount;
    const p = this.particleCount;
    if (out.length < stateFrameFloatCount(n, p)) throw new RangeError("out array too short");
    if (this.integrator.acceptedStepCount === 0) {
      if (tTdbS !== this.epochTdbS) throw new RangeError("no accepted step yet: only the epoch can be sampled");
      const s = this.integrator.state();
      if (this.propagator === null) {
        packStateFrame(s.positionM, s.velocityMPerS, n, p, out);
      } else {
        packStateFrame(s.positionM, s.velocityMPerS, n, 0, out);
        this.propagator.positionInto(out, particleFloatOffset(n, 0));
      }
      return;
    }
    this.integrator.denseOutputInto(tTdbS, this.posScratch, this.velScratch);
    if (this.propagator === null) {
      packStateFrame(this.posScratch, this.velScratch, n, p, out);
    } else {
      packStateFrame(this.posScratch, this.velScratch, n, 0, out);
      this.propagator.sampleInto(tTdbS, out, particleFloatOffset(n, 0));
    }
  }
}

export const Simulation = {
  /**
   * Builds a simulation from `scene` at `scene.epochTdbS`. Validates `options` (RangeError) and the scene
   * (SceneInvalidError). `options.mode` selects the particle strategy of ADR-0008.
   */
  create(scene: SceneDescription, options: SimulationOptions): Simulation {
    return new SimulationCore(scene, options);
  },
} as const;
