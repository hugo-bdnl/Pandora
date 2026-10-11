/**
 * PresentationClock (sequences.md section 2): presented simulation time = anchor + warp x elapsed real
 * time, never beyond the latest frame received. When the Worker is late the clock slows down instead of
 * jumping or blocking, and the event is counted (clamp counter, measurement of P2 / CA-33: must be 0).
 *
 * The render clock never cuts a physics step: it only chooses what to display.
 */

/** A real-time gap longer than this (hidden tab, debugger) is not integrated into simulated time. */
const MAX_REAL_STEP_S = 0.25;

export class PresentationClock {
  private tPresentTdbS: number;
  private lastNowMs = Number.NaN;
  private warpSimSPerRealS: number;
  private clamps = 0;
  private gapLosses = 0;
  private paused = false;

  constructor(t0TdbS: number, warpSimSPerRealS: number) {
    this.tPresentTdbS = t0TdbS;
    this.warpSimSPerRealS = warpSimSPerRealS;
  }

  get timeTdbS(): number {
    return this.tPresentTdbS;
  }

  /** Number of ticks where presented time was held back by a late Worker. */
  get clampCount(): number {
    return this.clamps;
  }

  /** Ticks where a real-time gap above 250 ms was dropped from simulated time (time lost, not caught up). */
  get gapLossCount(): number {
    return this.gapLosses;
  }

  get warp(): number {
    return this.warpSimSPerRealS;
  }

  get isPaused(): boolean {
    return this.paused;
  }

  setWarp(warpSimSPerRealS: number): void {
    this.warpSimSPerRealS = warpSimSPerRealS;
  }

  setPaused(paused: boolean): void {
    this.paused = paused;
  }

  /** Marks `nowMs` as the origin of elapsed real time (call when the first frames are available). */
  start(nowMs: number): void {
    this.lastNowMs = nowMs;
  }

  /**
   * Advances to `nowMs` and returns the presented time. `latestFrameTdbS` is the time of the newest
   * frame received (the clock never goes past it).
   */
  tick(nowMs: number, latestFrameTdbS: number): number {
    if (Number.isNaN(this.lastNowMs)) this.lastNowMs = nowMs;
    const rawDtS = Math.max(0, (nowMs - this.lastNowMs) / 1000);
    const dtRealS = Math.min(MAX_REAL_STEP_S, rawDtS);
    this.lastNowMs = nowMs;
    if (this.paused || this.warpSimSPerRealS === 0) return this.tPresentTdbS;
    if (rawDtS > MAX_REAL_STEP_S) this.gapLosses++;
    const proposed = this.tPresentTdbS + this.warpSimSPerRealS * dtRealS;
    if (proposed > latestFrameTdbS) {
      // Never move backwards if a purge made the newest frame older than the presented time.
      this.tPresentTdbS = Math.max(this.tPresentTdbS, latestFrameTdbS);
      this.clamps++;
    } else {
      this.tPresentTdbS = proposed;
    }
    return this.tPresentTdbS;
  }
}
