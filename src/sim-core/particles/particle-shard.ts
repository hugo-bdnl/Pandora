/**
 * `ParticleShard`: a contiguous group of test particles propagated separately from the massive bodies, with
 * steps DECOUPLED from the massive step (D21, ADR-0009, docs/physics/masses-tests-pas-decouples.md). Pure
 * sim-core code: no DOM, no Worker, no clock, no randomness; the same class runs in `Simulation` (in process)
 * and in the particle Workers (modes B and C, B being C with one shard).
 *
 * Scheme:
 * - every particle is integrated alone by the single-particle IAS15 (same eps, PRS23 criterion, predictor-
 *   corrector, 12 iterations, compensated summation as `Ias15Integrator`; Rein & Spiegel 2015, Pham et al. 2024),
 *   in the barycentric frame like the massive bodies (schema 2.1);
 * - the massive bodies are read from a `PolynomialRing` of the accepted massive steps: at each Gauss-Radau node
 *   of a particle sub-step, the polynomial that contains the node (schema 2.2). A sub-step may cover several
 *   massive steps and is never cut at their frontiers;
 * - sub-steps are DYADIC BLOCK steps: dt_l = dt_max / 2^l, on a grid anchored at the origin t_g (schema 2.3). The
 *   level is the smallest one with dt_l <= min(PRS23 suggestion, encounter limit, dt_max); the step ends on the
 *   next grid point of that level; a particle rises to a coarser level only at a point of the coarser grid. All
 *   particles of a level share the massive positions at the nodes of a sub-step: one table per (level, start),
 *   computed locally from the ring (ADR-0009 rule 2); the finest levels and shortened steps get a private table;
 * - the generalised encounter limiter (schema 2.5) bounds dt near a massive body (shell test, then
 *   dt <= eta (d - R) / v_rel).
 * Not in scope (spec 001 section 11, A2): intra-step contact test, contact localisation, impacts, rejection of
 * a block on contact.
 *
 * Time: every time inside the shard is RELATIVE to the grid origin t_g (schema 2.2). Block m is
 * [m dt_max, (m + 1) dt_max) relative to t_g. All particles share the same validated time `tCommonRel` (a
 * point of the grid, or a hard-synchronisation instant) at which they all end a step.
 *
 * Independence: a particle's trajectory depends on no other particle, on the number of shards, on the size of
 * the ring or on the cadence at which polynomials are produced (tested).
 *
 * Hot-loop mutation (rule 5): inside `propagateTo` all per-particle arrays are updated in place and the scratch
 * arrays and tables are reused; the only allocations in steady state are the growth of the record buffer.
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { DAY_S, PARTICLE_DT_MAX_S } from "../constants/constants.ts";
import { addSolarPostNewtonianToParticles, computeParticleNewtonAccelerations } from "../forces/force-kernel.ts";
import { kahanAdd, twoProductError } from "../integrators/compensated-sum.ts";
import { IAS15_B_TO_G, IAS15_G_TO_B, IAS15_H, IAS15_H_INV, IAS15_R_INV } from "../integrators/ias15-coefficients.ts";
import { chooseLevel, levelStepS, stepEndRelS } from "./block-grid.ts";
import { ParticleInsideBodyError, computeBodyShells, encounterStepLimitS, osculatingShell, shellsOverlap } from "./encounter-limiter.ts";
import { PolynomialRing, packPolynomial, packedPolynomialLength } from "./polynomial-ring.ts";
import type { RingEntry } from "./polynomial-ring.ts";

export interface ParticleShardConfig {
  /** Number of massive bodies (layout of the massive step polynomials). */
  readonly massiveCount: number;
  /** GM of the massive bodies, m^3/s^2, length `massiveCount`. Copied. */
  readonly gmM3PerS2: Float64Array;
  /** Index of the primary carrying the 1PN term (and the centre of the shells), or -1. */
  readonly primaryIndex: number;
  /** IAS15 epsilon, finite and > 0. */
  readonly eps: number;
  /** Solar 1PN term. */
  readonly pn: boolean;
  /** Origin t_g of the block grid, s TDB: the scenario epoch (or the last hard-synchronisation instant). */
  readonly gridOriginTdbS: number;
  /** Block length and cap of the particle step, s. Default `PARTICLE_DT_MAX_S` (32 d). Carried by the resume state. */
  readonly dtMaxS?: number;
  /** Position of the primary at the grid origin, m (barycentric frame), for the heliocentric distance of the first trial step. Default: the origin. */
  readonly primaryPositionM?: Float64Array;
  /** Dense-output record sets kept (one per propagated block, newest last). Default 1; 3 in the engine (blocks being sampled + block in flight). */
  readonly recordSets?: number;
  /** Trial first step, s, for every particle. Default: 0.05 / n_local with n_local = sqrt(GM_primary / r^3) (see `load`). */
  readonly dtTrialS?: number;
  /** Radii of the massive bodies, m, for the encounter limiter. Default zeros. */
  readonly radiusM?: Float64Array;
  /** Encounter limiter on or off. Default true; false only in tests and diagnostics. */
  readonly encounterLimiter?: boolean;
  /** Keep every polynomial of the ring instead of dropping the ones no longer needed. Default false; tests only (ring-size independence). */
  readonly retainRing?: boolean;
  /** Deepest level whose node table is shared by all particles (cache). Default 6 (0.5 d for 32 d). */
  readonly sharedLevelMax?: number;
}

/** Resume state of a shard (structured-cloneable; all arrays are private copies). Everything carried from one step to the next. */
export interface ParticleShardState {
  readonly version: 1;
  readonly gridOriginTdbS: number;
  readonly tCommonRelS: number;
  /** Carried: the cap and the numerical parameters are part of the resume state (D21 review reserve). */
  readonly dtMaxS: number;
  readonly eps: number;
  readonly pn: boolean;
  readonly massiveCount: number;
  readonly particleCount: number;
  readonly x: Float64Array;
  readonly v: Float64Array;
  readonly csx: Float64Array;
  readonly csv: Float64Array;
  readonly bPrev: Float64Array;
  readonly bePrev: Float64Array;
  readonly dtSuggested: Float64Array;
  readonly dtPrev: Float64Array;
  readonly isFirst: Uint8Array;
  readonly stepCount: number;
  readonly iterationCount: number;
  readonly forceEvalCount: number;
  readonly rejectionCount: number;
  readonly maxSubstepS: number;
  readonly tableBuildCount: number;
}

/** One accepted sub-step, for diagnostics and tests (`ParticleShard.substeps`). */
export interface SubstepInfo {
  readonly t0RelS: number;
  readonly dtS: number;
  readonly x0: readonly number[];
  readonly v0: readonly number[];
}

/** Dense-output records of one propagated span (one block in the engine); never fed back into the physics. */
class RecordSet {
  records = new Float64Array(RECORD_STRIDE * 1024);
  used = 0;
  first = new Int32Array(0);
  count = new Int32Array(0);
  startRel = 0;
  endRel = 0;
  constructor(particleCount: number) {
    this.first = new Int32Array(particleCount);
    this.count = new Int32Array(particleCount);
  }
}

