/**
 * CLI of the force-kernel micro-benchmark (CA-31). Run with `npm run bench:kernel` (Node strips types).
 * Options: `--json` prints raw results as JSON; `--runs=N`; `--min-run-ms=N`;
 * `--worker` runs the benchmark inside a Node worker thread (`npm run bench:kernel:worker`).
 * The browser Worker entry for tests/perf is `force-kernel-worker.ts`.
 */
import { Worker } from "node:worker_threads";
import { runForceKernelBench } from "./force-kernel-bench.ts";
import type { BenchOptions, BenchResult } from "./force-kernel-bench.ts";

function arg(name: string): string | undefined {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length);
}

const runsArg = arg("runs");
const minRunArg = arg("min-run-ms");
const benchOptions: BenchOptions = {
  ...(runsArg !== undefined ? { runs: Number(runsArg) } : {}),
  ...(minRunArg !== undefined ? { minRunMs: Number(minRunArg) } : {}),
};

function runInWorkerThread(): Promise<BenchResult[]> {
  return new Promise((resolve, reject) => {
    const w = new Worker(new URL("./force-kernel-node-worker.ts", import.meta.url), { workerData: benchOptions });
    w.once("message", (r: BenchResult[]) => resolve(r));
    w.once("error", reject);
  });
}

const inWorker = process.argv.includes("--worker");
const results = inWorker ? await runInWorkerThread() : runForceKernelBench(benchOptions);

if (process.argv.includes("--json")) {
  console.log(JSON.stringify({ node: process.version, thread: inWorker ? "worker" : "main", platform: process.platform, arch: process.arch, results }, null, 2));
} else {
  console.log(`Force kernel micro-benchmark (Node ${process.version}, ${process.platform}/${process.arch}, ${inWorker ? "worker thread" : "main thread"})`);
  console.log("Interactions = evaluated pairs; median of runs; hypothesis to compare: 1e8 .. 3e8 /s/core\n");
  for (const r of results) {
    const mega = (r.medianInteractionsPerS / 1e6).toFixed(1);
    const spread = r.interactionsPerSRuns.map((v) => (v / 1e6).toFixed(0)).join(" ");
    console.log(`${r.label.padEnd(40)} ${mega.padStart(8)} M interactions/s   (runs, M/s: ${spread})`);
  }
}
