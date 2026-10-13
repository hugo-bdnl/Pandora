/**
 * IAS15: 15th-order, adaptive-step Gauss-Radau integrator (Rein & Spiegel 2015, MNRAS 446:1424,
 * arXiv:1409.4779) with the step-size criterion of Pham, Rein & Spiegel 2024 (PRS23, OJAp 7,
 * arXiv:2401.02849). Implemented from the papers and docs/physics/modele-dynamique.md; nothing is
 * translated from REBOUND (GPL, ADR-0002).
 *
 * Scheme (per step of length dt, dimensionless time h = (t - t0) / dt in [0, 1]):
 * - acceleration polynomial F(h) = a0 + b_0 h + ... + b_6 h^7; positions and velocities follow by exact
 *   integration of F (R&S eq. 6-7), evaluated with the same formulas as `evaluateStepPolynomial`;
 * - 7 Gauss-Radau nodes h_1..h_7 per corrector iteration (h_0 = 0 reuses the force at the step start);
 *   at each node the force is evaluated on the predicted state, the divided differences g_k and the
 *   coefficients b are updated in place (Gauss-Seidel like, R&S eq. 4-5);
 * - iteration stops when max|db_6| / max|a| < 1e-16 (global estimator, eq. 8; at least 2 iterations),
 *   or when it stops decreasing (oscillation at the rounding floor, from the 3rd iteration), or after
 *   12 iterations;
 * - initial guess of b for the next step: exact re-expansion of the previous polynomial on the new
 *   step (Everhart 1985) plus the change the corrector brought to the previous guess;
 * - step control PRS23: tau^2 = 2|y2|^2 / (|y3|^2 + |y2||y4|), dt_new = (7! eps)^(1/7) min_p tau_p;
 *   rejected (and redone with dt_new) when dt_new < 0.25 dt; growth bounded by dt / 0.25;
 * - compensated (Kahan) summation of positions, velocities and time (R&S 2015 section 3.2; the project
 *   extends it to t, modele-dynamique.md).
 *
 * Determinism: fixed loop order, only + - * / and Math.sqrt in the integration loop (Math.pow only in
 * the constructor, for the constant (7! eps)^(1/7)). The step sequence depends only on the state.
 *
 * Test particles (option A of ADR-0008) are extra entries after the massive bodies: they feel the
 * massive bodies and the solar 1PN term, exert nothing, and take part in the PRS23 and convergence
 * criteria (hence option A's dependence of the massive trajectories on them).
 *
 * Hot-loop mutation (rule 5): inside `attempt` / `iterate` all working arrays are updated in place.
 * Everything leaving the class (`state`, `snapshot`, `denseOutput`, `stepPolynomial`) is a fresh copy.
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import { DEFAULT_EPS } from "../../contracts/index.ts";
import { DAY_S, JULIAN_YEAR_S } from "../constants/constants.ts";
import {
  addSolarPostNewtonianToMassive,
  addSolarPostNewtonianToParticles,
  computeMassiveNewtonAccelerations,
  computeParticleNewtonAccelerations,
} from "../forces/force-kernel.ts";
import { IAS15_B_TO_G, IAS15_G_TO_B, IAS15_H, IAS15_H_INV, IAS15_R_INV } from "./ias15-coefficients.ts";
import type {
  Integrator,
  IntegratorInitialState,
  IntegratorSnapshot,
  IntegratorState,
  SnapshotValue,
  StepResult,
} from "./integrator.ts";
import { kahanAdd, twoProductError } from "./compensated-sum.ts";
import { evaluateStepPolynomial } from "./step-polynomial.ts";

export interface Ias15Config {
  /** Tolerance of the step criterion, dimensionless, finite and > 0. Default `DEFAULT_EPS` (1e-9). */
  readonly eps?: number;
  /** Include the solar 1PN term. Default true. */
  readonly pn?: boolean;
  /** Upper bound of the step size, s, finite and > 0. Default one Julian year (never binding for the solar system). */
  readonly dtMaxS?: number;
}

const KIND = "ias15";
/** Payload version 2: adds `dtMax` (the step cap is part of the resume state, D21 review reserve). */
const VERSION = 2;

