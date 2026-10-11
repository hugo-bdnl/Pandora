/**
 * Fixed-step kick-drift-kick leapfrog (order 2): the second `Integrator` required by ENF-10.
 * Also the reference implementation of the contract (snapshot, dense output, test particles).
 *
 * Not used for production physics. Notes:
 * - The 1PN term depends on velocity: the velocity entering the end-of-step force is the
 *   kick-predicted one (`v_half + a0 dt/2`); the scheme stays order 2 for smooth forces.
 * - Time uses Kahan compensated summation (tTdbS + residual), like IAS15 must (modele-dynamique.md).
 * - Dense output: the step acceleration is the cubic-consistent polynomial a(h) = a0 + b0 h + b1 h^2
 *   whose integrals reproduce the end-of-step position and velocity exactly (b2..b6 = 0).
 * - In-place updates of internal arrays inside `advance` are the documented hot-loop mutation (rule 5).
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import {
  addSolarPostNewtonianToMassive,
  addSolarPostNewtonianToParticles,
  computeMassiveNewtonAccelerations,
  computeParticleNewtonAccelerations,
} from "../forces/force-kernel.ts";
import { evaluateStepPolynomial } from "./step-polynomial.ts";
import type {
  Integrator,
  IntegratorInitialState,
  IntegratorSnapshot,
  IntegratorState,
  SnapshotValue,
  StepResult,
} from "./integrator.ts";

export interface LeapfrogConfig {
  /** Fixed step, s (> 0). Default trial for `reset` when `dtTrialS` is absent. */
  readonly dtS: number;
  /** Include the solar 1PN term. */
  readonly pn: boolean;
}

const KIND = "leapfrog";
const VERSION = 1;

type Mutable<T> = { -readonly [K in keyof T]: T[K] };

export class LeapfrogIntegrator implements Integrator {
  massiveCount = 0;
  testParticleCount = 0;

  private initialised = false;
  private pn: boolean;
  private dtS: number;
  private tHi = 0;
  private tLo = 0;
  private stepCount = 0;
  private primaryIndex = -1;
  private gm = new Float64Array(0);
  private pos = new Float64Array(0);
  private vel = new Float64Array(0);
  private acc = new Float64Array(0);
  private vTmp = new Float64Array(0);
  private accNew = new Float64Array(0);
  private hasPoly = false;
  private poly: Mutable<MassiveStepPolynomial> = emptyPoly();
  // Views on the particle part of pos / vel / acc / accNew / vTmp (rebuilt whenever arrays are replaced).
  private pPos = new Float64Array(0);
  private pVel = new Float64Array(0);
  private pAcc = new Float64Array(0);
  private pAccNew = new Float64Array(0);
  private pVTmp = new Float64Array(0);

