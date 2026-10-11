/**
 * Frame sampling grid of the simulation Worker (docs/architecture/sequences.md section 2.1).
 *
 * Frames lie on a fixed grid in simulated time, t_k = tGrid + k * delta with delta = warp / frameRateHz
 * (s TDB). `tGrid` is T0 at start, then the instant of the last emitted frame at every warp change;
 * the frame k = 0 of a grid is the already-emitted anchor, so production resumes at k = 1. The grid
 * does not depend on when `demand` messages arrive (rule 1): t_k is computed, never accumulated.
 *
 * Pure bookkeeping: no clock, no Worker API.
 */
export class FrameGrid {
  private tGridTdbS: number;
  private warpSimSPerRealS = 0;
  private nextIndex = 1;
  private readonly frameRateHz: number;

  constructor(t0TdbS: number, frameRateHz: number) {
    if (!Number.isFinite(t0TdbS)) throw new RangeError("t0TdbS must be finite");
    if (!(Number.isFinite(frameRateHz) && frameRateHz > 0)) throw new RangeError("frameRateHz must be finite and > 0");
    this.frameRateHz = frameRateHz;
    this.tGridTdbS = t0TdbS;
  }

  /** Current spacing delta, s TDB (0 while paused / warp = 0: no production). */
  get deltaS(): number {
    return this.warpSimSPerRealS / this.frameRateHz;
  }

  get warp(): number {
    return this.warpSimSPerRealS;
  }

  /**
   * Applies a warp. A change of value re-anchors the grid at the last emitted frame instant
   * (`lastEmittedTdbS`); an unchanged warp leaves the grid untouched. Warp must be finite and >= 0.
   */
  setWarp(warpSimSPerRealS: number, lastEmittedTdbS: number): void {
    if (!(Number.isFinite(warpSimSPerRealS) && warpSimSPerRealS >= 0)) throw new RangeError("warp must be finite and >= 0");
    if (warpSimSPerRealS === this.warpSimSPerRealS) return;
    this.warpSimSPerRealS = warpSimSPerRealS;
    this.tGridTdbS = lastEmittedTdbS;
    this.nextIndex = 1;
  }

  /** Instant of the next frame to produce, or null when delta = 0. */
  nextTimeTdbS(): number | null {
    const delta = this.deltaS;
    return delta > 0 ? this.tGridTdbS + this.nextIndex * delta : null;
  }

  /** Marks the frame returned by `nextTimeTdbS` as produced. */
  advance(): void {
    this.nextIndex++;
  }

  /** Production target for a presented time: emit every t_k <= target (rule 2). */
  targetTdbS(tPresentTdbS: number, leadFrames: number): number {
    return tPresentTdbS + leadFrames * this.deltaS;
  }
}