/** Trial first step: 0.01 d (modele-dynamique.md, proposition). */
const DEFAULT_DT_TRIAL_S = 0.01 * DAY_S;
/** Maximum corrector iterations (R&S 2015 section 2.2). */
const MAX_ITERATIONS = 12;
/** Convergence threshold of max|db_6| / max|a| (R&S 2015 eq. 8). */
const CONVERGENCE_THRESHOLD = 1e-16;
/** Safety factor of the step control: reject below, bound growth by 1/factor (PRS23 note 4). */
const STEP_SAFETY_FACTOR = 0.25;
/** No prediction of b when the step grows by more than this ratio. */
const MAX_PREDICTION_RATIO = 20;
/** Guard against endless rejection loops (indicates NaN or a broken force). */
const MAX_REJECTIONS_PER_STEP = 200;
/** 7! */
const FACTORIAL_7 = 5040;

const FINITE_ERROR = "IAS15: non-finite value in the corrector iteration (coincident bodies or invalid state)";

type Mutable<T> = { -readonly [K in keyof T]: T[K] };

export class Ias15Integrator implements Integrator {
  massiveCount = 0;
  testParticleCount = 0;
  /** Corrector iterations summed over accepted steps since the last reset. */
  iterationCount = 0;
  /** Full acceleration evaluations since the last reset (including those of rejected attempts). */
  forceEvalCount = 0;
  /** Rejected step attempts since the last reset. */
  rejectionCount = 0;

  private initialised = false;
  private eps: number;
  private pn: boolean;
  private prsFactor: number;
  private dtMax: number;
  private tHi = 0;
  private tLo = 0;
  private stepCount = 0;
  private primaryIndex = -1;
  private dtNext = DEFAULT_DT_TRIAL_S;
  private dtPrev = 0;
  private firstStep = true;
  private hasPoly = false;
  private a0Valid = false;
  private lastIterations = 0;
  private proposedDt = 0;
  private predicted = false;

  private len = 0;
  private gm = new Float64Array(0);
  private pos = new Float64Array(0);
  private vel = new Float64Array(0);
  private csPos = new Float64Array(0);
  private csVel = new Float64Array(0);
  /** Polynomial of the (last or current) step; `b` is also the working array of the corrector. */
  private poly: Mutable<MassiveStepPolynomial> = emptyPoly();
  private bPrev = new Float64Array(0);
  private bePrev = new Float64Array(0);
  private eWork = new Float64Array(0);
  private g = new Float64Array(0);
  private xn = new Float64Array(0);
  private vn = new Float64Array(0);
  private accN = new Float64Array(0);
  // Views on the particle part of the arrays handed to the force kernel (rebuilt by `allocate`).
  private posP = new Float64Array(0);
  private velP = new Float64Array(0);
  private xnP = new Float64Array(0);
  private vnP = new Float64Array(0);
  private a0P: Float64Array = new Float64Array(0);
  private accNP = new Float64Array(0);

  constructor(config: Ias15Config = {}) {
    const eps = config.eps ?? DEFAULT_EPS;
    if (!(Number.isFinite(eps) && eps > 0)) throw new RangeError(`eps must be finite and > 0, got ${eps}`);
    this.eps = eps;
    this.pn = config.pn ?? true;
    const dtMax = config.dtMaxS ?? JULIAN_YEAR_S;
    if (!(Number.isFinite(dtMax) && dtMax > 0)) throw new RangeError(`dtMaxS must be finite and > 0, got ${dtMax}`);
    this.dtMax = dtMax;
    this.prsFactor = Math.pow(FACTORIAL_7 * eps, 1 / 7);
  }

  /** Current integration time, s TDB (no allocation; `state().tTdbS` copies the whole state). */
  get timeTdbS(): number {
    return this.tHi;
  }

  /** Accepted steps since the last reset (no allocation). */
  get acceptedStepCount(): number {
    return this.stepCount;
  }

  // ------------------------------------------------------------------ Integrator API

