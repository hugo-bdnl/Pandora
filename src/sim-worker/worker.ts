/**
 * Entry of the simulation Worker (browser). The main thread starts it with
 * `new Worker(new URL("../sim-worker/worker.ts", import.meta.url), { type: "module" })` and speaks the
 * I1 protocol of `src/contracts` (init, demand, setClock, release / ready, frame, stats, error).
 * All logic is in `engine.ts`.
 */
import { SimWorkerEngine } from "./engine.ts";
import { createWebWorkerHost } from "./web-host.ts";

const scope = self as unknown as {
  postMessage(message: unknown, transfer: Transferable[]): void;
  onmessage: ((event: MessageEvent) => void) | null;
};
const engine = new SimWorkerEngine(createWebWorkerHost(scope));
scope.onmessage = (event: MessageEvent) => engine.handleMessage(event.data);
