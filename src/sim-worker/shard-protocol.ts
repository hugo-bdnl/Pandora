/**
 * Internal protocol between the simulation Worker (massive bodies) and the particle-shard Workers of
 * modes B and C (ADR-0009 rule 8). Not part of `contracts` (I1): it never crosses to the main thread.
 *
 * Per block of dt_max (32 d) the simulation Worker posts `ring-push` with the polynomials of the massive steps
 * produced since the previous block (the ring of every shard is fed from this alone), then `block-run`. The
 * shard propagates its particles through the block and answers `block-report`. For every frame instant inside
 * a validated block the Worker posts `shard-sample` and the shard answers `shard-samples`. The shard keeps the
 * dense-output records of the last `SHARD_RECORD_SETS` blocks (the blocks being sampled and the one in flight, ADR-0009
 * rule 4: `block-run(m + 1)` starts as soon as `m` is validated); the Worker frees a block with `block-retire` once no
 * frame of it can be requested any more. Messages of one direction are processed
 * in order. Every message carries the generation; a message of another generation is ignored (the engine of the
 * prototype stays in generation 0: rollbacks and events are outside the prototype, spec 001 section 11).
 *
 * Mode B uses exactly the same messages with one shard in the same thread (`LoopbackShardChannel`): B == C(k = 1).
 */
export { packedPolynomialLength, packPolynomial, unpackPolynomial } from "../sim-core/particles/polynomial-ring.ts";

export interface ShardInitMessage {
  readonly type: "shard-init";
  readonly shardIndex: number;
  readonly massiveCount: number;
  readonly gmM3PerS2: Float64Array;
  readonly radiusM: Float64Array;
  readonly primaryIndex: number;
  /** Position of the primary at the grid origin (3 floats), for the heliocentric distance of the first trial step. */
  readonly primaryPositionM: Float64Array;
  readonly eps: number;
  readonly pn: boolean;
  /** Origin t_g of the block grid (the epoch) and block length, s. */
  readonly gridOriginTdbS: number;
  readonly dtMaxS: number;
  /** Initial states of the particles owned by this shard. */
  readonly positionM: Float64Array;
  readonly velocityMPerS: Float64Array;
}

export interface RingPushMessage {
  readonly type: "ring-push";
  readonly generation: number;
  /** Packed polynomials (`packPolynomial` layout), in time order, contiguous with the ring. */
  readonly polynomials: readonly Float64Array[];
}

export interface BlockRunMessage {
  readonly type: "block-run";
  readonly generation: number;
  /** Block [t_g + m dt_max, t_g + (m + 1) dt_max). */
  readonly blockIndex: number;
}

export interface BlockRetireMessage {
  readonly type: "block-retire";
  readonly generation: number;
  /** Frees the dense-output records of every block up to and including this one. */
  readonly blockIndex: number;
}

export interface ShardSampleMessage {
  readonly type: "shard-sample";
  readonly generation: number;
  /** Echoed in the answer (the frame sequence number). */
  readonly requestId: number;
  readonly tTdbS: number;
}

export type ToShardMessage = ShardInitMessage | RingPushMessage | BlockRunMessage | BlockRetireMessage | ShardSampleMessage;

/** Blocks whose dense-output records a shard keeps: two being sampled plus the block in flight. */
export const SHARD_RECORD_SETS = 3;

export interface ShardReadyMessage {
  readonly type: "shard-ready";
  readonly shardIndex: number;
}

export interface BlockReportMessage {
  readonly type: "block-report";
  readonly generation: number;
  readonly blockIndex: number;
  readonly shardIndex: number;
  /** Wall-clock time spent in the block, ms. */
  readonly computeMs: number;
  /** Single-particle force evaluations / accepted sub-steps / corrector iterations during this block. */
  readonly particleEvals: number;
  readonly particleSteps: number;
  readonly iterations: number;
}

export interface ShardSamplesMessage {
  readonly type: "shard-samples";
  readonly generation: number;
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

export type FromShardMessage = ShardReadyMessage | BlockReportMessage | ShardSamplesMessage | ShardErrorMessage;
