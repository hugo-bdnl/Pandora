/**
 * Ring of the polynomials of the accepted massive steps (ADR-0009 rule 1; schema 2.2). Pure data structure:
 * ordered, contiguous entries, each a private COPY (packed layout, `packPolynomial`) of the dense output
 * of one massive step. Used by the massive side (frames, rollback) and by every particle shard (reads the
 * massive bodies at its sub-step nodes).
 *
 * Capacity is not a parameter of any result: the ring only keeps what is asked of it (`dropBefore`); a result
 * never depends on how many entries it holds (ADR-0009 rule 9, tested). Times in entries are absolute TDB,
 * but every lookup used by the particle scheme is done in times RELATIVE to the grid origin t_g, because the
 * ulp of an absolute TDB time near J2000 + 100 yr is 4.8e-7 s (schema 2.2: error on a node time <= 1 us).
 * The subtraction `t0 - t_g` of two nearby doubles is exact.
 */
import type { MassiveStepPolynomial } from "../../contracts/index.ts";
import type { IntegratorSnapshot } from "../integrators/integrator.ts";

/** Floats of a packed polynomial for `bodyCount` bodies: t0, dt, bodyCount, then x0, v0, a0 (3n each) and b (21n). */
export function packedPolynomialLength(bodyCount: number): number {
  return 3 + 30 * bodyCount;
}

/** Packs a polynomial into `out` (length >= `packedPolynomialLength`) and returns it. */
export function packPolynomial(poly: MassiveStepPolynomial, out: Float64Array): Float64Array {
  const n3 = 3 * poly.bodyCount;
  if (out.length < packedPolynomialLength(poly.bodyCount)) throw new RangeError("packing buffer too short");
  out[0] = poly.t0TdbS;
  out[1] = poly.dtS;
  out[2] = poly.bodyCount;
  out.set(poly.positionM.subarray(0, n3), 3);
  out.set(poly.velocityMPerS.subarray(0, n3), 3 + n3);
  out.set(poly.accelerationMPerS2.subarray(0, n3), 3 + 2 * n3);
  out.set(poly.b.subarray(0, 7 * n3), 3 + 3 * n3);
  return out;
}

/** Views a packed polynomial as a `MassiveStepPolynomial` (no copy). Throws RangeError on an inconsistent buffer. */
export function unpackPolynomial(packed: Float64Array): MassiveStepPolynomial {
  const bodyCount = packed[2];
  if (bodyCount === undefined || !Number.isInteger(bodyCount) || bodyCount < 0 || packed.length < packedPolynomialLength(bodyCount)) {
    throw new RangeError("packed polynomial is inconsistent");
  }
  const n3 = 3 * bodyCount;
  return {
    t0TdbS: packed[0]!,
    dtS: packed[1]!,
    bodyCount,
    positionM: packed.subarray(3, 3 + n3),
    velocityMPerS: packed.subarray(3 + n3, 3 + 2 * n3),
    accelerationMPerS2: packed.subarray(3 + 2 * n3, 3 + 3 * n3),
    b: packed.subarray(3 + 3 * n3, 3 + 10 * n3),
  };
}

export interface RingEntry {
  readonly t0TdbS: number;
  readonly dtS: number;
  /** Private copy, `packPolynomial` layout. */
  readonly packed: Float64Array;
  /** Views on `packed`. */
  readonly poly: MassiveStepPolynomial;
  /** Encounter shells of the massive bodies at the start of this step, filled lazily by the particle shard (3 per body). */
  shells: Float64Array | null;
  /** Complete state of the massive integrator BEFORE this step (resume state, ADR-0009 rule 1), if the producer keeps it. */
  readonly resume: IntegratorSnapshot | null;
}

/** Tolerance on the end of the last entry, s: a node of a sub-step ending on the end of a cut step may exceed it by rounding. */
const END_TOLERANCE_S = 1e-3;

export class PolynomialRing {
  readonly bodyCount: number;
  private entries: RingEntry[] = [];