/** Massive-body state at the 8 nodes of one particle sub-step (read-only for the particle code). */
class NodeTable {
  readonly pos: Float64Array[] = [];
  readonly vel: Float64Array[] = [];
  constructor(massiveCount: number) {
    for (let n = 0; n < 8; n++) {
      this.pos.push(new Float64Array(3 * massiveCount));
      this.vel.push(new Float64Array(3 * massiveCount));
    }
  }
}

const MAX_ITERATIONS = 12;
const CONVERGENCE_THRESHOLD = 1e-16;
const STEP_SAFETY_FACTOR = 0.25;
const MAX_PREDICTION_RATIO = 20;
const MAX_REJECTIONS_PER_STEP = 200;
const FACTORIAL_7 = 5040;
const DEFAULT_DT_TRIAL_S = 0.01 * DAY_S;
/** Initial trial step as a fraction of 1 / n_local (the natural PRS23 step of a circular orbit is 0.175 / n, schema section 1). */
const TRIAL_STEP_OVER_INVERSE_MEAN_MOTION = 0.05;
const FINITE_ERROR = "ParticleShard: non-finite value (particle on a massive body or invalid state)";
/** Floats of one sub-step record: t0, dt, x0 (3), v0 (3), a0 (3), b (21). */
const RECORD_STRIDE = 32;
/** Slack on the validated time for sampling at its end, s. */
const SAMPLE_SLACK_S = 1e-6;

export class ParticleShard {
  readonly massiveCount: number;
  readonly ring: PolynomialRing;
  particleCount = 0;
  /** Accepted particle sub-steps since `load`. */
  stepCount = 0;
  /** Corrector iterations summed over accepted sub-steps. */
  iterationCount = 0;
  /** Single-particle force evaluations (one evaluation = one particle, all massive bodies). */
  forceEvalCount = 0;
  rejectionCount = 0;
  /** Longest accepted sub-step, s (never above `dtMaxS`). */
  maxSubstepS = 0;
  /** Node tables built (shared and private). */
  tableBuildCount = 0;

  private gm: Float64Array;
  private radius: Float64Array;
  private primaryIndex: number;
  private pn: boolean;
  private eps: number;
  private prsFactor: number;
  private dtMax: number;
  private tg: number;
  private tCommonRel = 0;
  private readonly dtTrialS: number | null;
  private readonly limiter: boolean;
  private readonly retainRing: boolean;
  private readonly sharedLevelMax: number;

  private x = new Float64Array(0);
  private v = new Float64Array(0);
  private csx = new Float64Array(0);
  private csv = new Float64Array(0);
  /** Final b of the last accepted sub-step (21 per particle, [3 k + c]). */
  private bPrev = new Float64Array(0);
  private bePrev = new Float64Array(0);
  /** PRS23 suggestion for the next sub-step (already bounded by 4 x the planned length and by dt_max). */
  private dtSuggested = new Float64Array(0);
  private dtPrev = new Float64Array(0);
  private isFirst = new Uint8Array(0);

  // Records of the sub-steps of the last `recordSetsMax` propagated spans (visual dense output only), oldest first.
  private sets: RecordSet[] = [];
  private spare: RecordSet[] = [];
  private cur: RecordSet | null = null;
  /** Block (span) being propagated by `beginBlock` / `advanceBlock`: end time and index of the next particle to propagate. */
  private span: { readonly tEnd: number; next: number } | null = null;
  private readonly recordSetsMax: number;
  private readonly primaryPositionM: Float64Array;

  // Shared node tables, valid for one block of one `propagateTo` (stamp = epoch, block = index of the block the table was built for).
  private readonly sharedTables: Array<NodeTable | undefined>;
  private readonly sharedStamp: Int32Array;
  private readonly sharedBlock: Int32Array;
  private epoch = 0;
  private readonly scratchTable: NodeTable;

  private readonly sX = new Float64Array(3);
  private readonly sV = new Float64Array(3);
  private readonly sA0 = new Float64Array(3);
  private readonly sAcc = new Float64Array(3);
  private readonly sXn = new Float64Array(3);
  private readonly sVn = new Float64Array(3);
  private readonly sB = new Float64Array(21);
  private readonly sE = new Float64Array(21);
  private readonly sG = new Float64Array(21);
  private readonly sShell = new Float64Array(2);
  private readonly sPos = new Float64Array(3);
  private readonly sVel = new Float64Array(3);
  private readonly sPrimaryPos = new Float64Array(3);
  private readonly sPrimaryVel = new Float64Array(3);
  private proposedDt = 0;
  private predicted = false;
  /** False while propagating backwards: no dense-output records (visual only). */
  private recording = true;

  constructor(config: ParticleShardConfig) {
    if (!Number.isInteger(config.massiveCount) || config.massiveCount < 0) throw new RangeError("massiveCount must be an integer >= 0");
    if (config.gmM3PerS2.length !== config.massiveCount) throw new RangeError("gmM3PerS2 length must equal massiveCount");
    if (!Number.isInteger(config.primaryIndex) || config.primaryIndex < -1 || config.primaryIndex >= config.massiveCount) {
      throw new RangeError("primaryIndex must be -1 or a valid massive index");
    }
    if (!(Number.isFinite(config.eps) && config.eps > 0)) throw new RangeError(`eps must be finite and > 0, got ${config.eps}`);
    if (!Number.isFinite(config.gridOriginTdbS)) throw new RangeError("gridOriginTdbS must be finite");
    const dtMax = config.dtMaxS ?? PARTICLE_DT_MAX_S;
    if (!(Number.isFinite(dtMax) && dtMax > 0)) throw new RangeError(`dtMaxS must be finite and > 0, got ${dtMax}`);
    if (config.dtTrialS !== undefined && !(Number.isFinite(config.dtTrialS) && config.dtTrialS > 0)) throw new RangeError("dtTrialS must be finite and > 0");
    if (config.radiusM !== undefined && config.radiusM.length !== config.massiveCount) throw new RangeError("radiusM length must equal massiveCount");
    const shared = config.sharedLevelMax ?? 6;
    if (!Number.isInteger(shared) || shared < 0 || shared > 12) throw new RangeError("sharedLevelMax must be an integer in [0, 12]");
    this.massiveCount = config.massiveCount;
    this.gm = config.gmM3PerS2.slice();
    this.radius = config.radiusM !== undefined ? config.radiusM.slice() : new Float64Array(config.massiveCount);
    this.primaryIndex = config.primaryIndex;
    this.pn = config.pn;
    this.eps = config.eps;
    this.prsFactor = Math.pow(FACTORIAL_7 * config.eps, 1 / 7);
    this.dtMax = dtMax;
    this.tg = config.gridOriginTdbS;
    this.dtTrialS = config.dtTrialS ?? null;
    this.limiter = config.encounterLimiter ?? true;
    this.retainRing = config.retainRing ?? false;
    this.sharedLevelMax = shared;
    const sets = config.recordSets ?? 1;
    if (!Number.isInteger(sets) || sets < 1) throw new RangeError("recordSets must be an integer >= 1");
    this.recordSetsMax = sets;
    if (config.primaryPositionM !== undefined && config.primaryPositionM.length !== 3) throw new RangeError("primaryPositionM must have 3 components");
    this.primaryPositionM = config.primaryPositionM !== undefined ? config.primaryPositionM.slice() : new Float64Array(3);
    this.ring = new PolynomialRing(config.massiveCount);
    this.sharedTables = new Array<NodeTable | undefined>(2 << shared).fill(undefined);
    this.sharedStamp = new Int32Array(2 << shared);
    this.sharedBlock = new Int32Array(2 << shared);
    this.scratchTable = new NodeTable(config.massiveCount);
  }

