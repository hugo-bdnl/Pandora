/**
 * Node `worker_threads` entry of the force-kernel micro-benchmark (Worker column of CA-31 under Node).
 * `workerData` = BenchOptions; posts the BenchResult[] once. Started by `force-kernel-cli.ts --worker`.
 */
import { parentPort, workerData } from "node:worker_threads";
import { runForceKernelBench } from "./force-kernel-bench.ts";
import type { BenchOptions } from "./force-kernel-bench.ts";

parentPort?.postMessage(runForceKernelBench((workerData ?? {}) as BenchOptions));