  reset(initial: IntegratorInitialState): void {
    const p = initial.testParticleCount ?? 0;
    const n = initial.gmM3PerS2.length;
    if (!Number.isInteger(p) || p < 0) throw new RangeError("testParticleCount must be an integer >= 0");
    if (initial.positionM.length !== 3 * (n + p) || initial.velocityMPerS.length !== 3 * (n + p)) {
      throw new RangeError("positionM/velocityMPerS length must be 3 x (gmM3PerS2.length + testParticleCount)");
    }
    if (!Number.isInteger(initial.primaryIndex) || initial.primaryIndex < -1 || initial.primaryIndex >= n) {
      throw new RangeError("primaryIndex must be -1 or a valid massive index");
    }
    if (!Number.isFinite(initial.tTdbS)) throw new RangeError("tTdbS must be finite");
    if (initial.dtTrialS !== undefined && !(Number.isFinite(initial.dtTrialS) && initial.dtTrialS > 0)) {
      throw new RangeError("dtTrialS must be finite and > 0");
    }
    this.allocate(n, p);
    this.gm.set(initial.gmM3PerS2);
    this.pos.set(initial.positionM);
    this.vel.set(initial.velocityMPerS);
    this.primaryIndex = initial.primaryIndex;
    this.tHi = initial.tTdbS;
    this.tLo = 0;
    this.stepCount = 0;
    this.iterationCount = 0;
    this.forceEvalCount = 0;
    this.rejectionCount = 0;
    this.dtNext = initial.dtTrialS ?? this.dtNext;
    this.dtPrev = 0;
    this.firstStep = true;
    this.hasPoly = false;
    this.a0Valid = false;
    this.initialised = true;
  }

  step(): StepResult {
    this.requireInit();
    const tStart = this.tHi;
    let dt = this.dtNext;
    let iterations = 0;
    let rejections = 0;
    for (;;) {
      const accepted = this.attempt(dt, Number.NaN);
      iterations += this.lastIterations;
      if (accepted) break;
      rejections++;
      this.rejectionCount++;
      if (rejections > MAX_REJECTIONS_PER_STEP) throw new Error("IAS15: step rejected too many times");
      dt = this.proposedDt;
    }
    return { tStartTdbS: tStart, tEndTdbS: this.tHi, dtS: this.poly.dtS, iterations, rejections };
  }

  stepTo(tTdbS: number): StepResult {
    this.requireInit();
    if (!(tTdbS > this.tHi)) throw new RangeError(`stepTo target ${tTdbS} must be after current time ${this.tHi}`);
    const tStart = this.tHi;
    const stepsBefore = this.stepCount;
    let iterations = 0;
    let rejections = 0;
    while (tTdbS - this.tHi + this.tLo > 0) {
      const r = this.stepToward(tTdbS);
      iterations += r.iterations;
      rejections += r.rejections;
    }
    const single = this.stepCount - stepsBefore === 1;
    return {
      tStartTdbS: tStart,
      tEndTdbS: this.tHi,
      dtS: single ? this.poly.dtS : this.tHi - tStart,
      iterations,
      rejections,
    };
  }

  /**
   * Exactly ONE accepted step towards `tTdbS` (after the current time): the natural step if it is short
   * enough, the step ending exactly at `tTdbS` if the natural one would reach or pass it, or half of the
   * remaining span if the natural step would leave a tiny last one (same rule as `stepTo`, which loops on
   * this method). Lets a caller collect the polynomial (`livePolynomial`) of every step of a cut.
   */
  stepToward(tTdbS: number): StepResult {
    this.requireInit();
    // Compensated time: the exact current time is tHi - tLo.
    const remaining = tTdbS - this.tHi + this.tLo;
    if (!(remaining > 0)) throw new RangeError(`stepToward target ${tTdbS} must be after current time ${this.tHi}`);
    const tStart = this.tHi;
    let iterations = 0;
    let rejections = 0;
    for (;;) {
      let dt = this.dtNext;
      let exactTarget = Number.NaN;
      if (dt >= remaining) {
        dt = remaining;
        exactTarget = tTdbS;
      } else if (2 * dt > remaining) {
        // Split evenly rather than leave a tiny last step that would stunt the next step size.
        dt = 0.5 * remaining;
      }
      const accepted = this.attempt(dt, exactTarget);
      iterations += this.lastIterations;
      if (accepted) break;
      rejections++;
      this.rejectionCount++;
      if (rejections > MAX_REJECTIONS_PER_STEP) throw new Error("IAS15: step rejected too many times");
      this.dtNext = this.proposedDt;
    }
    return { tStartTdbS: tStart, tEndTdbS: this.tHi, dtS: this.poly.dtS, iterations, rejections };
  }

  state(): IntegratorState {
    this.requireInit();
    return {
      tTdbS: this.tHi,
      massiveCount: this.massiveCount,
      testParticleCount: this.testParticleCount,
      positionM: this.pos.slice(),
      velocityMPerS: this.vel.slice(),
      gmM3PerS2: this.gm.slice(),
      primaryIndex: this.primaryIndex,
      dtNextS: this.dtNext,
      stepCount: this.stepCount,
    };
  }

