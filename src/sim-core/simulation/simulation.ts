/**
 * `Simulation` facade, API I2 (spec 001 8.2). Pure: no DOM, no Worker, no clock, no randomness.
 *
 * Units: SI, float64, time in s TDB since J2000 (ADR-0003). Body order = `SceneDescription.bodies`.
 *
 * Strategies for the test particles (ADR-0008, amended by ADR-0009 / D21):
 * - A: particles are extra entries of the global `Ias15Integrator` (reference of the D4 tests only; the massive
 *   trajectories then depend on the particles through the step control);
 * - B: the massive integrator runs ahead and alone (`MassiveTrack`: ring of polynomials); the particles, in one
 *   `ParticleShard`, are propagated block by block (blocks of dt_max = 32 d, dyadic sub-steps, step decoupled from
 *   the massive one);
 * - C: the same particles split into `k` shards, run in sequence here (the simulation Worker runs them in parallel
 *   Workers with the same `ParticleShard` class; results are bit-identical). B == C(k = 1) by construction.
 *
 * Time in B and C: the particles are validated (and the massive bodies available) up to t_V, the end of the last
 * whole block run (`validatedTimeTdbS`); the massive integrator is ahead of it by at most one step.
 * `advanceTo(t)` runs whole blocks until t_V >= t and sets `tTdbS` to `t` (the largest target so far): the state
 * at `tTdbS` is served by dense output, `frame()` and `frame(t)` are valid for any t in the last block, and
 * a hard synchronisation at or after the start of that block lands exactly on its instant. Nothing computed
 * depends on the targets except through the first block end at or after the last one (CA-15).
 */
import type { ParticleMode, SceneDescription, SimulationOptions } from "../../contracts/index.ts";
import { DEFAULT_EPS, particleFloatOffset, stateFrameFloatCount } from "../../contracts/index.ts";
import { validateSceneDescription } from "../ephemeris/scene-validation.ts";
import { Ias15Integrator } from "../integrators/ias15.ts";
import type { IntegratorSnapshot } from "../integrators/integrator.ts";
import { PARTICLE_DT_MAX_S } from "../constants/constants.ts";
import { TestParticlePropagator } from "../particles/test-particle-propagator.ts";
import type { PropagatorState } from "../particles/test-particle-propagator.ts";
import { MassiveTrack } from "./massive-track.ts";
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
  /**
   * Current time, s TDB (>= last `advanceTo` target): the integration time of the global integrator in mode A (it
   * overshoots the target by less than a step); in modes B and C the largest `advanceTo` target (or the last hard
   * synchronisation instant), always inside the last block run.
   */
  readonly tTdbS: number;
  /**
   * Current time of the massive integrator, s TDB (test getter): in mode A the time of the global integrator
   * (= `tTdbS`); in modes B and C the end of the last massive step produced, which runs ahead of the validated time.
   */
  readonly massiveTimeTdbS: number;
  /**
   * End of the last validated span, s TDB (test getter): up to there every particle has a state. Modes B and C: end
   * of the last whole block run (t_V of ADR-0009); mode A: the time of the global integrator.
   */
  readonly validatedTimeTdbS: number;
  /** Accepted massive IAS15 steps so far, including the ones produced ahead of t_V in B and C (CA-15 / CA-16). */
  readonly stepCount: number;
  /** Corrector iterations summed over accepted massive steps (CA-16: mean = iterationCount / stepCount). */
  readonly iterationCount: number;
  /** Full acceleration evaluations of the massive system so far. */
  readonly forceEvalCount: number;
  /** Accepted test-particle sub-steps, summed over all shards (modes B and C; 0 in mode A). */
  readonly particleStepCount: number;
  /** Single-particle force evaluations, summed over all shards (modes B and C; 0 in mode A). */
  readonly particleForceEvalCount: number;

  /**
   * Takes adaptive steps (mode A) or whole blocks (modes B and C) until `tTdbS` is >= `tTargetTdbS`; never shortens
   * a step to hit the target, so the step sequence is independent of how calls are sliced (ENF-08, CA-15).
   * Particles are propagated over the same span. No-op if already past the target.
   * Throws RangeError if the target is not finite.
   */
  advanceTo(tTargetTdbS: number): void;

  /**
   * Hard synchronisation, for tests (Node only, no I1 message; spec 001 11.1 A6; ADR-0009 rule 6). Afterwards
   * `tTdbS === tTdbS` argument, the massive step is cut there (like `stepTo`) and so is every sub-step of the
   * particles, the block grid is re-anchored there, and with `resetPredictor` the predictor of every test particle
   * is reset (b = e = 0, "first step"; mode A: of the whole integrator, which is its only one).
   * The target must be at or after the start of the last block run (modes B and C) or after the previous step
   * (mode A); RangeError otherwise.
   */
  hardSync(tTdbS: number, opts: { readonly resetPredictor: boolean }): void;

  /**
   * Snapshot of the state. Without argument: the exact state at the current integration time
   * (what CA-15 hashes). With `tTdbS`: the state sampled from the dense output, valid for the span
   * of the last accepted step only (RangeError otherwise); used by the Worker to produce frames.
   */
  frame(tTdbS?: number): SimulationFrame;

  /**
   * Allocation-free sampling for the Worker: writes the state at `tTdbS` (dense output of the last
   * accepted step or of the last block, no step cut; RangeError outside it) directly in the StateFrame binary layout of
   * `contracts/state-frame.ts` (massive position+velocity interleaved, then particle positions) into
   * `out`, whose length must be >= `stateFrameFloatCount(bodyIds.length, particleCount)`
   * (RangeError otherwise). Must not allocate in steady state (ADR-0007: bufferAllocCount = 0).
   */
  frameInto(tTdbS: number, out: Float64Array): void;
}