  /** Block length and cap of the particle step, s. */
  get dtMaxS(): number {
    return this.dtMax;
  }

  /** Origin t_g of the block grid, s TDB. */
  get gridOriginTdbS(): number {
    return this.tg;
  }

  /** Instant at which every particle has a state (end of the last propagated block), s TDB. */
  get validatedTimeTdbS(): number {
    return this.tg + this.tCommonRel;
  }

  /** Validated time relative to the grid origin, s. */
  get validatedTimeRelS(): number {
    return this.tCommonRel;
  }

  /**
   * Loads (replaces) the particles at the grid origin. Arrays are copied; interleaved [x0,y0,z0,x1,...], m and m/s.
   * The first trial step of each particle is `dtTrialS` if given, else 0.05 / n_local (n_local from the HELIOCENTRIC
   * distance, i.e. to `primaryPositionM`, and GM of the primary), a deliberate departure from the fixed 0.01 d of modele-dynamique.md that saves
   * the seven sub-steps of the x4 growth ramp (2 s of an `r1` year otherwise); PRS23 rejects and shrinks if it is too long.
   */
  load(positionM: Float64Array, velocityMPerS: Float64Array): void {
    this.assertIdle();
    if (positionM.length % 3 !== 0 || velocityMPerS.length !== positionM.length) {
      throw new RangeError("positionM and velocityMPerS must have the same length, a multiple of 3");
    }
    for (let i = 0; i < positionM.length; i++) {
      if (!Number.isFinite(positionM[i]) || !Number.isFinite(velocityMPerS[i])) throw new RangeError("particle state must be finite");
    }
    const p = positionM.length / 3;
    this.particleCount = p;
    this.x = positionM.slice();
    this.v = velocityMPerS.slice();
    this.csx = new Float64Array(3 * p);
    this.csv = new Float64Array(3 * p);
    this.bPrev = new Float64Array(21 * p);
    this.bePrev = new Float64Array(21 * p);
    this.dtSuggested = new Float64Array(p);
    for (let i = 0; i < p; i++) this.dtSuggested[i] = Math.min(this.initialTrialStep(i), this.dtMax);
    this.dtPrev = new Float64Array(p);
    this.isFirst = new Uint8Array(p).fill(1);
    this.clearRecords();
    this.spare = [];
    this.tCommonRel = 0;
    this.stepCount = 0;
    this.iterationCount = 0;
    this.forceEvalCount = 0;
    this.rejectionCount = 0;
    this.maxSubstepS = 0;
    this.tableBuildCount = 0;
    this.epoch++;
  }

  private initialTrialStep(i: number): number {
    if (this.dtTrialS !== null) return this.dtTrialS;
    if (this.primaryIndex < 0) return DEFAULT_DT_TRIAL_S;
    const o = this.primaryPositionM;
    const r = Math.hypot(this.x[3 * i]! - o[0]!, this.x[3 * i + 1]! - o[1]!, this.x[3 * i + 2]! - o[2]!);
    const mu = this.gm[this.primaryIndex]!;
    if (!(r > 0) || !(mu > 0)) return DEFAULT_DT_TRIAL_S;
    return (TRIAL_STEP_OVER_INVERSE_MEAN_MOTION * Math.sqrt(r * r * r / mu)) || DEFAULT_DT_TRIAL_S;
  }

  /** Copies a massive step polynomial into the ring. Steps must follow each other without gap. */
  pushPolynomial(poly: MassiveStepPolynomial): void {
    this.ring.push(poly);
    this.epoch++;
  }

  /** Same for a packed polynomial (`packPolynomial` layout); the shard takes ownership of `packed`. */
  pushPacked(packed: Float64Array): void {
    this.ring.pushPacked(packed);
    this.epoch++;
  }

  /** Empties the ring (the owner re-feeds it, e.g. after a rollback to an earlier checkpoint). */
  clearRing(): void {
    this.ring.clear();
    this.epoch++;
  }

  /** Removes from the ring the polynomials starting at or after `t0TdbS` (the massive side re-produced its tail). */
  truncateRingFrom(t0TdbS: number): void {
    this.ring.truncateFrom(t0TdbS);
    this.epoch++;
  }

  /** Writes the positions of the particles at the validated time to `out[offsetFloats + 3 i]`. */
  positionInto(out: Float64Array, offsetFloats: number): void {
    this.assertIdle();
    this.checkOutput(out, offsetFloats);
    out.set(this.x, offsetFloats);
  }

  /** Same for velocities. */
  velocityInto(out: Float64Array, offsetFloats: number): void {
    this.assertIdle();
    this.checkOutput(out, offsetFloats);
    out.set(this.v, offsetFloats);
  }

  /**
   * Propagates every particle through block `blockIndex` of the grid (`[m dt_max, (m + 1) dt_max)` from t_g).
   * The shard must be at the start of that block. The ring must cover it.
   */
  runBlock(blockIndex: number): void {
    if (!Number.isInteger(blockIndex) || blockIndex < 0) throw new RangeError("blockIndex must be an integer >= 0");
    const start = blockIndex * this.dtMax;
    if (this.tCommonRel !== start) {
      throw new RangeError(`block ${blockIndex} starts at ${start} s but the shard is at ${this.tCommonRel} s: blocks must be run in order`);
    }
    this.propagateRel((blockIndex + 1) * this.dtMax);
  }

  /**
   * Incremental form of `runBlock` for a Worker that must answer `sampleInto` between slices: `beginBlock(m)`, then
   * `advanceBlock(n)` until it returns true. The particles are independent, so the result is bit-identical to `runBlock`
   * whatever the slicing. While a block is in progress `sampleInto` serves the instants before the block start (and its
   * start itself); every other method throws.
   */
  beginBlock(blockIndex: number): void {
    this.assertIdle();
    if (!Number.isInteger(blockIndex) || blockIndex < 0) throw new RangeError("blockIndex must be an integer >= 0");
    const start = blockIndex * this.dtMax;
    if (this.tCommonRel !== start) {
      throw new RangeError(`block ${blockIndex} starts at ${start} s but the shard is at ${this.tCommonRel} s: blocks must be run in order`);
    }
    this.beginSpan((blockIndex + 1) * this.dtMax);
  }

