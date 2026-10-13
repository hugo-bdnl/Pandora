/**
 * `MassiveTrack`: the massive side of modes B and C (ADR-0009 rule 1). Owns the massive `Ias15Integrator`,
 * which advances alone and ahead, and the ring of the polynomials of its accepted steps. Its steps are never cut
 * by blocks or frames, only by a hard synchronisation (`cutAt`), exactly as `stepTo` would (EF-03, EF-14).
 *
 * Each ring entry may carry the complete resume state of the integrator before its step (ADR-0009 rule 1), which
 * is what lets a hard synchronisation inside the already produced span restart from the step that contains it.
 * Pure sim-core code; shared by `Simulation` (Node API) and the simulation Worker (frames).
 */
import { Ias15Integrator } from "../integrators/ias15.ts";
import { PolynomialRing } from "../particles/polynomial-ring.ts";
import type { RingEntry } from "../particles/polynomial-ring.ts";

export class MassiveTrack {
  readonly integrator: Ias15Integrator;
  readonly ring: PolynomialRing;
  private readonly keepResume: boolean;

  /**
   * @param integrator an initialised integrator WITHOUT test particles (its polynomials are the massive layout)
   * @param keepResume keep the resume state before every step (needed by `cutAt` inside the produced span)
   */
  constructor(integrator: Ias15Integrator, keepResume: boolean) {
    this.integrator = integrator;
    this.ring = new PolynomialRing(integrator.massiveCount);
    this.keepResume = keepResume;
  }

  /** Current integration time of the massive bodies (end of the last produced step), s TDB. */
  get timeTdbS(): number {
    return this.integrator.timeTdbS;
  }

  /**
   * Takes natural steps until the integrator time is >= `tCoverTdbS`; every accepted step is copied into the ring
   * and handed to `onPush` (the Worker forwards it to the shards). The step sequence depends only on the state.
   */
  advanceToCover(tCoverTdbS: number, onPush: (entry: RingEntry) => void): void {
    while (this.integrator.timeTdbS < tCoverTdbS) this.stepOnce(onPush);
  }

  /**
   * One natural step, copied into the ring and handed to `onPush`. Lets the Worker integrate ahead in slices
   * (pre-integration of the next block while the shards work, A14): the step sequence is the one of `advanceToCover`,
   * whatever the slicing, since each step depends only on the state.
   */
  stepOnce(onPush: (entry: RingEntry) => void): void {
    const it = this.integrator;
    const resume = this.keepResume ? it.snapshot() : null;
    it.step();
    onPush(this.ring.push(it.livePolynomial(), resume));
  }

  /**
   * Hard synchronisation of the massive side at `tCutTdbS`: afterwards the integrator is exactly there and the
   * ring ends there. The natural step that contains `tCutTdbS` is replaced by the steps of `stepToward` (cut step,
   * possibly preceded by a half step), whether or not it had already been produced: the result is a function of
   * the state before that step only, hence independent of how far the massive side had run ahead.
   * `onTruncate(t0)` is called with the start of the first replaced entry (when entries are dropped), then
   * `onPush` for each new entry. Throws if `tCutTdbS` is before the ring or the resume state is not kept.
   */
  cutAt(tCutTdbS: number, onTruncate: (t0TdbS: number) => void, onPush: (entry: RingEntry) => void): void {
    const it = this.integrator;
    const ring = this.ring;
    if (!Number.isFinite(tCutTdbS)) throw new RangeError("cut time must be finite");
    // Nothing produced and already there (hard synchronisation at the epoch): nothing to cut.
    if (ring.length === 0 && it.timeTdbS === tCutTdbS) return;
    // The entry of the natural step that contains the cut: the first one whose end is at or after it.
    let idx = -1;
    for (let k = 0; k < ring.length; k++) {
      const e = ring.entry(k);
      const end = k + 1 < ring.length ? ring.entry(k + 1).t0TdbS : e.t0TdbS + e.dtS;
      if (end >= tCutTdbS) {
        idx = k;
        break;
      }
    }
    if (idx >= 0) {
      const entry = ring.entry(idx);
      if (!(tCutTdbS > entry.t0TdbS) && idx === 0) throw new RangeError(`cut time ${tCutTdbS} is not after the start of the ring (${ring.startTdbS})`);
      if (entry.resume === null) throw new Error("MassiveTrack: no resume state kept, cannot cut inside the produced span");
      it.restore(entry.resume);
      ring.truncateFrom(entry.t0TdbS);
      onTruncate(entry.t0TdbS);
    } else {
      // Not produced yet: take natural steps while they end strictly before the cut; the step that reaches it is undone and cut.
      for (;;) {
        const resume = it.snapshot();
        it.step();
        if (it.timeTdbS >= tCutTdbS) {
          it.restore(resume);
          break;
        }
        onPush(ring.push(it.livePolynomial(), this.keepResume ? resume : null));
      }
    }
    if (!(it.timeTdbS < tCutTdbS)) throw new RangeError(`cut time ${tCutTdbS} is not after the integration time ${it.timeTdbS}`);
    while (it.timeTdbS < tCutTdbS) {
      const resume = this.keepResume ? it.snapshot() : null;
      it.stepToward(tCutTdbS);
      onPush(ring.push(it.livePolynomial(), resume));
    }
  }

  /**
   * Start of the ring entry that `cutAt(tCutTdbS)` would replace (the first one whose end is at or after the cut), or
   * +Infinity if the cut lies beyond the ring (the replaced step has not been produced and starts after the ring end).
   */
  replacedStartTdbS(tCutTdbS: number): number {
    const ring = this.ring;
    for (let k = 0; k < ring.length; k++) {
      const e = ring.entry(k);
      const end = k + 1 < ring.length ? ring.entry(k + 1).t0TdbS : e.t0TdbS + e.dtS;
      if (end >= tCutTdbS) return e.t0TdbS;
    }
    return Number.POSITIVE_INFINITY;
  }

  /** Position and velocity of the massive bodies at `tTdbS` from the ring (dense output). RangeError outside it. */
  stateAtInto(tTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): void {
    this.ring.stateAtInto(tTdbS, positionOutM, velocityOutMPerS);
  }
}
