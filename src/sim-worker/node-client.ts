/**
 * Main-thread side of a Node-hosted simulation Worker: starts `node-entry.ts` in a `worker_threads`
 * Worker and exposes the I1 message channel. For tests, tools and throughput measurements; the browser
 * uses `new Worker(.../worker.ts)` and `src/bridge` instead.
 */
import { Worker } from "node:worker_threads";
import type { FromWorkerMessage, ToWorkerMessage } from "../contracts/index.ts";

export interface NodeSimWorker {
  post(message: ToWorkerMessage, transfer?: ArrayBuffer[]): void;
  /** Handler for every message from the Worker (replaces the previous one). */
  onMessage(handler: (message: FromWorkerMessage) => void): void;
  onError(handler: (error: Error) => void): void;
  /** Terminates the Worker; its particle shards are terminated with it. */
  terminate(): Promise<number>;
}

export function startNodeSimWorker(options: { publicRoot?: string } = {}): NodeSimWorker {
  const worker = new Worker(new URL("./node-entry.ts", import.meta.url), { workerData: { publicRoot: options.publicRoot } });
  return {
    post: (message, transfer) => worker.postMessage(message, transfer ?? []),
    onMessage: (handler) => {
      worker.removeAllListeners("message");
      worker.on("message", handler);
    },
    onError: (handler) => {
      worker.removeAllListeners("error");
      worker.on("error", handler);
    },
    terminate: () => worker.terminate(),
  };
}
