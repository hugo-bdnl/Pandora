/**
 * Entry of the simulation Worker under Node `worker_threads`. Start it with
 * `new Worker(new URL("./node-entry.ts", import.meta.url), { workerData: { publicRoot } })` or through
 * `startNodeSimWorker` (node-client.ts). Same I1 protocol as the browser Worker.
 */
import { parentPort, workerData } from "node:worker_threads";
import { SimWorkerEngine } from "./engine.ts";
import { createNodeWorkerHost } from "./node-host.ts";

if (parentPort === null) throw new Error("node-entry.ts must run inside a worker thread");
const publicRoot = (workerData as { publicRoot?: string } | null)?.publicRoot;
const engine = new SimWorkerEngine(publicRoot === undefined ? createNodeWorkerHost(parentPort) : createNodeWorkerHost(parentPort, publicRoot));
parentPort.on("message", (message: unknown) => engine.handleMessage(message));
