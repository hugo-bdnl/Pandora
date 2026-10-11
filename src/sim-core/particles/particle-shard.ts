/**
 * `ParticleShard`: a contiguous group of test particles propagated separately from the massive bodies
 * (options B and C of ADR-0008). Pure sim-core code: no DOM, no Worker, no clock, no randomness; the
 * same class runs in the simulation Worker (mode B), in `Simulation` (in-process) and in particle
 * Workers (mode C).
 *
 * Scheme (modele-dynamique.md, "Validite de la propagation separee"): every particle is integrated alone
 * by the single-particle IAS15 (same eps, PRS23 step criterion, predictor-corrector, 12 iterations and
 * compensated summation as `Ias15Integrator`; Rein & Spiegel 2015, Pham et al. 2024). The massive
 * bodies are read from the polynomial of each accepted massive step (the dense output, R&S eq. 6-7):
 * at the Gauss-Radau nodes of the particle's sub-step the positions of all massive bodies and the
 * velocity of the primary (for the solar 1PN term) are evaluated from the polynomial.
 *
 * Alignment (ADR-0008): particle sub-steps never straddle the end of a massive step; the last sub-step
 * of a massive step ends exactly there (it is shortened, like `stepTo`). The particle step size is
 * suggested by PRS23 on its own trajectory only.
 *
 * Independence: a particle's trajectory depends on no other particle, so the result is bit-identical
 * for any partition into shards (D5 of ADR-0008) and any shard count k.
 *
 * Collisions with massive bodies are not detected (out of scope of spec 001, Q4): the interface for the
 * "earliest contact" protocol (reject the massive step, re-propagate) is a later lot.
 *
 * Hot-loop mutation (rule 5): inside `advanceMassiveStep` all arrays are updated in place and the
 * scratch arrays are reused; no allocation in steady state except for particles that need several
 * sub-steps in one massive step (their sub-step records are kept in a map until the next massive step).
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { DAY_S } from "../constants/constants.ts";
import { addSolarPostNewtonianToParticles, computeParticleNewtonAccelerations } from "../forces/force-kernel.ts";
import { kahanAdd, twoProductError } from "../integrators/compensated-sum.ts";
import { IAS15_B_TO_G, IAS15_G_TO_B, IAS15_H, IAS15_H_INV, IAS15_R_INV } from "../integrators/ias15-coefficients.ts";

export interface ParticleShardConfig {
  /** Number of massive bodies (layout of the massive step polynomials). */
  readonly massiveCount: number;
  /** GM of the massive bodies, m^3/s^2, length `massiveCount`. Copied. */
  readonly gmM3PerS2: Float64Array;
  /** Index of the primary carrying the 1PN term, or -1. */
  readonly primaryIndex: number;
  /** IAS15 epsilon, finite and > 0. */
  readonly eps: number;
  /** Solar 1PN term. */
  readonly pn: boolean;
  /** Trial first step, s. Default 0.01 d. */
  readonly dtTrialS?: number;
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

interface SubStepRecord {
  readonly t0: number;
  readonly t1: number;
  readonly dt: number;
  readonly x0: Float64Array;
  readonly v0: Float64Array;
  readonly a0: Float64Array;
  readonly b: Float64Array;
}

const MAX_ITERATIONS = 12;
const CONVERGENCE_THRESHOLD = 1e-16;
const STEP_SAFETY_FACTOR = 0.25;
const MAX_PREDICTION_RATIO = 20;
const MAX_REJECTIONS_PER_STEP = 200;
const FACTORIAL_7 = 5040;
const DEFAULT_DT_TRIAL_S = 0.01 * DAY_S;
const FINITE_ERROR = "ParticleShard: non-finite value (particle on a massive body or invalid state)";

export class ParticleShard {
  particleCount = 0;
  /** Accepted particle sub-steps since `load`. */
  stepCount = 0;
  /** Corrector iterations summed over accepted sub-steps. */
  iterationCount = 0;
  /** Single-particle force evaluations (one evaluation = one particle, all massive bodies). */
  forceEvalCount = 0;
  rejectionCount = 0;

  private readonly massiveCount: number;
  private readonly gm: Float64Array;
  private readonly primaryIndex: number;
  private readonly pn: boolean;
  private readonly prsFactor: number;
  private readonly dtTrialS: number;