  snapshot(): IntegratorSnapshot {
    this.requireInit();
    const payload: Record<string, SnapshotValue> = {
      eps: this.eps,
      dtMax: this.dtMax,
      pn: this.pn,
      massiveCount: this.massiveCount,
      testParticleCount: this.testParticleCount,
      primaryIndex: this.primaryIndex,
      tHi: this.tHi,
      tLo: this.tLo,
      stepCount: this.stepCount,
      iterationCount: this.iterationCount,
      forceEvalCount: this.forceEvalCount,
      rejectionCount: this.rejectionCount,
      dtNext: this.dtNext,
      dtPrev: this.dtPrev,
      firstStep: this.firstStep,
      hasPoly: this.hasPoly,
      gm: this.gm.slice(),
      pos: this.pos.slice(),
      vel: this.vel.slice(),
      csPos: this.csPos.slice(),
      csVel: this.csVel.slice(),
      bPrev: this.bPrev.slice(),
      bePrev: this.bePrev.slice(),
      polyT0: this.poly.t0TdbS,
      polyDt: this.poly.dtS,
      polyX0: this.poly.positionM.slice(),
      polyV0: this.poly.velocityMPerS.slice(),
      polyA0: this.poly.accelerationMPerS2.slice(),
      polyB: this.hasPoly ? this.poly.b.slice() : new Float64Array(0),
    };
    return { kind: KIND, version: VERSION, payload };
  }

  restore(snapshot: IntegratorSnapshot): void {
    if (snapshot.kind !== KIND || snapshot.version !== VERSION) {
      throw new TypeError(`cannot restore snapshot ${snapshot.kind} v${snapshot.version} into ${KIND} v${VERSION}`);
    }
    const q = snapshot.payload;
    const num = (k: string): number => {
      const v = q[k];
      if (typeof v !== "number") throw new TypeError(`snapshot field ${k} must be a number`);
      return v;
    };
    const flag = (k: string): boolean => {
      const v = q[k];
      if (typeof v !== "boolean") throw new TypeError(`snapshot field ${k} must be a boolean`);
      return v;
    };
    const arr = (k: string, length: number): Float64Array => {
      const v = q[k];
      if (!(v instanceof Float64Array) || v.length !== length) throw new TypeError(`snapshot field ${k} must be a Float64Array of length ${length}`);
      return v;
    };
    const n = num("massiveCount");
    const p = num("testParticleCount");
    const all = 3 * (n + p);
    const eps = num("eps");
    const dtMax = num("dtMax");
    if (!(Number.isFinite(dtMax) && dtMax > 0)) throw new TypeError("snapshot has invalid dtMax");
    if (!(Number.isFinite(eps) && eps > 0) || !Number.isInteger(n) || !Number.isInteger(p) || n < 0 || p < 0) {
      throw new TypeError("snapshot has invalid configuration");
    }
    const hasPoly = flag("hasPoly");
    this.allocate(n, p);
    this.eps = eps;
    this.dtMax = dtMax;
    this.prsFactor = Math.pow(FACTORIAL_7 * eps, 1 / 7);
    this.pn = flag("pn");
    this.primaryIndex = num("primaryIndex");
    this.tHi = num("tHi");
    this.tLo = num("tLo");
    this.stepCount = num("stepCount");
    this.iterationCount = num("iterationCount");
    this.forceEvalCount = num("forceEvalCount");
    this.rejectionCount = num("rejectionCount");
    this.dtNext = num("dtNext");
    this.dtPrev = num("dtPrev");
    this.firstStep = flag("firstStep");
    this.hasPoly = hasPoly;
    this.gm.set(arr("gm", n));
    this.pos.set(arr("pos", all));
    this.vel.set(arr("vel", all));
    this.csPos.set(arr("csPos", all));
    this.csVel.set(arr("csVel", all));
    this.bPrev.set(arr("bPrev", 7 * all));
    this.bePrev.set(arr("bePrev", 7 * all));
    this.poly.t0TdbS = num("polyT0");
    this.poly.dtS = num("polyDt");
    this.poly.positionM.set(arr("polyX0", all));
    this.poly.velocityMPerS.set(arr("polyV0", all));
    this.poly.accelerationMPerS2.set(arr("polyA0", all));
    if (hasPoly) this.poly.b.set(arr("polyB", 7 * all));
    this.a0Valid = false;
    this.initialised = true;
  }