  /** Propagates the next `maxParticles` particles of the block in progress; true when the block is complete. */
  advanceBlock(maxParticles: number): boolean {
    const span = this.span;
    if (span === null) throw new Error("advanceBlock: no block in progress");
    if (!(maxParticles >= 1)) throw new RangeError("maxParticles must be >= 1");
    const set = this.cur!;
    const stop = Math.min(this.particleCount, span.next + maxParticles);
    for (let i = span.next; i < stop; i++) this.propagateParticle(i, this.tCommonRel, span.tEnd, set);
    span.next = stop;
    if (stop < this.particleCount) return false;
    this.cur = null;
    this.span = null;
    this.tCommonRel = span.tEnd;
    this.sets.push(set);
    while (this.sets.length > this.recordSetsMax) this.spare.push(this.sets.shift()!);
    return true;
  }

  private assertIdle(): void {
    if (this.span !== null) throw new Error("ParticleShard: a block is in progress");
  }

  /**
   * Propagates every particle to the absolute instant `tEndTdbS` (>= validated time), cutting the sub-steps there:
   * a hard synchronisation (schema 2.3, 'Coupe'). The ring must cover it. No-op if already there.
   */
  propagateTo(tEndTdbS: number): void {
    this.assertIdle();
    if (!Number.isFinite(tEndTdbS)) throw new RangeError("target time must be finite");
    const tEnd = tEndTdbS - this.tg;
    if (tEnd < this.tCommonRel) throw new RangeError(`cannot propagate backwards (${tEnd} < ${this.tCommonRel} s from the grid origin)`);
    if (tEnd === this.tCommonRel) return;
    this.propagateRel(tEnd);
  }

  /**
   * Propagates every particle BACKWARDS in time to the absolute instant `tEndTdbS` (<= validated time) with negative
   * sub-steps on the grid extended to the past (CA-12, schema 2.3). The ring must still hold the span (`retainRing`).
   * No dense-output records are kept for backward spans.
   */
  propagateBackTo(tEndTdbS: number): void {
    this.assertIdle();
    if (!Number.isFinite(tEndTdbS)) throw new RangeError("target time must be finite");
    const tEnd = tEndTdbS - this.tg;
    if (tEnd > this.tCommonRel) throw new RangeError(`cannot propagate forwards with propagateBackTo (${tEnd} > ${this.tCommonRel} s)`);
    if (tEnd === this.tCommonRel) return;
    if (this.particleCount > 0 && !(this.ring.startTdbS - this.tg <= tEnd + 1e-3)) {
      throw new RangeError(`the polynomial ring starts at ${this.ring.startTdbS - this.tg} s from the grid origin, the span needs ${tEnd} s`);
    }
    this.epoch++;
    this.recording = false;
    this.clearRecords();
    try {
      for (let i = 0; i < this.particleCount; i++) this.propagateParticleBack(i, this.tCommonRel, tEnd);
    } finally {
      this.recording = true;
    }
    this.tCommonRel = tEnd;
  }

  /** Predictor reset of every particle (b = e = 0, 'first step'): the forces became discontinuous (schema 3). State unchanged. */
  resetPredictors(): void {
    this.assertIdle();
    this.bPrev.fill(0);
    this.bePrev.fill(0);
    this.dtPrev.fill(0);
    this.isFirst.fill(1);
  }

  /**
   * Moves the grid origin to `newOriginTdbS`, which must be the validated time (to 1 ms): the grid is re-anchored
   * at a hard-synchronisation instant (ADR-0009 rule 6). The records of the previous blocks are dropped.
   */
  reanchor(newOriginTdbS: number): void {
    this.assertIdle();
    if (!(Math.abs(newOriginTdbS - this.validatedTimeTdbS) <= 1e-3)) {
      throw new RangeError(`new origin ${newOriginTdbS} is not the validated time ${this.validatedTimeTdbS}`);
    }
    this.tg = newOriginTdbS;
    this.tCommonRel = 0;
    this.clearRecords();
    this.epoch++;
  }

  /**
   * Frees the dense-output records of every propagated span that ends at or before the end of block `blockIndex`
   * (`block-retire`): the frames of those blocks have all been sampled. Blocks are retired in order.
   */
  retireRecordsThrough(blockIndex: number): void {
    const limit = (blockIndex + 1) * this.dtMax + 1e-6;
    while (this.sets.length > 0 && this.sets[0]!.endRel <= limit) this.spare.push(this.sets.shift()!);
  }

  private clearRecords(): void {
    for (const set of this.sets) this.spare.push(set);
    this.sets = [];
    this.cur = null;
  }

  /** Complete resume state (private copies). Restoring it into any shard of the same shape continues bit for bit. */
  captureState(): ParticleShardState {
    this.assertIdle();
    return {
      version: 1,
      gridOriginTdbS: this.tg,
      tCommonRelS: this.tCommonRel,
      dtMaxS: this.dtMax,
      eps: this.eps,
      pn: this.pn,
      massiveCount: this.massiveCount,
      particleCount: this.particleCount,
      x: this.x.slice(),
      v: this.v.slice(),
      csx: this.csx.slice(),
      csv: this.csv.slice(),
      bPrev: this.bPrev.slice(),
      bePrev: this.bePrev.slice(),
      dtSuggested: this.dtSuggested.slice(),
      dtPrev: this.dtPrev.slice(),
      isFirst: this.isFirst.slice(),
      stepCount: this.stepCount,
      iterationCount: this.iterationCount,
      forceEvalCount: this.forceEvalCount,
      rejectionCount: this.rejectionCount,
      maxSubstepS: this.maxSubstepS,
      tableBuildCount: this.tableBuildCount,
    };
  }

  /** Replaces the whole resume state (cap, eps, pn and grid origin included). RangeError if the shape differs. The ring is untouched. */
  restoreState(state: ParticleShardState): void {
    this.assertIdle();
    if (state.version !== 1) throw new TypeError(`unsupported particle shard state version ${String(state.version)}`);
    if (state.massiveCount !== this.massiveCount) throw new RangeError("state massive body count differs");
    const p = state.particleCount;
    if (p !== this.particleCount || state.x.length !== 3 * p || state.bPrev.length !== 21 * p) {
      throw new RangeError("state particle count differs from the shard");
    }
    if (!(Number.isFinite(state.dtMaxS) && state.dtMaxS > 0) || !(Number.isFinite(state.eps) && state.eps > 0)) {
      throw new TypeError("state has an invalid dtMaxS or eps");
    }
    this.tg = state.gridOriginTdbS;
    this.tCommonRel = state.tCommonRelS;
    this.dtMax = state.dtMaxS;
    this.eps = state.eps;
    this.prsFactor = Math.pow(FACTORIAL_7 * state.eps, 1 / 7);
    this.pn = state.pn;
    this.x.set(state.x);
    this.v.set(state.v);
    this.csx.set(state.csx);
    this.csv.set(state.csv);
    this.bPrev.set(state.bPrev);
    this.bePrev.set(state.bePrev);
    this.dtSuggested.set(state.dtSuggested);
    this.dtPrev.set(state.dtPrev);
    this.isFirst.set(state.isFirst);
    this.stepCount = state.stepCount;
    this.iterationCount = state.iterationCount;
    this.forceEvalCount = state.forceEvalCount;
    this.rejectionCount = state.rejectionCount;
    this.maxSubstepS = state.maxSubstepS;
    this.tableBuildCount = state.tableBuildCount;
    this.clearRecords();
    this.epoch++;
  }