  constructor(bodyCount: number) {
    if (!Number.isInteger(bodyCount) || bodyCount < 0) throw new RangeError("bodyCount must be an integer >= 0");
    this.bodyCount = bodyCount;
  }

  get length(): number {
    return this.entries.length;
  }

  entry(index: number): RingEntry {
    const e = this.entries[index];
    if (e === undefined) throw new RangeError(`ring index ${index} out of range`);
    return e;
  }

  /** Start of the oldest entry, s TDB (NaN if empty). */
  get startTdbS(): number {
    return this.entries.length === 0 ? Number.NaN : this.entries[0]!.t0TdbS;
  }

  /** End of the newest entry, s TDB (NaN if empty). */
  get endTdbS(): number {
    const e = this.entries[this.entries.length - 1];
    return e === undefined ? Number.NaN : e.t0TdbS + e.dtS;
  }

  /** Copies `poly` at the end of the ring. The step must start where the previous one ends (1e-3 s). */
  push(poly: MassiveStepPolynomial, resume: IntegratorSnapshot | null = null): RingEntry {
    return this.pushPacked(packPolynomial(poly, new Float64Array(packedPolynomialLength(poly.bodyCount))), resume);
  }

  /** Same for an already packed polynomial; the ring takes ownership of `packed` (pass a copy if it is reused). */
  pushPacked(packed: Float64Array, resume: IntegratorSnapshot | null = null): RingEntry {
    const poly = unpackPolynomial(packed);
    if (poly.bodyCount !== this.bodyCount) throw new RangeError("polynomial body count differs from the ring");
    if (!(poly.dtS > 0)) throw new RangeError("polynomial step must be > 0");
    const end = this.endTdbS;
    if (this.entries.length > 0 && !(Math.abs(poly.t0TdbS - end) <= END_TOLERANCE_S)) {
      throw new RangeError(`polynomial starting at ${poly.t0TdbS} does not follow the ring end ${end}`);
    }
    const entry: RingEntry = { t0TdbS: poly.t0TdbS, dtS: poly.dtS, packed, poly, shells: null, resume };
    this.entries.push(entry);
    return entry;
  }