  private x = new Float64Array(0);
  private v = new Float64Array(0);
  private csx = new Float64Array(0);
  private csv = new Float64Array(0);
  /** Final b of the last accepted sub-step (21 per particle, [3 k + c]); also the dense-output coefficients. */
  private bPrev = new Float64Array(0);
  private bePrev = new Float64Array(0);
  private dtSuggested = new Float64Array(0);
  private dtPrev = new Float64Array(0);
  private isFirst = new Uint8Array(0);
  // Last sub-step record per particle (b is `bPrev`).
  private lx0 = new Float64Array(0);
  private lv0 = new Float64Array(0);
  private la0 = new Float64Array(0);
  private lt0 = new Float64Array(0);
  private lt1 = new Float64Array(0);
  private ldt = new Float64Array(0);
  /** Records of all sub-steps of the current massive step, only for particles that needed several. */
  private readonly multi = new Map<number, SubStepRecord[]>();

  private readonly fullTable: NodeTable;
  private readonly partialTable: NodeTable;
  private readonly sX = new Float64Array(3);
  private readonly sV = new Float64Array(3);
  private readonly sA0 = new Float64Array(3);
  private readonly sAcc = new Float64Array(3);
  private readonly sXn = new Float64Array(3);
  private readonly sVn = new Float64Array(3);
  private readonly sB = new Float64Array(21);
  private readonly sE = new Float64Array(21);
  private readonly sG = new Float64Array(21);
  private proposedDt = 0;
  private predicted = false;
  private lastT1 = Number.NEGATIVE_INFINITY;

  constructor(config: ParticleShardConfig) {
    if (!Number.isInteger(config.massiveCount) || config.massiveCount < 0) throw new RangeError("massiveCount must be an integer >= 0");
    if (config.gmM3PerS2.length !== config.massiveCount) throw new RangeError("gmM3PerS2 length must equal massiveCount");
    if (!Number.isInteger(config.primaryIndex) || config.primaryIndex < -1 || config.primaryIndex >= config.massiveCount) {
      throw new RangeError("primaryIndex must be -1 or a valid massive index");
    }
    if (!(Number.isFinite(config.eps) && config.eps > 0)) throw new RangeError(`eps must be finite and > 0, got ${config.eps}`);
    const dtTrial = config.dtTrialS ?? DEFAULT_DT_TRIAL_S;
    if (!(Number.isFinite(dtTrial) && dtTrial > 0)) throw new RangeError("dtTrialS must be finite and > 0");
    this.massiveCount = config.massiveCount;
    this.gm = config.gmM3PerS2.slice();
    this.primaryIndex = config.primaryIndex;
    this.pn = config.pn;
    this.prsFactor = Math.pow(FACTORIAL_7 * config.eps, 1 / 7);
    this.dtTrialS = dtTrial;
    this.fullTable = new NodeTable(config.massiveCount);
    this.partialTable = new NodeTable(config.massiveCount);
  }

  /** Loads (replaces) the particles. Arrays are copied; interleaved [x0,y0,z0,x1,...], m and m/s. */
  load(positionM: Float64Array, velocityMPerS: Float64Array): void {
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
    this.dtSuggested = new Float64Array(p).fill(this.dtTrialS);
    this.dtPrev = new Float64Array(p);
    this.isFirst = new Uint8Array(p).fill(1);
    this.lx0 = new Float64Array(3 * p);
    this.lv0 = new Float64Array(3 * p);
    this.la0 = new Float64Array(3 * p);
    this.lt0 = new Float64Array(p).fill(Number.NaN);
    this.lt1 = new Float64Array(p).fill(Number.NaN);
    this.ldt = new Float64Array(p);
    this.multi.clear();
    this.stepCount = 0;
    this.iterationCount = 0;
    this.forceEvalCount = 0;
    this.rejectionCount = 0;
    this.lastT1 = Number.NEGATIVE_INFINITY;
  }

  /** Writes the positions at the end of the last propagated massive step to `out[offsetFloats + 3 i]`. */
  positionInto(out: Float64Array, offsetFloats: number): void {
    this.checkOutput(out, offsetFloats);
    out.set(this.x, offsetFloats);
  }

  /** Same for velocities. */
  velocityInto(out: Float64Array, offsetFloats: number): void {
    this.checkOutput(out, offsetFloats);
    out.set(this.v, offsetFloats);
  }