  denseOutputInto(tTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): void {
    this.requireInit();
    if (!this.hasPoly) throw new RangeError("no accepted step yet");
    const t0 = this.poly.t0TdbS;
    if (!(tTdbS >= t0 && tTdbS <= this.tHi)) throw new RangeError(`t=${tTdbS} outside the last step [${t0}, ${this.tHi}]`);
    // The accepted end time can exceed t0 + dt by one rounding (compensated time): clamp to the polynomial's span.
    evaluateStepPolynomial(this.poly, Math.min(tTdbS, t0 + this.poly.dtS), positionOutM, velocityOutMPerS);
  }

  denseOutput(tTdbS: number): { readonly tTdbS: number; readonly positionM: Float64Array; readonly velocityMPerS: Float64Array } {
    const positionM = new Float64Array(this.pos.length);
    const velocityMPerS = new Float64Array(this.vel.length);
    this.denseOutputInto(tTdbS, positionM, velocityMPerS);
    return { tTdbS, positionM, velocityMPerS };
  }

  stepPolynomial(): MassiveStepPolynomial {
    this.requireInit();
    if (!this.hasPoly) throw new RangeError("no accepted step yet");
    const m = 3 * this.massiveCount;
    const b = new Float64Array(7 * m);
    for (let k = 0; k < 7; k++) b.set(this.poly.b.subarray(k * this.len, k * this.len + m), k * m);
    return {
      t0TdbS: this.poly.t0TdbS,
      dtS: this.poly.dtS,
      bodyCount: this.massiveCount,
      positionM: this.poly.positionM.slice(0, m),
      velocityMPerS: this.poly.velocityMPerS.slice(0, m),
      accelerationMPerS2: this.poly.accelerationMPerS2.slice(0, m),
      b,
    };
  }

  /**
   * Live (NOT copied) polynomial of the last accepted step, for same-thread consumers that must not
   * allocate per step (test-particle propagation in mode B). Only valid when the integrator has no
   * test particles (then its layout is exactly `MassiveStepPolynomial`), and only until the next call
   * to `step` / `stepTo` / `reset` / `restore`. Callers must treat it as read-only.
   */
  livePolynomial(): MassiveStepPolynomial {
    this.requireInit();
    if (!this.hasPoly) throw new RangeError("no accepted step yet");
    if (this.testParticleCount !== 0) throw new RangeError("livePolynomial is only available without test particles");
    return this.poly;
  }

  // ------------------------------------------------------------------ internals

  private requireInit(): void {
    if (!this.initialised) throw new Error("Ias15Integrator: reset() or restore() must be called first");
  }

  private allocate(n: number, p: number): void {
    const len = 3 * (n + p);
    this.len = len;
    this.massiveCount = n;
    this.testParticleCount = p;
    this.gm = new Float64Array(n);
    this.pos = new Float64Array(len);
    this.vel = new Float64Array(len);
    this.csPos = new Float64Array(len);
    this.csVel = new Float64Array(len);
    this.bPrev = new Float64Array(7 * len);
    this.bePrev = new Float64Array(7 * len);
    this.eWork = new Float64Array(7 * len);
    this.g = new Float64Array(7 * len);
    this.xn = new Float64Array(len);
    this.vn = new Float64Array(len);
    this.accN = new Float64Array(len);
    this.poly = {
      t0TdbS: 0,
      dtS: 1,
      bodyCount: n + p,
      positionM: new Float64Array(len),
      velocityMPerS: new Float64Array(len),
      accelerationMPerS2: new Float64Array(len),
      b: new Float64Array(7 * len),
    };
    const m = 3 * n;
    this.posP = this.pos.subarray(m);
    this.velP = this.vel.subarray(m);
    this.xnP = this.xn.subarray(m);
    this.vnP = this.vn.subarray(m);
    this.a0P = this.poly.accelerationMPerS2.subarray(m);
    this.accNP = this.accN.subarray(m);
    this.hasPoly = false;
    this.a0Valid = false;
  }

  /** Newton + (optional) 1PN accelerations of every body from (pos, vel) into `out`; `p*` are the cached particle sub-views. */
  private evaluateForces(
    pos: Float64Array,
    vel: Float64Array,
    out: Float64Array,
    pPos: Float64Array,
    pVel: Float64Array,
    pOut: Float64Array,
  ): void {
    const n = this.massiveCount;
    const p = this.testParticleCount;
    computeMassiveNewtonAccelerations(pos, this.gm, n, out);
    if (p > 0) computeParticleNewtonAccelerations(pPos, p, pos, this.gm, n, pOut);
    if (this.pn) {
      addSolarPostNewtonianToMassive(pos, vel, this.gm, n, this.primaryIndex, out);
      if (p > 0) addSolarPostNewtonianToParticles(pPos, pVel, p, pos, vel, this.gm, this.primaryIndex, pOut);
    }
    this.forceEvalCount++;
  }