  /**
   * Index of the entry with `t0_k <= t < t0_k + dt_k` (absolute time); the last entry includes its end. -1 if
   * `t` is before the oldest entry or after the end. Binary search on t0.
   */
  indexAt(tTdbS: number): number {
    const last = this.entries.length - 1;
    if (last < 0 || !(this.entries[0]!.t0TdbS <= tTdbS)) return -1;
    let lo = 0;
    let hi = last;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (this.entries[mid]!.t0TdbS <= tTdbS) lo = mid;
      else hi = mid - 1;
    }
    return lo === last && tTdbS > this.endTdbS ? -1 : lo;
  }

  /**
   * Same in times relative to the grid origin: finds the entry with `(t0_k - tg) <= tRel`, and the
   * dimensionless time `h` in it, `h = (tRel - (t0_k - tg)) / dt_k`. Throws RangeError if `tRel` is not covered.
   */
  locateRel(tRelS: number, tgTdbS: number): { index: number; h: number } {
    const lo = this.indexAtRel(tRelS, tgTdbS);
    const e = this.entries[lo]!;
    return { index: lo, h: this.hAtRel(tRelS, tgTdbS, e) };
  }

  /**
   * Allocation-free part of `locateRel`: index of the entry with `(t0_k - tg) <= tRel` (binary search). Throws
   * RangeError before the ring; the end is checked by `hAtRel`.
   */
  indexAtRel(tRelS: number, tgTdbS: number): number {
    const last = this.entries.length - 1;
    if (last < 0) throw new RangeError("the polynomial ring is empty");
    if (!(this.entries[0]!.t0TdbS - tgTdbS <= tRelS)) {
      throw new RangeError(`t_rel=${tRelS} is before the ring (starts at ${this.entries[0]!.t0TdbS - tgTdbS})`);
    }
    let lo = 0;
    let hi = last;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (this.entries[mid]!.t0TdbS - tgTdbS <= tRelS) lo = mid;
      else hi = mid - 1;
    }
    return lo;
  }

  /** Dimensionless time `(tRel - (t0 - tg)) / dt` in `entry`; RangeError if the last entry does not cover `tRel`. */
  hAtRel(tRelS: number, tgTdbS: number, entry: RingEntry): number {
    const h = (tRelS - (entry.t0TdbS - tgTdbS)) / entry.dtS;
    if (h > 1 + END_TOLERANCE_S / entry.dtS && entry === this.entries[this.entries.length - 1]) {
      throw new RangeError(`t_rel=${tRelS} is after the ring end ${entry.t0TdbS - tgTdbS + entry.dtS}`);
    }
    return h;
  }

  /** Position and velocity of all bodies at relative time `tRelS` (see `locateRel`) into the outputs; returns the entry index. */
  stateAtRelInto(tRelS: number, tgTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): number {
    const { index, h } = this.locateRel(tRelS, tgTdbS);
    evaluateEntryInto(this.entries[index]!.poly, Math.min(h, 1), positionOutM, velocityOutMPerS);
    return index;
  }

  /** Same at an absolute time (frames). RangeError if not covered. */
  stateAtInto(tTdbS: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): number {
    const index = this.indexAt(tTdbS);
    if (index < 0) throw new RangeError(`t=${tTdbS} is outside the ring [${this.startTdbS}, ${this.endTdbS}]`);
    const e = this.entries[index]!;
    evaluateEntryInto(e.poly, Math.min((tTdbS - e.t0TdbS) / e.dtS, 1), positionOutM, velocityOutMPerS);
    return index;
  }

  /** Removes the entries that end at or before `tTdbS` (the entry containing it stays). Returns how many. */
  dropBefore(tTdbS: number): number {
    let n = 0;
    while (n < this.entries.length - 1 && this.entries[n + 1]!.t0TdbS <= tTdbS) n++;
    if (n > 0) this.entries.splice(0, n);
    return n;
  }

  /** Removes the entries starting at or after `t0TdbS`. */
  truncateFrom(t0TdbS: number): void {
    let keep = this.entries.length;
    while (keep > 0 && this.entries[keep - 1]!.t0TdbS >= t0TdbS) keep--;
    this.entries.length = keep;
  }

  clear(): void {
    this.entries.length = 0;
  }
}

/**
 * Dense output (Rein & Spiegel 2015, eq. 6-7) of one entry at dimensionless time `h` (0..1) for all bodies,
 * into the first 3n entries of the outputs. Pure, allocation-free.
 */
export function evaluateEntryInto(p: MassiveStepPolynomial, h: number, positionOutM: Float64Array, velocityOutMPerS: Float64Array): void {
  const m = 3 * p.bodyCount;
  const dth = p.dtS * h;
  const b = p.b;
  for (let i = 0; i < m; i++) {
    const a0 = p.accelerationMPerS2[i]!;
    const b0 = b[i]!;
    const b1 = b[m + i]!;
    const b2 = b[2 * m + i]!;
    const b3 = b[3 * m + i]!;
    const b4 = b[4 * m + i]!;
    const b5 = b[5 * m + i]!;
    const b6 = b[6 * m + i]!;
    const vSeries = a0 + h * (b0 / 2 + h * (b1 / 3 + h * (b2 / 4 + h * (b3 / 5 + h * (b4 / 6 + h * (b5 / 7 + h * (b6 / 8)))))));
    const xSeries = a0 / 2 + h * (b0 / 6 + h * (b1 / 12 + h * (b2 / 20 + h * (b3 / 30 + h * (b4 / 42 + h * (b5 / 56 + h * (b6 / 72)))))));
    velocityOutMPerS[i] = p.velocityMPerS[i]! + dth * vSeries;
    positionOutM[i] = p.positionM[i]! + dth * (p.velocityMPerS[i]! + dth * xSeries);
  }
}
