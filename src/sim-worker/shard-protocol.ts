/**
 * Internal protocol between the simulation Worker (massive bodies) and the particle-shard Workers of
 * mode C (ADR-0008). Not part of `contracts` (I1): it never crosses to the main thread.
 *
 * Per accepted massive step the simulation Worker posts `shard-step` with the step polynomial packed in
 * one Float64Array, then, for every frame instant inside that step (or later, while it is still the last
 * step), `shard-sample`. Shards answer `shard-report` for a step (statistics; the "report" after which
 * the step counts as validated, ADR-0008) and `shard-samples` for a sample request. Messages of one
 * direction are processed in order, so a sample request always refers to the last step posted before it.
 */
import type { MassiveStepPolynomial } from "../contracts/index.ts";

export interface ShardInitMessage {
  readonly type: "shard-init";
  readonly shardIndex: number;
  readonly massiveCount: number;
  readonly gmM3PerS2: Float64Array;
  readonly primaryIndex: number;
  readonly eps: number;
  readonly pn: boolean;
  /** Initial states of the particles owned by this shard. */
  readonly positionM: Float64Array;
  readonly velocityMPerS: Float64Array;
}

export interface ShardStepMessage {
  readonly type: "shard-step";
  readonly stepId: number;
  /** `packPolynomial` layout. */
  readonly packedPolynomial: Float64Array;
}

export interface ShardSampleMessage {
  readonly type: "shard-sample";
  /** Echoed in the answer (the frame sequence number). */
  readonly requestId: number;
  readonly tTdbS: number;
}

export type ToShardMessage = ShardInitMessage | ShardStepMessage | ShardSampleMessage;

export interface ShardReadyMessage {
  readonly type: "shard-ready";
  readonly shardIndex: number;
}

export interface ShardReportMessage {
  readonly type: "shard-report";
  readonly shardIndex: number;
  readonly stepId: number;
  /** Wall-clock time spent in the step, ms. */
  readonly computeMs: number;
  /** Single-particle force evaluations / accepted sub-steps / corrector iterations during this step. */
  readonly particleEvals: number;
  readonly particleSteps: number;
  readonly iterations: number;
}

export interface ShardSamplesMessage {
  readonly type: "shard-samples";
  readonly shardIndex: number;
  readonly requestId: number;
  readonly computeMs: number;
  /** Interleaved positions of the shard's particles, transferred. */
  readonly positionM: Float64Array;
}

export interface ShardErrorMessage {
  readonly type: "shard-error";
  readonly shardIndex: number;
  readonly message: string;
}

export type FromShardMessage = ShardReadyMessage | ShardReportMessage | ShardSamplesMessage | ShardErrorMessage;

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
