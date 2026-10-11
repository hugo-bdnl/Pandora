/**
 * CA-31 wrapper (spec 001 section 5.4, protocol step 2): force-kernel micro-benchmark of tools/microbench in
 *   (1) Node main thread, (2) Node worker_threads Worker, (3) a Chrome Web Worker (the production execution context),
 * median of 5 runs per case (N = 14, N = 300, 10^4 x 300 particles; plus 10^4 x 14), compared with the
 * hypothesis 1-3 x 10^8 interactions/s/core of budget-performance.md section 3.
 *
 *   node tests/perf/microbench/run-microbench.ts [--out <dir>] [--runs 5] [--skip-chrome]
 * Writes <out>/microbench.json. Run it BEFORE the rest of the campaign, on an otherwise idle machine.
 * The Chrome part starts a private Vite dev server (the Worker entry is TypeScript) on a free port and a headless
 * Chrome; CPU-bound code is unaffected by headlessness. Nothing from src/ is modified.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { Worker } from "node:worker_threads";
import { chromium } from "@playwright/test";
import { createServer } from "vite";
import { runForceKernelBench } from "../../../tools/microbench/force-kernel-bench.ts";
import type { BenchOptions, BenchResult } from "../../../tools/microbench/force-kernel-bench.ts";
import { HYPOTHESIS_RANGE_PER_S, renderMicrobenchTable } from "./microbench-report.ts";
import type { MicrobenchDocument } from "./microbench-report.ts";

const HERE = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(HERE, "../../..");

function runInNodeWorker(options: BenchOptions): Promise<BenchResult[]> {
  return new Promise((resolveP, reject) => {
    const w = new Worker(new URL("../../../tools/microbench/force-kernel-node-worker.ts", import.meta.url), { workerData: options });
    w.once("message", (r: BenchResult[]) => resolveP(r));
    w.once("error", reject);
  });
}

async function runInChromeWorker(options: BenchOptions): Promise<{ chromeVersion: string; results: BenchResult[] }> {
  const server = await createServer({ root: REPO_ROOT, configFile: false, logLevel: "error", server: { port: 0, strictPort: false, host: "127.0.0.1" } });
  await server.listen();
  const address = server.httpServer?.address();
  if (address === null || address === undefined || typeof address === "string") throw new Error("vite dev server has no TCP address");
  const origin = `http://127.0.0.1:${address.port}`;
  const browser = await chromium.launch({ channel: "chrome", headless: true });
  try {
    const page = await browser.newPage();
    await page.route(`${origin}/__qa_blank.html`, (route) => route.fulfill({ contentType: "text/html", body: "<!doctype html><title>qa</title>" }));
    await page.goto(`${origin}/__qa_blank.html`);
    const results = await page.evaluate(
      ({ opts }) =>
        new Promise<unknown>((resolveP, reject) => {
          const w = new globalThis.Worker("/tools/microbench/force-kernel-worker.ts", { type: "module" });
          w.onmessage = (ev: MessageEvent<{ type: string; results: unknown }>) => ev.data.type === "result" && resolveP(ev.data.results);
          w.onerror = (e) => reject(new Error(`worker error: ${e.message}`));
          w.postMessage({ type: "run", options: opts });
        }),
      { opts: options },
    );
    return { chromeVersion: browser.version(), results: results as BenchResult[] };
  } finally {
    await browser.close();
    await server.close();
  }
}

async function main(): Promise<void> {
  const { values } = parseArgs({ options: { out: { type: "string" }, runs: { type: "string", default: "5" }, "skip-chrome": { type: "boolean", default: false } } });
  const options: BenchOptions = { runs: Number(values.runs) };
  const out = values.out ?? join(HERE, "..", "results", "_dryrun");
  mkdirSync(out, { recursive: true });

  console.log("CA-31: Node main thread...");
  const nodeMain = runForceKernelBench(options);
  console.log("CA-31: Node worker_threads...");
  const nodeWorker = await runInNodeWorker(options);
  let chrome: { chromeVersion: string; results: BenchResult[] } | null = null;
  if (values["skip-chrome"] !== true) {
    console.log("CA-31: Chrome Web Worker...");
    chrome = await runInChromeWorker(options);
  }
  const doc: MicrobenchDocument = {
    ca: "CA-31",
    node: process.version,
    platform: `${process.platform}/${process.arch}`,
    chromeVersion: chrome?.chromeVersion ?? null,
    runsPerCase: options.runs ?? 5,
    hypothesisPerCoreInteractionsPerS: HYPOTHESIS_RANGE_PER_S,
    measuredAt: new Date().toISOString(),
    nodeMain,
    nodeWorker,
    chromeWorker: chrome?.results ?? null,
  };
  writeFileSync(join(out, "microbench.json"), `${JSON.stringify(doc, null, 2)}\n`);
  console.log(renderMicrobenchTable(doc));
}

if (process.argv[1] !== undefined && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  await main();
}