  /**
   * One attempt at a step of length `dt`. Returns false when the PRS23 criterion rejects it (then
   * `proposedDt` holds the new trial size and nothing but the working arrays changed), true when accepted.
   * `exactEndTdbS` finite: the accepted step ends exactly there (shortened last step of `stepTo`).
   */
  private attempt(dt: number, exactEndTdbS: number): boolean {
    const len = this.len;
    const poly = this.poly;
    const a0 = poly.accelerationMPerS2;
    if (!this.a0Valid) {
      poly.positionM.set(this.pos);
      poly.velocityMPerS.set(this.vel);
      this.evaluateForces(this.pos, this.vel, a0, this.posP, this.velP, this.a0P);
      this.a0Valid = true;
    }
    this.predictCoefficients(dt);

    let previousError = Number.POSITIVE_INFINITY;
    let iterations = 0;
    for (let iter = 1; iter <= MAX_ITERATIONS; iter++) {
      const error = this.iterate(dt);
      iterations = iter;
      if (!Number.isFinite(error)) throw new Error(FINITE_ERROR);
      if (iter >= 2 && error < CONVERGENCE_THRESHOLD) break;
      if (iter >= 3 && error >= previousError) break;
      previousError = error;
    }
    this.lastIterations = iterations;

    const dtNew = this.nextStepSize(dt);
    if (dtNew < STEP_SAFETY_FACTOR * dt) {
      this.proposedDt = dtNew;
      return false;
    }

    // Accept: advance positions and velocities with compensated summation (h = 1 of R&S eq. 6-7).
    const b = poly.b;
    const v0 = poly.velocityMPerS;
    for (let i = 0; i < len; i++) {
      const a = a0[i]!;
      const b0 = b[i]!;
      const b1 = b[len + i]!;
      const b2 = b[2 * len + i]!;
      const b3 = b[3 * len + i]!;
      const b4 = b[4 * len + i]!;
      const b5 = b[5 * len + i]!;
      const b6 = b[6 * len + i]!;
      const vSeries = a + (b0 / 2 + (b1 / 3 + (b2 / 4 + (b3 / 5 + (b4 / 6 + (b5 / 7 + b6 / 8))))));
      const xSeries = a / 2 + (b0 / 6 + (b1 / 12 + (b2 / 20 + (b3 / 30 + (b4 / 42 + (b5 / 56 + b6 / 72))))));
      // x += dt v0 + dt^2 xSeries, with dt v0 split exactly (TwoProduct) and the velocity's own
      // compensation term included, each part added with Kahan compensation.
      const dtv = dt * v0[i]!;
      kahanAdd(this.pos, this.csPos, i, dtv);
      kahanAdd(this.pos, this.csPos, i, dt * (dt * xSeries));
      kahanAdd(this.pos, this.csPos, i, twoProductError(dt, v0[i]!, dtv) - dt * this.csVel[i]!);
      kahanAdd(this.vel, this.csVel, i, dt * vSeries);
    }
    poly.t0TdbS = this.tHi;
    poly.dtS = dt;
    if (exactEndTdbS === exactEndTdbS) {
      this.tHi = exactEndTdbS;
      this.tLo = 0;
    } else {
      const y = dt - this.tLo;
      const s = this.tHi + y;
      this.tLo = s - this.tHi - y;
      this.tHi = s;
    }

    // Commit the predictor state for the next step.
    const total = 7 * len;
    const bePrev = this.bePrev;
    const bPrev = this.bPrev;
    if (this.predicted) {
      for (let i = 0; i < total; i++) bePrev[i] = b[i]! - this.eWork[i]!;
    } else {
      bePrev.fill(0);
    }
    bPrev.set(b);
    this.dtPrev = dt;
    this.firstStep = false;
    this.hasPoly = true;
    this.a0Valid = false;
    this.stepCount++;
    this.iterationCount += iterations;
    this.dtNext = dtNew;
    return true;
  }

