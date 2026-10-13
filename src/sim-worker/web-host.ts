/**
 * `WorkerHost` for a Web Worker (the browser). Uses only Worker-scope APIs: `postMessage`, `fetch`,
 * `performance`, `MessageChannel`, `setInterval`, and nested `Worker`s for the particle shards (mode C).
 */
import type { FromWorkerMessage } from "../contracts/index.ts";
import type { ShardChannel, WorkerHost } from "./host.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

/** Minimal view of the Worker global scope used here (avoids depending on DOM vs WebWorker lib typings). */
export interface WorkerScopeLike {
  postMessage(message: unknown, transfer: Transferable[]): void;
}

export function createWebWorkerHost(scope: WorkerScopeLike): WorkerHost {
  // MessageChannel yields without the 4 ms clamp of nested setTimeout calls.
  const channel = new MessageChannel();
  // FIFO of resolvers, one per posted message: the production loop and the loopback shard of mode B yield concurrently.
  const pendingYields: Array<() => void> = [];
  channel.port1.onmessage = () => pendingYields.shift()?.();
  return {
    postToMain(message: FromWorkerMessage, transfer?: ArrayBuffer[]): void {
      scope.postMessage(message, transfer ?? []);
    },
    nowMs: () => performance.now(),
    timeOriginMs: () => performance.timeOrigin,
    yieldToEventLoop(): Promise<void> {
      return new Promise<void>((resolve) => {
        pendingYields.push(resolve);
        channel.port2.postMessage(0);
      });
    },
    setInterval(callback: () => void, periodMs: number): () => void {
      const id = setInterval(callback, periodMs);
      return () => clearInterval(id);
    },
    async loadSceneJson(url: string): Promise<unknown> {
      const response = await fetch(url);
      if (!response.ok) throw new Error(`HTTP ${response.status} ${response.statusText}`);
      return response.json();
    },
    spawnShard(shardIndex: number): ShardChannel {
      const worker = new Worker(new URL("./shard-worker.ts", import.meta.url), { type: "module", name: `particle-shard-${shardIndex}` });
      return {
        post: (message: ToShardMessage, transfer?: ArrayBuffer[]) => worker.postMessage(message, transfer ?? []),
        onMessage: (handler: (message: FromShardMessage) => void) => {
          worker.onmessage = (event: MessageEvent<FromShardMessage>) => handler(event.data);
        },
        onError: (handler: (error: Error) => void) => {
          worker.onerror = (event: ErrorEvent) => handler(new Error(event.message || "shard worker error"));
        },
        terminate: () => worker.terminate(),
      };
    },
  };
}
