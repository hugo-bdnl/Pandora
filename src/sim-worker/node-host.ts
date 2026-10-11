/**
 * `WorkerHost` for Node `worker_threads` (headless runs: tests, throughput measurements, tools).
 * Same engine as the browser Worker; only the environment glue differs. Not imported by browser code.
 *
 * Scene URLs: "http(s)://..." are fetched; "/path" is read from `publicRoot` (default `public/` of the
 * repository, mirroring what the static server of the browser build exposes); anything else is a file path.
 */
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { Worker } from "node:worker_threads";
import type { MessagePort } from "node:worker_threads";
import type { FromWorkerMessage } from "../contracts/index.ts";
import type { ShardChannel, WorkerHost } from "./host.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

const DEFAULT_PUBLIC_ROOT = fileURLToPath(new URL("../../public", import.meta.url));

export function createNodeWorkerHost(parentPort: MessagePort, publicRoot: string = DEFAULT_PUBLIC_ROOT): WorkerHost {
  return {
    postToMain(message: FromWorkerMessage, transfer?: ArrayBuffer[]): void {
      parentPort.postMessage(message, transfer ?? []);
    },
    nowMs: () => performance.now(),
    timeOriginMs: () => performance.timeOrigin,
    yieldToEventLoop: () => new Promise<void>((resolve) => setImmediate(resolve)),
    setInterval(callback: () => void, periodMs: number): () => void {
      const id = setInterval(callback, periodMs);
      return () => clearInterval(id);
    },
    async loadSceneJson(url: string): Promise<unknown> {
      if (/^https?:\/\//.test(url)) {
        const response = await fetch(url);
        if (!response.ok) throw new Error(`HTTP ${response.status}`);
        return response.json();
      }
      const path = url.startsWith("/") ? `${publicRoot}${url}` : url;
      return JSON.parse(await readFile(path, "utf8"));
    },
    spawnShard(): ShardChannel {
      const worker = new Worker(new URL("./node-shard-entry.ts", import.meta.url));
      return {
        post: (message: ToShardMessage, transfer?: ArrayBuffer[]) => worker.postMessage(message, transfer ?? []),
        onMessage: (handler: (message: FromShardMessage) => void) => {
          worker.removeAllListeners("message");
          worker.on("message", handler);
        },
        onError: (handler: (error: Error) => void) => {
          worker.removeAllListeners("error");
          worker.on("error", handler);
        },
        terminate: () => {
          void worker.terminate();
        },
      };
    },
  };
}