/** Checkpoint of the particles at the start of a block (rollback target of a hard synchronisation). */
interface BlockCheckpoint {
  /** Validated time of the particles in the checkpoint, s TDB. */
  readonly tdbS: number;
  /** Index of the block that starts there. */
  readonly blockIndex: number;
  readonly state: PropagatorState;
}

/** Everything specific to modes B and C. */
interface BlockedParts {
  readonly track: MassiveTrack;
  readonly propagator: TestParticlePropagator;
  /** Index of the next block to run: [t_g + m dt_max, t_g + (m + 1) dt_max). */
  blockIndex: number;
  /**
   * Checkpoints, oldest first: the start of the last block, and every earlier one that the massive step containing it
   * (which a hard synchronisation may replace) reaches back to. A cut re-propagates from the latest checkpoint at or
   * before the start of the replaced massive step, so that its result does not depend on how far the run had gone.
   */
  checkpoints: BlockCheckpoint[];
  /** Current time of the API (modes B and C): the largest `advanceTo` target or the last hard synchronisation. */
  currentTdbS: number;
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
  private readonly blocked: BlockedParts | null;
  private readonly massiveCount: number;
  private readonly posScratch: Float64Array;
  private readonly velScratch: Float64Array;
  /** Mode A only: resume state before the last step, for a hard synchronisation inside it. */
  private lastStepSnapshot: IntegratorSnapshot | null = null;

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
    const radius = new Float64Array(n);
    valid.bodies.forEach((b, i) => {
      gm[i] = b.gmM3PerS2;
      radius[i] = b.radiusM;
      pos.set(b.positionM, 3 * i);
      vel.set(b.velocityMPerS, 3 * i);
    });
    const particlePos = Float64Array.from(valid.particles.positionM);
    const particleVel = Float64Array.from(valid.particles.velocityMPerS);
    this.integrator = new Ias15Integrator({ eps: this.options.eps, pn: this.options.pn });
    if (this.options.mode === "A") {
      pos.set(particlePos, 3 * n);
      vel.set(particleVel, 3 * n);
    }
    this.integrator.reset({
      tTdbS: valid.epochTdbS,
      positionM: pos,
      velocityMPerS: vel,
      gmM3PerS2: gm,
      primaryIndex: valid.primaryIndex,
      testParticleCount: inIntegrator,
    });
    if (this.options.mode === "A") {
      this.blocked = null;
    } else {
      const propagator = new TestParticlePropagator({
        massiveCount: n,
        gmM3PerS2: gm,
        primaryIndex: valid.primaryIndex,
        eps: this.options.eps,
        pn: this.options.pn,
        gridOriginTdbS: valid.epochTdbS,
        primaryPositionM: valid.primaryIndex >= 0 ? Float64Array.from(valid.bodies[valid.primaryIndex]!.positionM) : new Float64Array(3),
        dtMaxS: PARTICLE_DT_MAX_S,
        radiusM: radius,
        shardCount: this.options.k,
      });
      propagator.load(particlePos, particleVel);
      this.blocked = {
        track: new MassiveTrack(this.integrator, true),
        propagator,
        blockIndex: 0,
        checkpoints: [{ tdbS: valid.epochTdbS, blockIndex: 0, state: propagator.captureState() }],
        currentTdbS: valid.epochTdbS,
      };
    }
    this.posScratch = new Float64Array(3 * (n + inIntegrator));
    this.velScratch = new Float64Array(3 * (n + inIntegrator));
  }

  get tTdbS(): number {
    return this.blocked === null ? this.integrator.timeTdbS : this.blocked.currentTdbS;
  }

  /** Current time of the massive integrator, s TDB (ahead of `validatedTimeTdbS` in modes B and C). */
  get massiveTimeTdbS(): number {
    return this.integrator.timeTdbS;
  }

  /** End of the last whole block run, s TDB: up to there every particle has a state (t_V of ADR-0009). Modes B and C; mode A: `tTdbS`. */
  get validatedTimeTdbS(): number {
    return this.blocked === null ? this.integrator.timeTdbS : this.blocked.propagator.validatedTimeTdbS;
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
    return this.blocked?.propagator.forceEvalCount ?? 0;
  }

  /** Accepted particle sub-steps of modes B and C, summed over shards (CA-15, CA-17). */
  get particleStepCount(): number {
    return this.blocked?.propagator.stepCount ?? 0;
  }

  /** Longest accepted particle sub-step so far, s (never above dt_max). */
  get particleMaxSubstepS(): number {
    return this.blocked?.propagator.maxSubstepS ?? 0;
  }

  /** Massive polynomials held in the ring (0 in mode A). */
  get ringLength(): number {
    return this.blocked?.track.ring.length ?? 0;
  }

  /** How far the massive integrator is ahead of the validated time, s (t_M - t_V; 0 in mode A). */
  get validatedLagS(): number {
    return this.blocked === null ? 0 : this.integrator.timeTdbS - this.blocked.propagator.validatedTimeTdbS;
  }

  advanceTo(tTargetTdbS: number): void {
    if (!Number.isFinite(tTargetTdbS)) throw new RangeError(`target time must be finite, got ${tTargetTdbS}`);
    const blocked = this.blocked;
    if (blocked === null) {
      while (this.integrator.timeTdbS < tTargetTdbS) {
        this.lastStepSnapshot = this.integrator.snapshot();
        this.integrator.step();
      }
      return;
    }
    while (blocked.propagator.validatedTimeTdbS < tTargetTdbS) this.runNextBlock(blocked);
    if (tTargetTdbS > blocked.currentTdbS) blocked.currentTdbS = tTargetTdbS;
  }

  /** One block: the massive integrator runs ahead until it covers the block end, then the particles propagate through it. */
  private runNextBlock(blocked: BlockedParts): void {
    const { track, propagator } = blocked;
    const m = blocked.blockIndex;
    const blockEndTdbS = propagator.gridOriginTdbS + (m + 1) * propagator.dtMaxS;
    track.advanceToCover(blockEndTdbS, (entry) => propagator.pushPolynomial(entry.poly));
    // Checkpoint = the common state at the start of this block (rollback target of a hard synchronisation, ADR-0009 rule 5).
    blocked.checkpoints.push({ tdbS: propagator.validatedTimeTdbS, blockIndex: m, state: propagator.captureState() });
    propagator.runBlock(m);
    blocked.blockIndex = m + 1;
    this.pruneCheckpoints(blocked);
  }

  /**
   * Keeps the checkpoints a hard synchronisation at or after the start of the last block can need: the latest one at or
   * before the start of the massive step that contains that start (such a step may be replaced), and the later ones.
   * The ring keeps what these checkpoints re-read.
   */
  private pruneCheckpoints(blocked: BlockedParts): void {
    const ring = blocked.track.ring;
    const last = blocked.checkpoints[blocked.checkpoints.length - 1]!;
    let idx = ring.indexAt(last.tdbS);
    if (idx < 0) return;
    // A step ending exactly at the checkpoint is the one a synchronisation at the checkpoint would replace.
    if (idx > 0 && ring.entry(idx).t0TdbS === last.tdbS) idx--;
    const stepStart = ring.entry(idx).t0TdbS;
    let keep = 0;
    for (let k = 0; k < blocked.checkpoints.length; k++) if (blocked.checkpoints[k]!.tdbS <= stepStart) keep = k;
    if (keep > 0) blocked.checkpoints.splice(0, keep);
    ring.dropBefore(blocked.checkpoints[0]!.tdbS);
  }

  hardSync(tTdbS: number, opts: { readonly resetPredictor: boolean }): void {
    if (!Number.isFinite(tTdbS)) throw new RangeError(`hard synchronisation time must be finite, got ${tTdbS}`);
    if (typeof opts?.resetPredictor !== "boolean") throw new TypeError("hardSync: opts.resetPredictor must be a boolean");
    if (this.blocked === null) this.hardSyncGlobal(tTdbS, opts.resetPredictor);
    else this.hardSyncBlocked(this.blocked, tTdbS, opts.resetPredictor);
  }

  private hardSyncGlobal(tTdbS: number, resetPredictor: boolean): void {
    const it = this.integrator;
    if (tTdbS < it.timeTdbS) {
      const snap = this.lastStepSnapshot;
      if (snap === null) throw new RangeError(`cannot synchronise at ${tTdbS}: before the current time ${it.timeTdbS} and no step to undo`);
      it.restore(snap);
      this.lastStepSnapshot = null;
      if (!(tTdbS >= it.timeTdbS)) throw new RangeError(`cannot synchronise at ${tTdbS}: before the start of the last step (${it.timeTdbS})`);
    }
    if (tTdbS > it.timeTdbS) it.stepTo(tTdbS);
    if (resetPredictor) this.resetMassivePredictor();
  }

  /** Predictor of the (single) integrator back to "first step", state unchanged (schema 3: the forces became discontinuous). */
  private resetMassivePredictor(): void {
    const it = this.integrator;
    const st = it.state();
    it.reset({
      tTdbS: st.tTdbS,
      positionM: st.positionM,
      velocityMPerS: st.velocityMPerS,
      gmM3PerS2: st.gmM3PerS2,
      primaryIndex: st.primaryIndex,
      testParticleCount: st.testParticleCount,
      dtTrialS: st.dtNextS,
    });
  }

  private hardSyncBlocked(blocked: BlockedParts, tTdbS: number, resetPredictor: boolean): void {
    const { track, propagator } = blocked;
    const last = blocked.checkpoints[blocked.checkpoints.length - 1]!;
    if (tTdbS < last.tdbS) {
      throw new RangeError(`cannot synchronise at ${tTdbS}: before the start of the last block (${last.tdbS})`);
    }
    // The particles restart from the latest checkpoint at or before the start of the massive step that the cut replaces:
    // their state there was computed with polynomials the cut leaves unchanged (result independent of the history).
    const replacedStart = track.replacedStartTdbS(tTdbS);
    let from = last;
    for (const cp of blocked.checkpoints) if (cp.tdbS <= replacedStart) from = cp;
    // Massive side: the natural step that contains the target is replaced by cut steps.
    track.cutAt(tTdbS, () => undefined, () => undefined);
    // The shards' rings are rebuilt from the track's (they may have dropped what the earlier checkpoint re-reads).
    propagator.clearRing();
    if (track.ring.length > 0) {
      const first = track.ring.indexAt(from.tdbS);
      if (first < 0) throw new RangeError(`the massive ring no longer covers the checkpoint at ${from.tdbS}`);
      for (let k = first; k < track.ring.length; k++) propagator.pushPolynomial(track.ring.entry(k).poly);
    }
    if (propagator.validatedTimeTdbS !== from.tdbS) propagator.restoreState(from.state);
    let m = from.blockIndex;
    while (propagator.gridOriginTdbS + (m + 1) * propagator.dtMaxS < tTdbS - 1e-6) {
      propagator.runBlock(m);
      m++;
    }
    const blockEnd = propagator.gridOriginTdbS + (m + 1) * propagator.dtMaxS;
    if (Math.abs(blockEnd - tTdbS) < 1e-6) propagator.runBlock(m);
    else propagator.propagateTo(tTdbS);
    if (resetPredictor) {
      propagator.resetPredictors();
      this.resetMassivePredictor();
    }
    propagator.reanchor(tTdbS);
    blocked.blockIndex = 0;
    blocked.checkpoints = [{ tdbS: tTdbS, blockIndex: 0, state: propagator.captureState() }];
    track.ring.dropBefore(tTdbS);
    blocked.currentTdbS = tTdbS;
  }

  frame(tTdbS?: number): SimulationFrame {
    const n = this.massiveCount;
    const p = this.particleCount;
    const blocked = this.blocked;
    if (blocked === null) return this.frameGlobal(tTdbS);
    const t = tTdbS ?? blocked.currentTdbS;
    const massive = this.massiveStateAt(blocked, t);
    const particlePositionM = new Float64Array(3 * p);
    const particleVelocityMPerS = new Float64Array(3 * p);
    if (t === blocked.propagator.validatedTimeTdbS) {
      blocked.propagator.positionInto(particlePositionM, 0);
      blocked.propagator.velocityInto(particleVelocityMPerS, 0);
    } else {
      blocked.propagator.sampleInto(t, particlePositionM, 0, particleVelocityMPerS);
    }
    return {
      tTdbS: t,
      massivePositionM: massive.positionM.slice(0, 3 * n),
      massiveVelocityMPerS: massive.velocityMPerS.slice(0, 3 * n),
      particlePositionM,
      particleVelocityMPerS,
    };
  }

  /** Massive state at `t`: the exact integrator state when `t` is its time (hard synchronisation, epoch), else the ring's dense output. */
  private massiveStateAt(blocked: BlockedParts, t: number): { positionM: Float64Array; velocityMPerS: Float64Array } {
    if (t === blocked.track.timeTdbS) {
      const s = this.integrator.state();
      return { positionM: s.positionM, velocityMPerS: s.velocityMPerS };
    }
    const positionM = new Float64Array(3 * this.massiveCount);
    const velocityMPerS = new Float64Array(3 * this.massiveCount);
    blocked.track.stateAtInto(t, positionM, velocityMPerS);
    return { positionM, velocityMPerS };
  }

  private frameGlobal(tTdbS?: number): SimulationFrame {
    const n = this.massiveCount;
    if (tTdbS === undefined || this.integrator.acceptedStepCount === 0) {
      if (tTdbS !== undefined && tTdbS !== this.epochTdbS) throw new RangeError("no accepted step yet: only the epoch can be sampled");
      const s = this.integrator.state();
      return {
        tTdbS: s.tTdbS,
        massivePositionM: s.positionM.slice(0, 3 * n),
        massiveVelocityMPerS: s.velocityMPerS.slice(0, 3 * n),
        particlePositionM: s.positionM.slice(3 * n),
        particleVelocityMPerS: s.velocityMPerS.slice(3 * n),
      };
    }
    const dense = this.integrator.denseOutput(tTdbS);
    return {
      tTdbS,
      massivePositionM: dense.positionM.slice(0, 3 * n),
      massiveVelocityMPerS: dense.velocityMPerS.slice(0, 3 * n),
      particlePositionM: dense.positionM.slice(3 * n),
      particleVelocityMPerS: dense.velocityMPerS.slice(3 * n),
    };
  }

  frameInto(tTdbS: number, out: Float64Array): void {
    const n = this.massiveCount;
    const p = this.particleCount;
    if (out.length < stateFrameFloatCount(n, p)) throw new RangeError("out array too short");
    const blocked = this.blocked;
    if (blocked === null) {
      if (this.integrator.acceptedStepCount === 0) {
        if (tTdbS !== this.epochTdbS) throw new RangeError("no accepted step yet: only the epoch can be sampled");
        const s = this.integrator.state();
        packStateFrame(s.positionM, s.velocityMPerS, n, p, out);
        return;
      }
      this.integrator.denseOutputInto(tTdbS, this.posScratch, this.velScratch);
      packStateFrame(this.posScratch, this.velScratch, n, p, out);
      return;
    }
    if (tTdbS === blocked.track.timeTdbS) {
      const s = this.integrator.state();
      packStateFrame(s.positionM, s.velocityMPerS, n, 0, out);
    } else {
      blocked.track.stateAtInto(tTdbS, this.posScratch, this.velScratch);
      packStateFrame(this.posScratch, this.velScratch, n, 0, out);
    }
    if (tTdbS === blocked.propagator.validatedTimeTdbS) blocked.propagator.positionInto(out, particleFloatOffset(n, 0));
    else blocked.propagator.sampleInto(tTdbS, out, particleFloatOffset(n, 0));
  }
}

export const Simulation = {
  /**
   * Builds a simulation from `scene` at `scene.epochTdbS`. Validates `options` (RangeError) and the scene
   * (SceneInvalidError). `options.mode` selects the particle strategy of ADR-0008 / ADR-0009.
   */
  create(scene: SceneDescription, options: SimulationOptions): Simulation {
    return new SimulationCore(scene, options);
  },
} as const;
