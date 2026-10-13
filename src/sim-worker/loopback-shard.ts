/**
 * In-thread shard channel of mode B (ADR-0009 rule 8: B == C with k = 1). The shard is the same `ShardRuntime`
 * (hence the same `ParticleShard`) that runs in a Worker in mode C and speaks the same protocol; only the
 * transport differs: a message is handled synchronously by `post` (the compute happens inside it, on the
 * simulation Worker thread), the answers are delivered on a microtask so that the engine never re-enters itself. A
 * block is propagated in slices with the host's `yieldToEventLoop` between them (the same slicing as a shard Worker),
 * so that the engine keeps emitting frames while the block of mode B is computed in the same thread.
 */
import { ShardRuntime } from "./shard-runtime.ts";
import type { ShardChannel } from "./host.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

export class LoopbackShardChannel implements ShardChannel {
  private handler: ((message: FromShardMessage) => void) | null = null;
  private terminated = false;
  private readonly runtime: ShardRuntime;

  constructor(nowMs: () => number, yieldToEventLoop: (() => Promise<void>) | null = null) {
    this.runtime = new ShardRuntime(
      (message) => {
        queueMicrotask(() => {
          if (!this.terminated) this.handler?.(message);
        });
      },
      nowMs,
      yieldToEventLoop,
    );
  }

  post(message: ToShardMessage): void {
    if (!this.terminated) this.runtime.handle(message);
  }

  onMessage(handler: (message: FromShardMessage) => void): void {
    this.handler = handler;
  }

  onError(): void {
    // Errors are reported as `shard-error` messages by the runtime; nothing can be thrown asynchronously here.
  }

  terminate(): void {
    this.terminated = true;
  }
}
