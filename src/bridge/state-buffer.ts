/**
 * Ordered window of received StateFrames. Keeps the frames that bracket the presented time and hands
 * back older buffers so the caller can release them to the Worker pool (ADR-0007, no allocation in
 * steady state beyond small bookkeeping).
 */

export interface BufferedFrame {
  readonly tTdbS: number;
  readonly sequence: number;
  readonly sentAtMs: number;
  readonly buffer: ArrayBuffer;
  readonly data: Float64Array;
}

export interface FrameBracket {
  readonly a: BufferedFrame;
  readonly b: BufferedFrame;
}

export class StateBuffer {
  private readonly frames: BufferedFrame[] = [];
  private readonly consumed: ArrayBuffer[] = [];

  get length(): number {
    return this.frames.length;
  }

  /** Time of the most recent frame, or NaN when empty. */
  get latestTimeTdbS(): number {
    return this.frames.length === 0 ? Number.NaN : this.frames[this.frames.length - 1].tTdbS;
  }

  /**
   * Appends a frame. Times must strictly increase; otherwise the frame is rejected (returns false) and
   * the caller must release its buffer.
   */
  push(frame: BufferedFrame): boolean {
    if (this.frames.length > 0 && !(frame.tTdbS > this.latestTimeTdbS)) return false;
    this.frames.push(frame);
    return true;
  }

  /**
   * Returns the frames with `a.tTdbS <= tS <= b.tTdbS` (adjacent) or null when the window cannot bracket
   * `tS`. A single frame exactly at `tS` brackets itself. Frames older than `a` move to the consumed list.
   */
  bracket(tS: number): FrameBracket | null {
    const n = this.frames.length;
    if (n === 0 || tS < this.frames[0].tTdbS) return null;
    let lower = 0;
    while (lower + 1 < n && this.frames[lower + 1].tTdbS <= tS) lower++;
    if (lower + 1 >= n) {
      const last = this.frames[lower];
      if (last.tTdbS !== tS) return null;
      this.dropBefore(lower);
      return { a: last, b: last };
    }
    this.dropBefore(lower);
    return { a: this.frames[0], b: this.frames[1] };
  }

  /** Moves the buffers consumed since the last call into `into` and forgets them. Returns `into`. */
  takeConsumed(into: ArrayBuffer[]): ArrayBuffer[] {
    for (let i = 0; i < this.consumed.length; i++) into.push(this.consumed[i]);
    this.consumed.length = 0;
    return into;
  }

  /** Empties the window; all buffers become consumed (e.g. after a layout change). */
  clear(): void {
    for (const f of this.frames) this.consumed.push(f.buffer);
    this.frames.length = 0;
  }

  private dropBefore(index: number): void {
    for (let i = 0; i < index; i++) this.consumed.push(this.frames[i].buffer);
    if (index > 0) this.frames.splice(0, index);
  }
}
