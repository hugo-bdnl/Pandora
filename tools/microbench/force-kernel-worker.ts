/**
 * Web Worker entry of the force-kernel micro-benchmark (CA-31 "Worker" column).
 *
 * From tests/perf (Vite): `new Worker(new URL("../../tools/microbench/force-kernel-worker.ts", import.meta.url), { type: "module" })`.
 * Post `{ type: "run", options?: BenchOptions }`; receive `{ type: "result", results: BenchResult[] }`.
 * Runs in a Worker so that the number reflects Worker execution, not the main thread.
 */
import { runForceKernelBench } from "./force-kernel-bench.ts";
import type { BenchOptions } from "./force-kernel-bench.ts";

interface WorkerScope {
  onmessage: ((event: { data: unknown }) => void) | null;
  postMessage(message: unknown): void;
}
const scope = globalThis as unknown as WorkerScope;

scope.onmessage = (event) => {
  const data = event.data as { type?: unknown; options?: BenchOptions } | null;
  if (data === null || typeof data !== "object" || data.type !== "run") return;
  scope.postMessage({ type: "result", results: runForceKernelBench(data.options ?? {}) });
};