  /**
   * Initial guess of b (and g) for a step of length dt: re-expansion of the previous polynomial on the
   * new step plus the previous correction; zeros for the first step or after a very large size ratio.
   */
  private predictCoefficients(dt: number): void {
    const len = this.len;
    const b = this.poly.b;
    const e = this.eWork;
    const g = this.g;
    const q = this.dtPrev > 0 ? dt / this.dtPrev : Number.POSITIVE_INFINITY;
    if (this.firstStep || !(q <= MAX_PREDICTION_RATIO)) {
      b.fill(0);
      e.fill(0);
      g.fill(0);
      this.predicted = false;
      return;
    }
    this.predicted = true;
    const bp = this.bPrev;
    const be = this.bePrev;
    const q2 = q * q;
    const q3 = q2 * q;
    const q4 = q2 * q2;
    const q5 = q4 * q;
    const q6 = q3 * q3;
    const q7 = q6 * q;
    for (let i = 0; i < len; i++) {
      const p0 = bp[i]!;
      const p1 = bp[len + i]!;
      const p2 = bp[2 * len + i]!;
      const p3 = bp[3 * len + i]!;
      const p4 = bp[4 * len + i]!;
      const p5 = bp[5 * len + i]!;
      const p6 = bp[6 * len + i]!;
      // Coefficients of F(1 + q h) in powers of h: binomial re-expansion of sum b_k h^(k+1).
      const e0 = q * (p6 * 7 + p5 * 6 + p4 * 5 + p3 * 4 + p2 * 3 + p1 * 2 + p0);
      const e1 = q2 * (p6 * 21 + p5 * 15 + p4 * 10 + p3 * 6 + p2 * 3 + p1);
      const e2 = q3 * (p6 * 35 + p5 * 20 + p4 * 10 + p3 * 4 + p2);
      const e3 = q4 * (p6 * 35 + p5 * 15 + p4 * 5 + p3);
      const e4 = q5 * (p6 * 21 + p5 * 6 + p4);
      const e5 = q6 * (p6 * 7 + p5);
      const e6 = q7 * p6;
      e[i] = e0;
      e[len + i] = e1;
      e[2 * len + i] = e2;
      e[3 * len + i] = e3;
      e[4 * len + i] = e4;
      e[5 * len + i] = e5;
      e[6 * len + i] = e6;
      b[i] = e0 + be[i]!;
      b[len + i] = e1 + be[len + i]!;
      b[2 * len + i] = e2 + be[2 * len + i]!;
      b[3 * len + i] = e3 + be[3 * len + i]!;
      b[4 * len + i] = e4 + be[4 * len + i]!;
      b[5 * len + i] = e5 + be[5 * len + i]!;
      b[6 * len + i] = e6 + be[6 * len + i]!;
    }
    // g = (b -> g) b
    for (let k = 0; k < 7; k++) {
      for (let i = 0; i < len; i++) {
        let s = 0;
        for (let j = k; j < 7; j++) s += IAS15_B_TO_G[k * 7 + j]! * b[j * len + i]!;
        g[k * len + i] = s;
      }
    }
  }

  /**
   * One predictor-corrector pass over the 7 nodes. Returns max|db_6| / max|a| (R&S eq. 8, global
   * estimator), the quantity compared with the convergence threshold.
   */
  private iterate(dt: number): number {
    const len = this.len;
    const poly = this.poly;
    const b = poly.b;
    const g = this.g;
    const a0 = poly.accelerationMPerS2;
    const x0 = poly.positionM;
    const v0 = poly.velocityMPerS;
    const xn = this.xn;
    const vn = this.vn;
    const accN = this.accN;
    let maxDb6 = 0;
    let maxAcc = 0;
    for (let n = 1; n <= 7; n++) {
      const h = IAS15_H[n]!;
      const dth = dt * h;
      for (let i = 0; i < len; i++) {
        const a = a0[i]!;
        const b0 = b[i]!;
        const b1 = b[len + i]!;
        const b2 = b[2 * len + i]!;
        const b3 = b[3 * len + i]!;
        const b4 = b[4 * len + i]!;
        const b5 = b[5 * len + i]!;
        const b6 = b[6 * len + i]!;
        const vSeries = a + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
        const xSeries = a / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
        vn[i] = v0[i]! + dth * vSeries;
        xn[i] = x0[i]! + dth * (v0[i]! + dth * xSeries);
      }
      this.evaluateForces(xn, vn, accN, this.xnP, this.vnP, this.accNP);
      const hInv = IAS15_H_INV[n]!;
      const row = (n - 1) * len;
      for (let i = 0; i < len; i++) {
        // Divided difference g_n from the forces at nodes 0..n (R&S eq. 5).
        let t = (accN[i]! - a0[i]!) * hInv;
        for (let m = 1; m < n; m++) t = (t - g[(m - 1) * len + i]!) * IAS15_R_INV[8 * n + m]!;
        const dg = t - g[row + i]!;
        g[row + i] = t;
        for (let j = 0; j < n; j++) b[j * len + i] = b[j * len + i]! + dg * IAS15_G_TO_B[j * 7 + (n - 1)]!;
        if (n === 7) {
          const adg = Math.abs(dg);
          if (adg > maxDb6) maxDb6 = adg;
          const aa = Math.abs(accN[i]!);
          if (aa > maxAcc) maxAcc = aa;
        }
      }
    }
    // Refresh b = c g from the divided differences just computed (see `refreshB`).
    this.refreshB();
    return maxAcc > 0 ? maxDb6 / maxAcc : maxDb6;
  }

