/** Entry of a particle-shard Worker under Node `worker_threads` (mode C), started by `node-host.ts`. */
import { parentPort } from "node:worker_threads";
import { ShardRuntime } from "./shard-runtime.ts";
import type { ToShardMessage } from "./shard-protocol.ts";

if (parentPort === null) throw new Error("node-shard-entry.ts must run inside a worker thread");
const port = parentPort;
const runtime = new ShardRuntime(
  (message, transfer) => port.postMessage(message, transfer ?? []),
  () => performance.now(),
  () => new Promise<void>((resolve) => setImmediate(resolve)),
);
port.on("message", (message: ToShardMessage) => runtime.handle(message));