  /**
   * Propagates every particle across the accepted massive step described by `poly` (the previous call
   * must have ended where this step starts). Afterwards `sampleInto` serves any instant of that step.
   */
  advanceMassiveStep(poly: MassiveStepPolynomial): void {
    if (poly.bodyCount !== this.massiveCount) throw new RangeError("polynomial body count differs from the shard configuration");
    if (!(poly.dtS > 0) || !(poly.t0TdbS >= this.lastT1 - 1e-6 * poly.dtS)) throw new RangeError("massive step polynomial out of sequence");
    const t0 = poly.t0TdbS;
    const dtM = poly.dtS;
    const t1 = t0 + dtM;
    this.multi.clear();
    this.fillNodeTable(this.fullTable, poly, 0, 1);
    for (let i = 0; i < this.particleCount; i++) this.advanceParticle(i, poly, t0, t1);
    this.lastT1 = t1;
  }

  /**
   * Writes the positions of all particles at `tTdbS` to `out[offsetFloats + 3 i]`, from the dense output
   * of the particle sub-step covering it within the last massive step. RangeError if no sub-step does.
   * Velocities are written too (same layout) when `velocityOut` is given.
   */
  sampleInto(tTdbS: number, out: Float64Array, offsetFloats: number, velocityOut?: Float64Array): void {
    this.checkOutput(out, offsetFloats);
    if (velocityOut !== undefined) this.checkOutput(velocityOut, offsetFloats);
    // The massive integrator's end time (compensated sum) may exceed t0 + dt by a few ulps: accept that.
    const slack = 8 * Number.EPSILON * Math.abs(tTdbS);
    for (let i = 0; i < this.particleCount; i++) {
      const records = this.multi.get(i);
      if (records !== undefined) {
        const rec = records.find((r) => tTdbS >= r.t0 && tTdbS <= r.t1 + slack);
        if (rec === undefined) throw new RangeError(`t=${tTdbS} is outside the last massive step for particle ${i}`);
        evalState(rec.x0, rec.v0, rec.a0, rec.b, 0, 0, rec.dt, clamp01((tTdbS - rec.t0) / rec.dt), out, offsetFloats + 3 * i, velocityOut);
      } else {
        const t0 = this.lt0[i]!;
        const t1 = this.lt1[i]!;
        if (!(tTdbS >= t0 && tTdbS <= t1 + slack)) throw new RangeError(`t=${tTdbS} is outside the last particle sub-step [${t0}, ${t1}]`);
        const dt = this.ldt[i]!;
        evalState(this.lx0, this.lv0, this.la0, this.bPrev, 3 * i, 21 * i, dt, clamp01((tTdbS - t0) / dt), out, offsetFloats + 3 * i, velocityOut);
      }
    }
  }

  // ------------------------------------------------------------------ internals

  private checkOutput(out: Float64Array, offsetFloats: number): void {
    if (offsetFloats < 0 || out.length < offsetFloats + 3 * this.particleCount) throw new RangeError("output array too short");
  }