  /**
   * Writes the positions of all particles at `tTdbS` to `out[offsetFloats + 3 i]`, from the dense output of the
   * sub-step that covers it in the retained propagated spans (`recordSets` of them; one per block in the engine).
   * An instant at or after the validated time gives the state itself; an instant exactly at the end of a span
   * belongs to the NEXT span (its first sub-step at h = 0, which is the state bit for bit), so the result does not
   * depend on how many blocks the shard has already run. Velocities are written too when `velocityOut` is given.
   * RangeError outside the retained spans.
   */
  sampleInto(tTdbS: number, out: Float64Array, offsetFloats: number, velocityOut?: Float64Array): void {
    this.checkOutput(out, offsetFloats);
    if (velocityOut !== undefined) this.checkOutput(velocityOut, offsetFloats);
    const t = tTdbS - this.tg;
    const oldest = this.sets[0];
    const startRel = oldest === undefined ? this.tCommonRel : oldest.startRel;
    if (!(t >= startRel - SAMPLE_SLACK_S && t <= this.tCommonRel + SAMPLE_SLACK_S)) {
      throw new RangeError(`t=${tTdbS} is outside the retained propagated spans [${this.tg + startRel}, ${this.tg + this.tCommonRel}]`);
    }
    if (t >= this.tCommonRel) {
      // The state at the validated time. While a block is in progress the particles already propagated have moved on:
      // their state at the block start is the first record of the block (x0, v0 of its first sub-step).
      const progress = this.cur;
      for (let i = 0; i < this.particleCount; i++) {
        const moved = progress !== null && progress.count[i]! > 0;
        const src = moved ? progress.records : this.x;
        const sv = moved ? progress.records : this.v;
        const bx = moved ? progress.first[i]! * RECORD_STRIDE + 2 : 3 * i;
        const bv = moved ? progress.first[i]! * RECORD_STRIDE + 5 : 3 * i;
        for (let c = 0; c < 3; c++) {
          out[offsetFloats + 3 * i + c] = src[bx + c]!;
          if (velocityOut !== undefined) velocityOut[offsetFloats + 3 * i + c] = sv[bv + c]!;
        }
      }
      return;
    }
    let set: RecordSet | undefined;
    for (let k = this.sets.length - 1; k >= 0; k--) {
      if (this.sets[k]!.startRel - SAMPLE_SLACK_S <= t) {
        set = this.sets[k];
        break;
      }
    }
    if (set === undefined) throw new RangeError(`t=${tTdbS} is before the retained propagated spans`);
    const rec = set.records;
    for (let i = 0; i < this.particleCount; i++) {
      const count = set.count[i]!;
      if (count === 0) throw new RangeError(`no sub-step recorded for particle ${i}`);
      const first = set.first[i]!;
      let lo = 0;
      let hi = count - 1;
      while (lo < hi) {
        const mid = (lo + hi + 1) >> 1;
        if (rec[(first + mid) * RECORD_STRIDE]! <= t) lo = mid;
        else hi = mid - 1;
      }
      const base = (first + lo) * RECORD_STRIDE;
      const dt = rec[base + 1]!;
      const h = Math.min(1, Math.max(0, (t - rec[base]!) / dt));
      evalRecord(rec, base, dt, h, out, offsetFloats + 3 * i, velocityOut);
    }
  }

  /** Diagnostics: the sub-steps of particle `i` in the newest retained span (allocates). */
  substeps(i: number): SubstepInfo[] {
    if (!(i >= 0 && i < this.particleCount)) throw new RangeError("particle index out of range");
    const out: SubstepInfo[] = [];
    const set = this.sets[this.sets.length - 1];
    if (set === undefined) return out;
    const first = set.first[i]!;
    for (let k = 0; k < set.count[i]!; k++) {
      const base = (first + k) * RECORD_STRIDE;
      out.push({
        t0RelS: set.records[base]!,
        dtS: set.records[base + 1]!,
        x0: Array.from(set.records.subarray(base + 2, base + 5)),
        v0: Array.from(set.records.subarray(base + 5, base + 8)),
      });
    }
    return out;
  }

  /** Diagnostics: positions of massive body `body` at the 8 nodes of the sub-step [tStartRel, tStartRel + dtS] (24 floats). */
  nodePositionsForTest(tStartRelS: number, dtS: number, body: number): Float64Array {
    this.fillTable(this.scratchTable, tStartRelS, dtS);
    const out = new Float64Array(24);
    for (let n = 0; n < 8; n++) out.set(this.scratchTable.pos[n]!.subarray(3 * body, 3 * body + 3), 3 * n);
    return out;
  }

  // ------------------------------------------------------------------ propagation

  private checkOutput(out: Float64Array, offsetFloats: number): void {
    if (offsetFloats < 0 || out.length < offsetFloats + 3 * this.particleCount) throw new RangeError("output array too short");
  }

  private propagateRel(tEnd: number): void {
    this.assertIdle();
    this.beginSpan(tEnd);
    this.advanceBlock(Math.max(1, this.particleCount));
  }

  private beginSpan(tEnd: number): void {
    if (this.particleCount > 0) {
      const ringEnd = this.ring.endTdbS - this.tg;
      if (!(ringEnd >= tEnd - 1e-3)) {
        throw new RangeError(`the polynomial ring ends at ${ringEnd} s from the grid origin, block needs ${tEnd} s`);
      }
    }
    if (!this.retainRing) this.ring.dropBefore(this.tg + this.tCommonRel - 1e-3);
    this.epoch++;
    const set = this.spare.pop() ?? new RecordSet(this.particleCount);
    set.used = 0;
    set.count.fill(0);
    set.startRel = this.tCommonRel;
    set.endRel = tEnd;
    this.cur = set;
    this.span = { tEnd, next: 0 };
  }

  /** Propagates particle `i` from `tStart` to `tEnd` (relative times) with as many sub-steps as its own criterion needs. */
  private propagateParticle(i: number, tStart: number, tEnd: number, set: RecordSet): void {
    const dtMax = this.dtMax;
    let t = tStart;
    let rejections = 0;
    set.first[i] = set.used;
    set.count[i] = 0;
    while (t < tEnd) {
      const dtRenc = this.limiter ? this.encounterLimit(i, t) : Number.POSITIVE_INFINITY;
      const dtVis = Math.min(this.dtSuggested[i]!, dtRenc, dtMax);
      const level = chooseLevel(dtMax, dtVis);
      const dtLevel = levelStepS(dtMax, level);
      const tNatural = stepEndRelS(t, dtLevel);
      const tFin = tNatural < tEnd ? tNatural : tEnd;
      const dt = tFin - t;
      // Planned length: what the step would have been without the cut (schema 2.3, x4 cap on the planned length).
      const dtPlan = tNatural - t;
      let table: NodeTable;
      if (level <= this.sharedLevelMax && tFin === tNatural && dtPlan === dtLevel) table = this.sharedTable(level, t, dtLevel);
      else {
        table = this.scratchTable;
        this.fillTable(table, t, dt);
      }
      if (!this.tryStep(i, dt, dtPlan, table, t)) {
        rejections++;
        this.rejectionCount++;
        if (rejections > MAX_REJECTIONS_PER_STEP) throw new Error("ParticleShard: sub-step rejected too many times");
        this.dtSuggested[i] = this.proposedDt;
        continue;
      }
      set.count[i] = set.count[i]! + 1;
      t = tFin;
    }
  }