  /**
   * Rebuilds b_j = sum_k c_jk g_k from the current divided differences g (all seven g_k have just been
   * recomputed from the forces of this pass). The incremental update during the pass keeps b - c g constant,
   * so the initial guess (b predicted, g = d b rounded) would leave a residual b0 - c g0 ~ 1e-16 |b| in the
   * converged polynomial, identical in every step for a circular orbit: a coherent velocity error that made the
   * 1000-period circular Kepler error 1e-10 instead of a few 1e-11 (measured against an exact-arithmetic copy
   * of this algorithm, where the refresh makes the one-step error vanish). Cost: 28 multiply-adds per component.
   */
  private refreshB(): void {
    const len = this.len;
    const b = this.poly.b;
    const g = this.g;
    for (let i = 0; i < len; i++) {
      for (let j = 0; j < 7; j++) {
        let sum = 0;
        for (let k = j; k < 7; k++) sum += IAS15_G_TO_B[j * 7 + k]! * g[k * len + i]!;
        b[j * len + i] = sum;
      }
    }
  }

  /**
   * PRS23 step size from the converged polynomial (modele-dynamique.md, Pham et al. 2024 eq. 15-17):
   * derivatives of the acceleration at the end of the step, per body, minimum of tau over bodies.
   */
  private nextStepSize(dt: number): number {
    const len = this.len;
    const b = this.poly.b;
    const a0 = this.poly.accelerationMPerS2;
    const invDt = 1 / dt;
    const invDt2 = invDt * invDt;
    let minTau2 = Number.POSITIVE_INFINITY;
    for (let body = 0; body < len; body += 3) {
      let s2 = 0;
      let s3 = 0;
      let s4 = 0;
      for (let c = 0; c < 3; c++) {
        const i = body + c;
        const b0 = b[i]!;
        const b1 = b[len + i]!;
        const b2 = b[2 * len + i]!;
        const b3 = b[3 * len + i]!;
        const b4 = b[4 * len + i]!;
        const b5 = b[5 * len + i]!;
        const b6 = b[6 * len + i]!;
        const y2 = a0[i]! + (b0 + b1 + b2 + b3 + b4 + b5 + b6);
        const y3 = (b0 + 2 * b1 + 3 * b2 + 4 * b3 + 5 * b4 + 6 * b5 + 7 * b6) * invDt;
        const y4 = (2 * b1 + 6 * b2 + 12 * b3 + 20 * b4 + 30 * b5 + 42 * b6) * invDt2;
        s2 += y2 * y2;
        s3 += y3 * y3;
        s4 += y4 * y4;
      }
      if (!(s2 > 0) || !Number.isFinite(s2)) continue;
      const tau2 = (2 * s2) / (s3 + Math.sqrt(s2) * Math.sqrt(s4));
      if (tau2 < minTau2) minTau2 = tau2;
    }
    if (minTau2 === Number.POSITIVE_INFINITY) return Math.min(dt / STEP_SAFETY_FACTOR, this.dtMax);
    const dtNew = this.prsFactor * Math.sqrt(minTau2);
    if (!(dtNew > 0)) throw new Error(FINITE_ERROR);
    return Math.min(dtNew, dt / STEP_SAFETY_FACTOR, this.dtMax);
  }
}

function emptyPoly(): Mutable<MassiveStepPolynomial> {
  return {
    t0TdbS: 0,
    dtS: 1,
    bodyCount: 0,
    positionM: new Float64Array(0),
    velocityMPerS: new Float64Array(0),
    accelerationMPerS2: new Float64Array(0),
    b: new Float64Array(0),
  };
}
