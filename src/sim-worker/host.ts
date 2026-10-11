/**
 * What the simulation engine needs from its environment (Web Worker, Node `worker_threads`, or a test
 * harness). Keeps `engine.ts` free of any global (`self`, `postMessage`, `fetch`, `performance`).
 */
import type { FromWorkerMessage } from "../contracts/index.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

/** Channel to one particle-shard Worker (mode C). */
export interface ShardChannel {
  post(message: ToShardMessage, transfer?: ArrayBuffer[]): void;
  /** Registers the (single) handler of messages coming back from the shard. */
  onMessage(handler: (message: FromShardMessage) => void): void;
  /** Registers the (single) handler of fatal shard errors. */
  onError(handler: (error: Error) => void): void;
  terminate(): void;
}

export interface WorkerHost {
  /** Sends a protocol message to the main thread; buffers in `transfer` are moved, not copied. */
  postToMain(message: FromWorkerMessage, transfer?: ArrayBuffer[]): void;
  /** Monotonic clock, ms (`performance.now()`). */
  nowMs(): number;
  /** Epoch of `nowMs`, ms since the Unix epoch (`performance.timeOrigin`). */
  timeOriginMs(): number;
  /** Resolves on a later macrotask so that pending messages are delivered (no timer clamping). */
  yieldToEventLoop(): Promise<void>;
  /** Periodic callback; returns the cancel function. */
  setInterval(callback: () => void, periodMs: number): () => void;
  /** Fetches and parses the scene JSON at `url` (same origin in the browser). Rejects on failure. */
  loadSceneJson(url: string): Promise<unknown>;
  /** Starts particle-shard Worker number `shardIndex` (0-based). Only called in mode C. */
  spawnShard(shardIndex: number): ShardChannel;
}