  /** Backward counterpart of `propagateParticle` (negative steps, private tables). */
  private propagateParticleBack(i: number, tStart: number, tEnd: number): void {
    const dtMax = this.dtMax;
    let t = tStart;
    let rejections = 0;
    while (t > tEnd) {
      const dtRenc = this.limiter ? this.encounterLimit(i, t) : Number.POSITIVE_INFINITY;
      const dtVis = Math.min(this.dtSuggested[i]!, dtRenc, dtMax);
      const dtLevel = levelStepS(dtMax, chooseLevel(dtMax, dtVis));
      const tNatural = stepEndRelS(t, dtLevel, -1);
      const tFin = tNatural > tEnd ? tNatural : tEnd;
      this.fillTable(this.scratchTable, t, tFin - t);
      if (!this.tryStep(i, tFin - t, tNatural - t, this.scratchTable, t)) {
        rejections++;
        this.rejectionCount++;
        if (rejections > MAX_REJECTIONS_PER_STEP) throw new Error("ParticleShard: sub-step rejected too many times");
        this.dtSuggested[i] = this.proposedDt;
        continue;
      }
      t = tFin;
    }
  }

  /** Table of the massive positions at the nodes of the full step of `level` starting at grid point `tRel`, built once per block. */
  private sharedTable(level: number, tRel: number, dtLevel: number): NodeTable {
    const block = Math.floor(tRel / this.dtMax);
    const k = Math.round((tRel - block * this.dtMax) / dtLevel);
    const index = (1 << level) + k;
    let table = this.sharedTables[index];
    // The slot is per (level, k in block); the block index is part of the validity: a `propagateTo` over several blocks
    // must not read the table of the previous block (same slot, other massive positions).
    if (this.sharedStamp[index] === this.epoch && this.sharedBlock[index] === block && table !== undefined) return table;
    if (table === undefined) {
      table = new NodeTable(this.massiveCount);
      this.sharedTables[index] = table;
    }
    this.fillTable(table, tRel, dtLevel);
    this.sharedStamp[index] = this.epoch;
    this.sharedBlock[index] = block;
    return table;
  }

  /**
   * Fills `table` with the massive state at the 8 nodes of the sub-step [tStartRel, tStartRel + dtS]. Each node
   * reads the polynomial that contains its time (schema 2.2); the node times are computed in times relative to t_g.
   */
  private fillTable(table: NodeTable, tStartRel: number, dtS: number): void {
    this.tableBuildCount++;
    const ring = this.ring;
    const m = 3 * this.massiveCount;
    for (let n = 0; n < 8; n++) {
      const tNode = n === 0 ? tStartRel : tStartRel + IAS15_H[n]! * dtS;
      const entry = ring.entry(ring.indexAtRel(tNode, this.tg));
      const h = ring.hAtRel(tNode, this.tg, entry);
      const poly = entry.poly;
      const dth = poly.dtS * h;
      const b = poly.b;
      const pos = table.pos[n]!;
      for (let i = 0; i < m; i++) {
        const a = poly.accelerationMPerS2[i]!;
        const xs = a / 2 + h * (b[i]! / 6 + h * (b[m + i]! / 12 + h * (b[2 * m + i]! / 20 + h * (b[3 * m + i]! / 30 + h * (b[4 * m + i]! / 42 + h * (b[5 * m + i]! / 56 + h * (b[6 * m + i]! / 72)))))));
        pos[i] = poly.positionM[i]! + dth * (poly.velocityMPerS[i]! + dth * xs);
      }
      if (this.pn && this.primaryIndex >= 0) {
        const vel = table.vel[n]!;
        for (let c = 0; c < 3; c++) {
          const i = 3 * this.primaryIndex + c;
          const a = poly.accelerationMPerS2[i]!;
          const vs = a + h * (b[i]! / 2 + h * (b[m + i]! / 3 + h * (b[2 * m + i]! / 4 + h * (b[3 * m + i]! / 5 + h * (b[4 * m + i]! / 6 + h * (b[5 * m + i]! / 7 + h * (b[6 * m + i]! / 8)))))));
          vel[i] = poly.velocityMPerS[i]! + dth * vs;
        }
      }
    }
  }

  /**
   * Generalised encounter limiter (schema 2.5) at the start of a sub-step of particle `i`: the smallest
   * eta (|d_j| - R_j) / |v_rel,j| over the candidate massive bodies, Infinity if there is none.
   */
  private encounterLimit(i: number, tRel: number): number {
    const primary = this.primaryIndex;
    if (primary < 0) return Number.POSITIVE_INFINITY;
    const ring = this.ring;
    const entry: RingEntry = ring.entry(ring.indexAtRel(tRel, this.tg));
    const h = ring.hAtRel(tRel, this.tg, entry);
    let shells = entry.shells;
    if (shells === null) {
      shells = new Float64Array(3 * this.massiveCount);
      computeBodyShells(entry.poly, this.gm, primary, shells);
      entry.shells = shells;
    }
    const i3 = 3 * i;
    const px = this.x[i3]!;
    const py = this.x[i3 + 1]!;
    const pz = this.x[i3 + 2]!;
    const vx = this.v[i3]!;
    const vy = this.v[i3 + 1]!;
    const vz = this.v[i3 + 2]!;
    evalBodyState(entry.poly, h, primary, this.sPrimaryPos, this.sPrimaryVel);
    osculatingShell(
      this.gm[primary]!,
      px - this.sPrimaryPos[0]!,
      py - this.sPrimaryPos[1]!,
      pz - this.sPrimaryPos[2]!,
      vx - this.sPrimaryVel[0]!,
      vy - this.sPrimaryVel[1]!,
      vz - this.sPrimaryVel[2]!,
      this.sShell,
    );
    const qP = this.sShell[0]!;
    const QP = this.sShell[1]!;
    let limit = Number.POSITIVE_INFINITY;
    for (let j = 0; j < this.massiveCount; j++) {
      if (!shellsOverlap(qP, QP, shells[3 * j]!, shells[3 * j + 1]!, shells[3 * j + 2]!)) continue;
      evalBodyState(entry.poly, h, j, this.sPos, this.sVel);
      const d = Math.hypot(px - this.sPos[0]!, py - this.sPos[1]!, pz - this.sPos[2]!);
      const w = Math.hypot(vx - this.sVel[0]!, vy - this.sVel[1]!, vz - this.sVel[2]!);
      const l = encounterStepLimitS(d, this.radius[j]!, w);
      if (l === 0) throw new ParticleInsideBodyError(i, j, this.tg + tRel);
      if (l < limit) limit = l;
    }
    return limit;
  }