  /** Fills `table` with the massive state at the 8 nodes of the sub-step [hStart, hStart + hSpan] of the massive step. */
  private fillNodeTable(table: NodeTable, poly: MassiveStepPolynomial, hStart: number, hSpan: number): void {
    const m = 3 * this.massiveCount;
    const dtM = poly.dtS;
    const b = poly.b;
    for (let n = 0; n < 8; n++) {
      const h = n === 0 ? hStart : hStart + IAS15_H[n]! * hSpan;
      const dth = dtM * h;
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

  /** Propagates particle `i` over the massive step [t0, t1] with as many sub-steps as its own step criterion needs. */
  private advanceParticle(i: number, poly: MassiveStepPolynomial, t0: number, t1: number): void {
    const dtM = poly.dtS;
    let hCur = 0;
    let sub = 0;
    let rejections = 0;
    while (hCur < 1) {
      const remaining = (1 - hCur) * dtM;
      let dt = this.dtSuggested[i]!;
      let hSpan: number;
      let last = false;
      if (dt >= remaining) {
        dt = remaining;
        hSpan = 1 - hCur;
        last = true;
      } else if (2 * dt > remaining) {
        // Split evenly rather than leave a tiny last sub-step that would stunt the next step size.
        dt = 0.5 * remaining;
        hSpan = 0.5 * (1 - hCur);
      } else {
        hSpan = dt / dtM;
      }
      const table = hCur === 0 && last ? this.fullTable : this.partialTable;
      if (table === this.partialTable) this.fillNodeTable(table, poly, hCur, hSpan);
      const tA = t0 + hCur * dtM;
      if (sub === 1 && !this.multi.has(i)) this.multi.set(i, [this.copyRecord(i)]);
      if (!this.tryStep(i, dt, table, tA, last ? t1 : tA + dt)) {
        rejections++;
        this.rejectionCount++;
        if (rejections > MAX_REJECTIONS_PER_STEP) throw new Error("ParticleShard: sub-step rejected too many times");
        this.dtSuggested[i] = this.proposedDt;
        continue;
      }
      if (sub >= 1) this.multi.get(i)!.push(this.copyRecord(i));
      sub++;
      hCur = last ? 1 : hCur + hSpan;
    }
  }

  private copyRecord(i: number): SubStepRecord {
    const i3 = 3 * i;
    return {
      t0: this.lt0[i]!,
      t1: this.lt1[i]!,
      dt: this.ldt[i]!,
      x0: this.lx0.slice(i3, i3 + 3),
      v0: this.lv0.slice(i3, i3 + 3),
      a0: this.la0.slice(i3, i3 + 3),
      b: this.bPrev.slice(21 * i, 21 * i + 21),
    };
  }

  /** Newton (+ 1PN) acceleration of one particle at node `n` of `table`, into `out`. */
  private force(table: NodeTable, n: number, pos: Float64Array, vel: Float64Array, out: Float64Array): void {
    computeParticleNewtonAccelerations(pos, 1, table.pos[n]!, this.gm, this.massiveCount, out);
    if (this.pn) addSolarPostNewtonianToParticles(pos, vel, 1, table.pos[n]!, table.vel[n]!, this.gm, this.primaryIndex, out);
    this.forceEvalCount++;
  }

  /**
   * One attempt of the single-particle IAS15 step of length `dt` starting at `tA` (ending at `tB`).
   * Returns false (rejected, `proposedDt` set) or true (accepted: state, predictor and record updated).
   */
  private tryStep(i: number, dt: number, table: NodeTable, tA: number, tB: number): boolean {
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
    if (first || !(q <= MAX_PREDICTION_RATIO)) {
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
    if (s2 > 0 && Number.isFinite(s2)) {
      const tau2 = (2 * s2) / (s3 + Math.sqrt(s2) * Math.sqrt(s4));
      dtNew = Math.min(this.prsFactor * Math.sqrt(tau2), dt / STEP_SAFETY_FACTOR);
      if (!(dtNew > 0)) throw new Error(FINITE_ERROR);
    } else {
      dtNew = dt / STEP_SAFETY_FACTOR;
    }
    if (dtNew < STEP_SAFETY_FACTOR * dt) {
      this.proposedDt = dtNew;
      return false;
    }

    // Accept: record the sub-step (before the state moves), then advance with compensated summation.
    for (let c = 0; c < 3; c++) {
      this.lx0[i3 + c] = sX[c]!;
      this.lv0[i3 + c] = sV[c]!;
      this.la0[i3 + c] = sA0[c]!;
    }
    this.lt0[i] = tA;
    this.lt1[i] = tB;
    this.ldt[i] = dt;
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

function clamp01(h: number): number {
  return h < 0 ? 0 : h > 1 ? 1 : h;
}

/**
 * Position (and velocity if `velocityOut` is given) at dimensionless time h of a sub-step (R&S 2015
 * eq. 6-7), written at `out[outIndex..+2]`. x0/v0/a0 are read at `vecOffset + c`, the b coefficients
 * (3 k + c layout) at `bOffset + 3 k + c`.
 */
function evalState(
  x0: Float64Array,
  v0: Float64Array,
  a0: Float64Array,
  b: Float64Array,
  vecOffset: number,
  bOffset: number,
  dt: number,
  h: number,
  out: Float64Array,
  outIndex: number,
  velocityOut: Float64Array | undefined,
): void {
  const dth = dt * h;
  for (let c = 0; c < 3; c++) {
    const a = a0[vecOffset + c]!;
    const b0 = b[bOffset + c]!;
    const b1 = b[bOffset + 3 + c]!;
    const b2 = b[bOffset + 6 + c]!;
    const b3 = b[bOffset + 9 + c]!;
    const b4 = b[bOffset + 12 + c]!;
    const b5 = b[bOffset + 15 + c]!;
    const b6 = b[bOffset + 18 + c]!;
    const xs = a / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
    out[outIndex + c] = x0[vecOffset + c]! + dth * (v0[vecOffset + c]! + dth * xs);
    if (velocityOut !== undefined) {
      const vs = a + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
      velocityOut[outIndex + c] = v0[vecOffset + c]! + dth * vs;
    }
  }
}
