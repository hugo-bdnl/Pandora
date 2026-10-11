/**
 * Message handler of a particle-shard Worker (mode C of ADR-0008), independent of the host (Web Worker
 * or Node `worker_threads`): the entry file wires `handle` to the host's message event and `post` to
 * its `postMessage`. All physics is in `sim-core` (`ParticleShard`); this is only the adapter.
 */
import { ParticleShard } from "../sim-core/particles/particle-shard.ts";
import { unpackPolynomial } from "./shard-protocol.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

export type ShardPost = (message: FromShardMessage, transfer?: ArrayBuffer[]) => void;

export class ShardRuntime {
  private shard: ParticleShard | null = null;
  private shardIndex = -1;
  private readonly post: ShardPost;
  private readonly nowMs: () => number;
  private evals = 0;
  private steps = 0;
  private iterations = 0;

  constructor(post: ShardPost, nowMs: () => number) {
    this.post = post;
    this.nowMs = nowMs;
  }

  /** Handles one message from the simulation Worker; failures are reported as `shard-error`, never thrown. */
  handle(message: ToShardMessage): void {
    try {
      switch (message.type) {
        case "shard-init":
          this.init(message);
          break;
        case "shard-step":
          this.step(message.stepId, message.packedPolynomial);
          break;
        case "shard-sample":
          this.sample(message.requestId, message.tTdbS);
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
      primaryIndex: message.primaryIndex,
      eps: message.eps,
      pn: message.pn,
    });
    this.shard.load(message.positionM, message.velocityMPerS);
    this.evals = 0;
    this.steps = 0;
    this.iterations = 0;
    this.post({ type: "shard-ready", shardIndex: this.shardIndex });
  }

  private requireShard(): ParticleShard {
    if (this.shard === null) throw new Error("shard used before shard-init");
    return this.shard;
  }

  private step(stepId: number, packed: Float64Array): void {
    const shard = this.requireShard();
    const start = this.nowMs();
    shard.advanceMassiveStep(unpackPolynomial(packed));
    const computeMs = this.nowMs() - start;
    const report = {
      type: "shard-report" as const,
      shardIndex: this.shardIndex,
      stepId,
      computeMs,
      particleEvals: shard.forceEvalCount - this.evals,
      particleSteps: shard.stepCount - this.steps,
      iterations: shard.iterationCount - this.iterations,
    };
    this.evals = shard.forceEvalCount;
    this.steps = shard.stepCount;
    this.iterations = shard.iterationCount;
    this.post(report);
  }

  private sample(requestId: number, tTdbS: number): void {
    const shard = this.requireShard();
    const start = this.nowMs();
    const positionM = new Float64Array(3 * shard.particleCount);
    shard.sampleInto(tTdbS, positionM, 0);
    this.post({ type: "shard-samples", shardIndex: this.shardIndex, requestId, computeMs: this.nowMs() - start, positionM }, [positionM.buffer]);
  }
}