  private pushRecord(tA: number, dt: number): void {
    const set = this.cur!;
    const needed = (set.used + 1) * RECORD_STRIDE;
    if (needed > set.records.length) {
      const grown = new Float64Array(Math.max(needed, 2 * set.records.length));
      grown.set(set.records);
      set.records = grown;
    }
    const base = set.used * RECORD_STRIDE;
    const r = set.records;
    r[base] = tA;
    r[base + 1] = dt;
    for (let c = 0; c < 3; c++) {
      r[base + 2 + c] = this.sX[c]!;
      r[base + 5 + c] = this.sV[c]!;
      r[base + 8 + c] = this.sA0[c]!;
    }
    r.set(this.sB, base + 11);
    set.used++;
  }

  /** Newton (+ 1PN) acceleration of one particle at node `n` of `table`, into `out`. */
  private force(table: NodeTable, n: number, pos: Float64Array, vel: Float64Array, out: Float64Array): void {
    computeParticleNewtonAccelerations(pos, 1, table.pos[n]!, this.gm, this.massiveCount, out);
    if (this.pn) addSolarPostNewtonianToParticles(pos, vel, 1, table.pos[n]!, table.vel[n]!, this.gm, this.primaryIndex, out);
    this.forceEvalCount++;
  }

  /**
   * One attempt of the single-particle IAS15 step of length `dt` starting at relative time `tA`; `dtPlan` is the
   * planned length (>= dt) that bounds the growth of the next suggestion. Returns false (rejected, `proposedDt`
   * set) or true (accepted: state, predictor and record updated). `dt` and `dtPlan` are negative when propagating
   * backwards; step control (PRS23, rejection, growth cap, cap dt_max) works on magnitudes.
   */
  private tryStep(i: number, dt: number, dtPlan: number, table: NodeTable, tA: number): boolean {
    const i3 = 3 * i;
    const i21 = 21 * i;
    const sX = this.sX;
    const sV = this.sV;
    const sA0 = this.sA0;
    const sAcc = this.sAcc;
    const sXn = this.sXn;
    const sVn = this.sVn;
    const b = this.sB;
    const e = this.sE;
    const g = this.sG;
    for (let c = 0; c < 3; c++) {
      sX[c] = this.x[i3 + c]!;
      sV[c] = this.v[i3 + c]!;
    }
    this.force(table, 0, sX, sV, sA0);

    // Initial guess of b: re-expansion of the previous polynomial plus the previous correction.
    const first = this.isFirst[i] === 1;
    const q = first ? Number.POSITIVE_INFINITY : dt / this.dtPrev[i]!;
    if (first || !(q > 0 && q <= MAX_PREDICTION_RATIO)) {
      b.fill(0);
      e.fill(0);
      g.fill(0);
      this.predicted = false;
    } else {
      this.predicted = true;
      const bp = this.bPrev;
      const be = this.bePrev;
      const q2 = q * q;
      const q3 = q2 * q;
      const q4 = q2 * q2;
      const q5 = q4 * q;
      const q6 = q3 * q3;
      const q7 = q6 * q;
      for (let c = 0; c < 3; c++) {
        const p0 = bp[i21 + c]!;
        const p1 = bp[i21 + 3 + c]!;
        const p2 = bp[i21 + 6 + c]!;
        const p3 = bp[i21 + 9 + c]!;
        const p4 = bp[i21 + 12 + c]!;
        const p5 = bp[i21 + 15 + c]!;
        const p6 = bp[i21 + 18 + c]!;
        e[c] = q * (p6 * 7 + p5 * 6 + p4 * 5 + p3 * 4 + p2 * 3 + p1 * 2 + p0);
        e[3 + c] = q2 * (p6 * 21 + p5 * 15 + p4 * 10 + p3 * 6 + p2 * 3 + p1);
        e[6 + c] = q3 * (p6 * 35 + p5 * 20 + p4 * 10 + p3 * 4 + p2);
        e[9 + c] = q4 * (p6 * 35 + p5 * 15 + p4 * 5 + p3);
        e[12 + c] = q5 * (p6 * 21 + p5 * 6 + p4);
        e[15 + c] = q6 * (p6 * 7 + p5);
        e[18 + c] = q7 * p6;
      }
      for (let k = 0; k < 21; k++) b[k] = e[k]! + be[i21 + k]!;
      for (let k = 0; k < 7; k++) {
        for (let c = 0; c < 3; c++) {
          let s = 0;
          for (let j = k; j < 7; j++) s += IAS15_B_TO_G[k * 7 + j]! * b[3 * j + c]!;
          g[3 * k + c] = s;
        }
      }
    }

    let previousError = Number.POSITIVE_INFINITY;
    let iterations = 0;
    for (let iter = 1; iter <= MAX_ITERATIONS; iter++) {
      const error = this.iterate(dt, table, b, g, sX, sV, sA0, sXn, sVn, sAcc);
      iterations = iter;
      if (!Number.isFinite(error)) throw new Error(FINITE_ERROR);
      if (iter >= 2 && error < CONVERGENCE_THRESHOLD) break;
      if (iter >= 3 && error >= previousError) break;
      previousError = error;
    }

    // PRS23 on this particle alone.
    let s2 = 0;
    let s3 = 0;
    let s4 = 0;
    const invDt = 1 / dt;
    const invDt2 = invDt * invDt;
    for (let c = 0; c < 3; c++) {
      const b0 = b[c]!;
      const b1 = b[3 + c]!;
      const b2 = b[6 + c]!;
      const b3 = b[9 + c]!;
      const b4 = b[12 + c]!;
      const b5 = b[15 + c]!;
      const b6 = b[18 + c]!;
      const y2 = sA0[c]! + (b0 + b1 + b2 + b3 + b4 + b5 + b6);
      const y3 = (b0 + 2 * b1 + 3 * b2 + 4 * b3 + 5 * b4 + 6 * b5 + 7 * b6) * invDt;
      const y4 = (2 * b1 + 6 * b2 + 12 * b3 + 20 * b4 + 30 * b5 + 42 * b6) * invDt2;
      s2 += y2 * y2;
      s3 += y3 * y3;
      s4 += y4 * y4;
    }
    let dtNew: number;
    const dtMag = Math.abs(dt);
    const growthCap = Math.abs(dtPlan) / STEP_SAFETY_FACTOR;
    if (s2 > 0 && Number.isFinite(s2)) {
      const tau2 = (2 * s2) / (s3 + Math.sqrt(s2) * Math.sqrt(s4));
      dtNew = Math.min(this.prsFactor * Math.sqrt(tau2), growthCap, this.dtMax);
      if (!(dtNew > 0)) throw new Error(FINITE_ERROR);
    } else {
      dtNew = Math.min(growthCap, this.dtMax);
    }
    // Rejection is judged on the step actually taken; growth is bounded on the planned one (a cut must not shrink the next step).
    if (dtNew < STEP_SAFETY_FACTOR * dtMag) {
      this.proposedDt = dtNew;
      return false;
    }

    // Accept: record the sub-step (before the state moves), then advance with compensated summation.
    if (this.recording) this.pushRecord(tA, dt);
    for (let c = 0; c < 3; c++) {
      const a = sA0[c]!;
      const b0 = b[c]!;
      const b1 = b[3 + c]!;
      const b2 = b[6 + c]!;
      const b3 = b[9 + c]!;
      const b4 = b[12 + c]!;
      const b5 = b[15 + c]!;
      const b6 = b[18 + c]!;
      const vSeries = a + (b0 / 2 + (b1 / 3 + (b2 / 4 + (b3 / 5 + (b4 / 6 + (b5 / 7 + b6 / 8))))));
      const xSeries = a / 2 + (b0 / 6 + (b1 / 12 + (b2 / 20 + (b3 / 30 + (b4 / 42 + (b5 / 56 + b6 / 72))))));
      const j = i3 + c;
      const dtv = dt * sV[c]!;
      kahanAdd(this.x, this.csx, j, dtv);
      kahanAdd(this.x, this.csx, j, dt * (dt * xSeries));
      kahanAdd(this.x, this.csx, j, twoProductError(dt, sV[c]!, dtv) - dt * this.csv[j]!);
      kahanAdd(this.v, this.csv, j, dt * vSeries);
    }
    const bePrev = this.bePrev;
    const bPrev = this.bPrev;
    for (let k = 0; k < 21; k++) {
      bePrev[i21 + k] = this.predicted ? b[k]! - e[k]! : 0;
      bPrev[i21 + k] = b[k]!;
    }
    this.dtPrev[i] = dt;
    this.isFirst[i] = 0;
    this.dtSuggested[i] = dtNew;
    this.stepCount++;
    this.iterationCount += iterations;
    if (dtMag > this.maxSubstepS) this.maxSubstepS = dtMag;
    return true;
  }

