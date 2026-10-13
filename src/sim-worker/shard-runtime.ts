/**
 * Message handler of a particle-shard Worker (modes B and C of ADR-0009), independent of the host (Web Worker,
 * Node `worker_threads`, or the in-thread loopback of mode B): the entry file wires `handle` to the host's
 * message event and `post` to its `postMessage`. All physics is in `sim-core` (`ParticleShard`); this is only
 * the adapter.
 *
 * Slicing: given a `yieldToEventLoop`, a `block-run` is propagated in slices of about `SLICE_MS`, and the Worker yields
 * between slices so that the `shard-sample` / `block-retire` messages queued behind it are served within a slice, not after
 * the whole block (the frames of the validated block m are sampled while block m + 1 is computed, ADR-0009 rule 4).
 * The particles are independent, so the result does not depend on the slicing. Without it (mode B loopback) the block runs
 * to completion inside `handle`.
 */
import { ParticleShard } from "../sim-core/particles/particle-shard.ts";
import { SHARD_RECORD_SETS } from "./shard-protocol.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

export type ShardPost = (message: FromShardMessage, transfer?: ArrayBuffer[]) => void;

/** Target duration of a slice of a block, ms (latency of a sample request behind a running block). */
const SLICE_MS = 2;
/** Particles propagated between two looks at the clock. */
const PARTICLES_PER_CHECK = 16;

export class ShardRuntime {
  private shard: ParticleShard | null = null;
  private shardIndex = -1;
  private readonly post: ShardPost;
  private readonly nowMs: () => number;
  private readonly yieldToEventLoop: (() => Promise<void>) | null;
  private readonly blockQueue: Array<{ generation: number; blockIndex: number }> = [];
  private blockJobRunning = false;

  constructor(post: ShardPost, nowMs: () => number, yieldToEventLoop: (() => Promise<void>) | null = null) {
    this.post = post;
    this.nowMs = nowMs;
    this.yieldToEventLoop = yieldToEventLoop;
  }

  /** Handles one message from the simulation Worker; failures are reported as `shard-error`, never thrown. */
  handle(message: ToShardMessage): void {
    try {
      switch (message.type) {
        case "shard-init":
          this.init(message);
          break;
        case "ring-push": {
          const shard = this.requireShard();
          for (const packed of message.polynomials) shard.pushPacked(packed.slice());
          break;
        }
        case "block-run":
          if (this.yieldToEventLoop === null) {
            this.runBlockToCompletion(message.generation, message.blockIndex);
          } else {
            this.blockQueue.push({ generation: message.generation, blockIndex: message.blockIndex });
            if (!this.blockJobRunning) void this.pumpBlocks();
          }
          break;
        case "block-retire":
          this.requireShard().retireRecordsThrough(message.blockIndex);
          break;
        case "shard-sample":
          this.sample(message.generation, message.requestId, message.tTdbS);
          break;
        default:
          throw new TypeError(`unknown shard message ${String((message as { type?: unknown }).type)}`);
      }
    } catch (error) {
      this.post({ type: "shard-error", shardIndex: this.shardIndex, message: error instanceof Error ? error.message : String(error) });
    }
  }

  private init(message: Extract<ToShardMessage, { type: "shard-init" }>): void {
    this.shardIndex = message.shardIndex;
    this.shard = new ParticleShard({
      massiveCount: message.massiveCount,
      gmM3PerS2: message.gmM3PerS2,
      radiusM: message.radiusM,
      primaryIndex: message.primaryIndex,
      eps: message.eps,
      pn: message.pn,
      gridOriginTdbS: message.gridOriginTdbS,
      dtMaxS: message.dtMaxS,
      primaryPositionM: message.primaryPositionM,
      recordSets: SHARD_RECORD_SETS,
    });
    this.shard.load(message.positionM, message.velocityMPerS);
    this.post({ type: "shard-ready", shardIndex: this.shardIndex });
  }

  private requireShard(): ParticleShard {
    if (this.shard === null) throw new Error("shard used before shard-init");
    return this.shard;
  }

  /** Runs the queued blocks one after the other (several only if the Worker yields between slices). */
  private async pumpBlocks(): Promise<void> {
    this.blockJobRunning = true;
    try {
      for (let job = this.blockQueue.shift(); job !== undefined; job = this.blockQueue.shift()) {
        await this.runBlock(job.generation, job.blockIndex);
      }
    } catch (error) {
      this.blockQueue.length = 0;
      this.post({ type: "shard-error", shardIndex: this.shardIndex, message: error instanceof Error ? error.message : String(error) });
    } finally {
      this.blockJobRunning = false;
    }
  }

  /** No yielding available (loopback of mode B): the whole block inside the call. */
  private runBlockToCompletion(generation: number, blockIndex: number): void {
    const shard = this.requireShard();
    const counters = this.countersBefore(shard);
    const start = this.nowMs();
    shard.beginBlock(blockIndex);
    shard.advanceBlock(Number.MAX_SAFE_INTEGER);
    this.report(generation, blockIndex, this.nowMs() - start, counters);
  }

  private async runBlock(generation: number, blockIndex: number): Promise<void> {
    const shard = this.requireShard();
    const counters = this.countersBefore(shard);
    let computeMs = 0;
    shard.beginBlock(blockIndex);
    for (let done = false; !done; ) {
      const start = this.nowMs();
      const sliceEnd = start + SLICE_MS;
      do done = shard.advanceBlock(PARTICLES_PER_CHECK);
      while (!done && this.nowMs() < sliceEnd);
      computeMs += this.nowMs() - start;
      if (!done) await this.yieldToEventLoop!();
    }
    this.report(generation, blockIndex, computeMs, counters);
  }

  private countersBefore(shard: ParticleShard): { evals: number; steps: number; iterations: number } {
    return { evals: shard.forceEvalCount, steps: shard.stepCount, iterations: shard.iterationCount };
  }

  private report(generation: number, blockIndex: number, computeMs: number, before: { evals: number; steps: number; iterations: number }): void {
    const shard = this.requireShard();
    this.post({
      type: "block-report",
      generation,
      blockIndex,
      shardIndex: this.shardIndex,
      computeMs,
      particleEvals: shard.forceEvalCount - before.evals,
      particleSteps: shard.stepCount - before.steps,
      iterations: shard.iterationCount - before.iterations,
    });
  }

  private sample(generation: number, requestId: number, tTdbS: number): void {
    const shard = this.requireShard();
    const start = this.nowMs();
    const positionM = new Float64Array(3 * shard.particleCount);
    shard.sampleInto(tTdbS, positionM, 0);
    this.post(
      { type: "shard-samples", generation, shardIndex: this.shardIndex, requestId, computeMs: this.nowMs() - start, positionM },
      [positionM.buffer as ArrayBuffer],
    );
  }
}