  constructor(config: LeapfrogConfig) {
    if (!(Number.isFinite(config.dtS) && config.dtS > 0)) throw new RangeError("dtS must be finite and > 0");
    this.dtS = config.dtS;
    this.pn = config.pn;
  }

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
    if (initial.dtTrialS !== undefined) {
      if (!(Number.isFinite(initial.dtTrialS) && initial.dtTrialS > 0)) throw new RangeError("dtTrialS must be finite and > 0");
      this.dtS = initial.dtTrialS;
    }
    this.allocate(n, p);
    this.gm.set(initial.gmM3PerS2);
    this.pos.set(initial.positionM);
    this.vel.set(initial.velocityMPerS);
    this.primaryIndex = initial.primaryIndex;
    this.tHi = initial.tTdbS;
    this.tLo = 0;
    this.stepCount = 0;
    this.hasPoly = false;
    this.initialised = true;
    this.evaluateForces(this.pos, this.vel, this.acc, this.pPos, this.pVel, this.pAcc);
  }

  step(): StepResult {
    this.requireInit();
    return this.advance(this.dtS, null);
  }

  stepTo(tTdbS: number): StepResult {
    this.requireInit();
    if (!(tTdbS > this.tHi)) throw new RangeError(`stepTo target ${tTdbS} must be after current time ${this.tHi}`);
    return this.advance(tTdbS - this.tHi - this.tLo, tTdbS);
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
      dtNextS: this.dtS,
      stepCount: this.stepCount,
    };
  }

  snapshot(): IntegratorSnapshot {
    this.requireInit();
    const payload: Record<string, SnapshotValue> = {
      pn: this.pn,
      dtS: this.dtS,
      tHi: this.tHi,
      tLo: this.tLo,
      stepCount: this.stepCount,
      primaryIndex: this.primaryIndex,
      massiveCount: this.massiveCount,
      testParticleCount: this.testParticleCount,
      gm: this.gm.slice(),
      pos: this.pos.slice(),
      vel: this.vel.slice(),
      acc: this.acc.slice(),
      hasPoly: this.hasPoly,
      polyT0: this.poly.t0TdbS,
      polyDt: this.poly.dtS,
      polyX0: this.poly.positionM.slice(),
      polyV0: this.poly.velocityMPerS.slice(),
      polyA0: this.poly.accelerationMPerS2.slice(),
      polyB: this.poly.b.slice(),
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
    const arr = (k: string): Float64Array => {
      const v = q[k];
      if (!(v instanceof Float64Array)) throw new TypeError(`snapshot field ${k} must be a Float64Array`);
      return v;
    };
    const n = num("massiveCount");
    const p = num("testParticleCount");
    const all = 3 * (n + p);
    if (arr("pos").length !== all || arr("vel").length !== all || arr("acc").length !== all || arr("gm").length !== n || arr("polyB").length !== 7 * all) {
      throw new TypeError("snapshot arrays inconsistent with body counts");
    }
    this.allocate(n, p);
    this.pn = q["pn"] === true;
    this.dtS = num("dtS");
    this.tHi = num("tHi");
    this.tLo = num("tLo");
    this.stepCount = num("stepCount");
    this.primaryIndex = num("primaryIndex");
    this.gm.set(arr("gm"));
    this.pos.set(arr("pos"));
    this.vel.set(arr("vel"));
    this.acc.set(arr("acc"));
    this.hasPoly = q["hasPoly"] === true;
    this.poly.t0TdbS = num("polyT0");
    this.poly.dtS = num("polyDt");
    this.poly.positionM.set(arr("polyX0"));
    this.poly.velocityMPerS.set(arr("polyV0"));
    this.poly.accelerationMPerS2.set(arr("polyA0"));
    this.poly.b.set(arr("polyB"));
    this.initialised = true;
  }

  denseOutputInto(tTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): void {
    this.requireInit();
    if (!this.hasPoly) throw new RangeError("no accepted step yet");
    evaluateStepPolynomial(this.poly, tTdbS, positionOutM, velocityOutMPerS);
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
    const stride = this.pos.length;
    const b = new Float64Array(7 * m);
    for (let k = 0; k < 7; k++) b.set(this.poly.b.subarray(k * stride, k * stride + m), k * m);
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

  // ------------------------------------------------------------------ internals

  private requireInit(): void {
    if (!this.initialised) throw new Error("LeapfrogIntegrator: reset() or restore() must be called first");
  }

  private allocate(n: number, p: number): void {
    const all = 3 * (n + p);
    this.massiveCount = n;
    this.testParticleCount = p;
    this.gm = new Float64Array(n);
    this.pos = new Float64Array(all);
    this.vel = new Float64Array(all);
    this.acc = new Float64Array(all);
    this.accNew = new Float64Array(all);
    this.vTmp = new Float64Array(all);
    const m = 3 * n;
    this.pPos = this.pos.subarray(m);
    this.pVel = this.vel.subarray(m);
    this.pAcc = this.acc.subarray(m);
    this.pAccNew = this.accNew.subarray(m);
    this.pVTmp = this.vTmp.subarray(m);
    this.poly = {
      t0TdbS: 0,
      dtS: 1,
      bodyCount: n + p,
      positionM: new Float64Array(all),
      velocityMPerS: new Float64Array(all),
      accelerationMPerS2: new Float64Array(all),
      b: new Float64Array(7 * all),
    };
    this.hasPoly = false;
  }

  /** Newton + (optional) 1PN accelerations of every body from (pos, vel) into `out`; the `p*View` arguments are the cached particle sub-views (no allocation per step). */
  private evaluateForces(
    pos: Float64Array,
    vel: Float64Array,
    out: Float64Array,
    pPosView: Float64Array,
    pVelView: Float64Array,
    pOutView: Float64Array,
  ): void {
    const n = this.massiveCount;
    const p = this.testParticleCount;
    computeMassiveNewtonAccelerations(pos, this.gm, n, out);
    if (p > 0) computeParticleNewtonAccelerations(pPosView, p, pos, this.gm, n, pOutView);
    if (this.pn) {
      addSolarPostNewtonianToMassive(pos, vel, this.gm, n, this.primaryIndex, out);
      if (p > 0) addSolarPostNewtonianToParticles(pPosView, pVelView, p, pos, vel, this.gm, this.primaryIndex, pOutView);
    }
  }

  /** One kick-drift-kick step of duration `dt`; `exactEnd` forces the end time to an exact target. */
  private advance(dt: number, exactEnd: number | null): StepResult {
    const tStart = this.tHi;
    const len = this.pos.length;
    const x0 = this.poly.positionM;
    const v0 = this.poly.velocityMPerS;
    const a0 = this.poly.accelerationMPerS2;
    x0.set(this.pos);
    v0.set(this.vel);
    a0.set(this.acc);
    const half = 0.5 * dt;
    for (let i = 0; i < len; i++) {
      const vh = this.vel[i]! + this.acc[i]! * half;
      this.pos[i] = this.pos[i]! + vh * dt;
      this.vel[i] = vh;
      this.vTmp[i] = vh + this.acc[i]! * half;
    }
    this.evaluateForces(this.pos, this.vTmp, this.accNew, this.pPos, this.pVTmp, this.pAccNew);
    const b = this.poly.b;
    for (let i = 0; i < len; i++) {
      this.vel[i] = this.vel[i]! + this.accNew[i]! * half;
      // Coefficients b0, b1 such that the polynomial reproduces the end-point position and velocity.
      const A = (this.vel[i]! - v0[i]!) / dt - a0[i]!;
      const B = (this.pos[i]! - x0[i]! - v0[i]! * dt) / (dt * dt) - 0.5 * a0[i]!;
      b[i] = 24 * B - 6 * A;
      b[len + i] = 12 * A - 36 * B;
    }
    this.acc.set(this.accNew);
    // Compensated time (Kahan); an exact end instant overrides the sum.
    if (exactEnd !== null) {
      this.tHi = exactEnd;
      this.tLo = 0;
    } else {
      const y = dt - this.tLo;
      const s = this.tHi + y;
      this.tLo = s - this.tHi - y;
      this.tHi = s;
    }
    this.poly.t0TdbS = tStart;
    this.poly.dtS = this.tHi - tStart;
    this.hasPoly = true;
    this.stepCount++;
    return { tStartTdbS: tStart, tEndTdbS: this.tHi, dtS: this.poly.dtS, iterations: 1, rejections: 0 };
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