  /** One predictor-corrector pass over the 7 nodes; returns max|db_6| / max|a| of this particle. */
  private iterate(
    dt: number,
    table: NodeTable,
    b: Float64Array,
    g: Float64Array,
    x0: Float64Array,
    v0: Float64Array,
    a0: Float64Array,
    xn: Float64Array,
    vn: Float64Array,
    acc: Float64Array,
  ): number {
    let maxDb6 = 0;
    let maxAcc = 0;
    for (let n = 1; n <= 7; n++) {
      const h = IAS15_H[n]!;
      const dth = dt * h;
      for (let c = 0; c < 3; c++) {
        const a = a0[c]!;
        const b0 = b[c]!;
        const b1 = b[3 + c]!;
        const b2 = b[6 + c]!;
        const b3 = b[9 + c]!;
        const b4 = b[12 + c]!;
        const b5 = b[15 + c]!;
        const b6 = b[18 + c]!;
        const vSeries = a + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
        const xSeries = a / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
        vn[c] = v0[c]! + dth * vSeries;
        xn[c] = x0[c]! + dth * (v0[c]! + dth * xSeries);
      }
      this.force(table, n, xn, vn, acc);
      const hInv = IAS15_H_INV[n]!;
      for (let c = 0; c < 3; c++) {
        let t = (acc[c]! - a0[c]!) * hInv;
        for (let m = 1; m < n; m++) t = (t - g[3 * (m - 1) + c]!) * IAS15_R_INV[8 * n + m]!;
        const dg = t - g[3 * (n - 1) + c]!;
        g[3 * (n - 1) + c] = t;
        for (let j = 0; j < n; j++) b[3 * j + c] = b[3 * j + c]! + dg * IAS15_G_TO_B[j * 7 + (n - 1)]!;
        if (n === 7) {
          const adg = Math.abs(dg);
          if (adg > maxDb6) maxDb6 = adg;
          const aa = Math.abs(acc[c]!);
          if (aa > maxAcc) maxAcc = aa;
        }
      }
    }
    // Refresh b = c g from the divided differences of this pass (same reasoning as `Ias15Integrator.refreshB`).
    for (let c = 0; c < 3; c++) {
      for (let j = 0; j < 7; j++) {
        let sum = 0;
        for (let k = j; k < 7; k++) sum += IAS15_G_TO_B[j * 7 + k]! * g[3 * k + c]!;
        b[3 * j + c] = sum;
      }
    }
    return maxAcc > 0 ? maxDb6 / maxAcc : maxDb6;
  }
}

/** Position and velocity of massive body `body` at dimensionless time `h` of a step polynomial, into `pos[0..2]`, `vel[0..2]`. */
function evalBodyState(p: MassiveStepPolynomial, h: number, body: number, pos: Float64Array, vel: Float64Array): void {
  const m = 3 * p.bodyCount;
  const dth = p.dtS * h;
  const b = p.b;
  for (let c = 0; c < 3; c++) {
    const i = 3 * body + c;
    const a0 = p.accelerationMPerS2[i]!;
    const b0 = b[i]!;
    const b1 = b[m + i]!;
    const b2 = b[2 * m + i]!;
    const b3 = b[3 * m + i]!;
    const b4 = b[4 * m + i]!;
    const b5 = b[5 * m + i]!;
    const b6 = b[6 * m + i]!;
    const vs = a0 + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
    const xs = a0 / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
    vel[c] = p.velocityMPerS[i]! + dth * vs;
    pos[c] = p.positionM[i]! + dth * (p.velocityMPerS[i]! + dth * xs);
  }
}

/** Dense output (R&S 2015 eq. 6-7) of the sub-step record at `rec[base...]` at dimensionless time h. */
function evalRecord(rec: Float64Array, base: number, dt: number, h: number, out: Float64Array, outIndex: number, velocityOut: Float64Array | undefined): void {
  const dth = dt * h;
  for (let c = 0; c < 3; c++) {
    const x0 = rec[base + 2 + c]!;
    const v0 = rec[base + 5 + c]!;
    const a = rec[base + 8 + c]!;
    const bb = base + 11;
    const b0 = rec[bb + c]!;
    const b1 = rec[bb + 3 + c]!;
    const b2 = rec[bb + 6 + c]!;
    const b3 = rec[bb + 9 + c]!;
    const b4 = rec[bb + 12 + c]!;
    const b5 = rec[bb + 15 + c]!;
    const b6 = rec[bb + 18 + c]!;
    const xs = a / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
    out[outIndex + c] = x0 + dth * (v0 + dth * xs);
    if (velocityOut !== undefined) {
      const vs = a + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
      velocityOut[outIndex + c] = v0 + dth * vs;
    }
  }
}

// `packPolynomial` / `packedPolynomialLength` are re-exported for the Worker protocol (one definition of the layout).
export { packPolynomial, packedPolynomialLength };
