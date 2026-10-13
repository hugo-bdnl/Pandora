/**
 * Playwright + CDP harness of the performance campaign (spec 001 section 6, budget-performance.md 6.2).
 * Not a Playwright test file: run with Node (type stripping), headed Chrome (real WebGL on the GPU).
 *
 *   node tests/perf/run-campaign.ts config                          CA-30 survey only
 *   node tests/perf/run-campaign.ts run --scene bench --mode B --run 1 [--k 9] [--path full] [--logdepth 1]
 *                                    [--capped]  (CA-35: no uncapped flags, vsync on)
 *                                    [--screenshots] (3 segment captures; perturbs the run, marked as such)
 *   node tests/perf/run-campaign.ts campaign [--k 9] [--info-k 2 [--info-scene r1|bench|both]]
 *                                    protocol step 4: {r1,bench} x {B,C} x 3 runs, path=full (option A dropped: spec 001
 *                                    section 11, A3). C runs with k = --k (default 9, budget 6.2). --info-k adds 3 runs of
 *                                    information (C with that k, default scene r1) in <out>/info-k<k>/, never in the verdict.
 *                                    --list prints the planned runs and exits without launching a browser.
 *   node tests/perf/run-campaign.ts logdepth --scene bench --mode B   protocol step 6: path=b, logdepth 0 then 1, 3 + 3
 *   node tests/perf/run-campaign.ts summarize <results dir>         Annex A tables from the raw JSON -> summary.md + aggregates.csv
 * Common: --base http://localhost:4173 (production build served statically; `npm run preview`) | http://localhost:5173
 *         (dev server, DRY RUN ONLY), --out <dir>, --dry-run (stops 30 s after load, writes to results/_dryrun),
 *         --sim fake|real (extra URL parameter of render-dev; real needs lot L3), --allow-missing-probe (continue when window.__pandoraPerf is absent; only for dry runs).
 *
 * Per run: Chrome with --disable-gpu-vsync --disable-frame-rate-limit (not with --capped), 1920x1080, DPR 1;
 * about:blank baseline of the GPU-process VRAM counter (5 s), then the URL (I4), 10 s warm-up excluded, 60 s measured;
 * reads window.__pandoraPerf (I3), own PerformanceObserver('longtask'), CDP Performance.getMetrics (main heap),
 * browser-level CDP Runtime.getHeapUsage on worker targets, typeperf VRAM counter every second.
 * Raw output: <out>/<scene>_<option>_run<n>_<UTC stamp>.json (unique: a rerun never overwrites a run; summarize lists
 * and counts all of them, the worst applies) (+ _vram.csv, + screenshots). The analysis is replayable offline
 * (lib/probe-analysis.ts) on these files.
 */
import { execFile, execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs, promisify } from "node:util";
import { chromium } from "@playwright/test";
import type { Page } from "@playwright/test";
import { BrowserCdp } from "./lib/cdp-browser.ts";
import { analyzeRun } from "./lib/probe-analysis.ts";
import type { PerfReportLike } from "./lib/probe-analysis.ts";
import { checkRenderer, rendererProbe } from "./lib/gpu-validity.ts";
import { DEFAULT_C_K, optionLabel, planCampaign, validateK } from "./lib/campaign-plan.ts";
import { isRunRecord, renderAggregates } from "./lib/aggregates.ts";
import type { LocatedRecord } from "./lib/aggregates.ts";
import { renderAuxiliary, renderInvalidRuns, renderPerfRows, renderSynthesis, rowsFor } from "./lib/run-record.ts";
import type { PhysicsResult, RunRecord } from "./lib/run-record.ts";
import { MEASURED_PATHS, readRepoState } from "../physics/helpers/record.ts";
import { browserInfoProbe, diffWithReference, readHostInfo, readRunConditions } from "./lib/system-info.ts";
import type { RunConditions } from "./lib/system-info.ts";
import { MEASURE_S, VRAM_SAMPLE_PERIOD_S, WARMUP_S } from "./lib/thresholds.ts";
import { VramSampler, vramDeltaBytes } from "./lib/vram-sampler.ts";

const execFileAsync = promisify(execFile);
const sleep = (ms: number): Promise<void> => new Promise((r) => setTimeout(r, ms));
const REPO_ROOT = fileURLToPath(new URL("../../", import.meta.url));
const RESULTS_ROOT = fileURLToPath(new URL("results/", import.meta.url));
const DEBUG_PORT = 9333;
const BASELINE_S = 5;


const LONG_TASK_INIT_SCRIPT = `
  window.__qaLongTasks = [];
  try {
    new PerformanceObserver((list) => {
      for (const e of list.getEntries()) window.__qaLongTasks.push({ startMs: e.startTime, durationMs: e.duration });
    }).observe({ type: 'longtask', buffered: true });
  } catch (err) { window.__qaLongTaskError = String(err); }
`;

interface RunOptions {
  scene: "r1" | "bench";
  mode: "A" | "B" | "C";
  k: number | null;
  run: number;
  path: "full" | "a" | "b" | "c";
  logdepth: "1" | "0";
  eps: string | null;
  warp: string;
  /** Refresh rate of the display used for the run (Hz), for vsync-lock detection (M2). */
  displayHz: number;
  sim: string | null;
  base: string;
  outDir: string;
  capped: boolean;
  screenshots: boolean;
  dryRun: boolean;
  allowMissingProbe: boolean;
  label: string;
  /** Unique UTC stamp of the run, part of every output file name. */
  stamp: string;
}

async function git(args: string[]): Promise<string> {
  const { stdout } = await execFileAsync("git", args, { cwd: REPO_ROOT });
  return stdout.trim();
}

export function buildUrl(o: Pick<RunOptions, "scene" | "mode" | "k" | "path" | "logdepth" | "eps" | "warp" | "sim" | "base">): { url: string; query: Record<string, string> } {
  const query: Record<string, string> = { scene: o.scene, mode: o.mode, path: o.path, logdepth: o.logdepth, perf: "1", warp: o.warp };
  if (o.mode === "C") query["k"] = String(o.k ?? DEFAULT_C_K);
  if (o.eps !== null) query["eps"] = o.eps;
  if (o.sim !== null) query["sim"] = o.sim;
  return { url: `${o.base}/?${new URLSearchParams(query).toString()}`, query };
}

function chromeFlags(capped: boolean): string[] {
  const flags = ["--force-device-scale-factor=1", "--window-size=1920,1080", `--remote-debugging-port=${DEBUG_PORT}`];
  if (!capped) flags.push("--disable-gpu-vsync", "--disable-frame-rate-limit");
  return flags;
}

/** Full report of window.__pandoraPerf (PerfProbe `toJSON()` is JSON text), or null when the probe is absent. */
async function exportProbe(page: Page): Promise<PerfReportLike | null> {
  const text = await page.evaluate(() => {
    const p = (window as unknown as { __pandoraPerf?: { toJSON(): string } }).__pandoraPerf;
    return p === undefined ? null : p.toJSON();
  });
  return text === null ? null : (JSON.parse(text) as PerfReportLike);
}

async function probeDone(page: Page): Promise<boolean> {
  return page.evaluate(() => (window as unknown as { __pandoraPerf?: { done: boolean } }).__pandoraPerf?.done === true);
}

async function runOnce(o: RunOptions): Promise<RunRecord> {
  const baselineS = o.dryRun ? 2 : BASELINE_S;
  // The probe owns the protocol (10 s warm-up then 60 s, `phase` column, `done` flag). A dry run stops early.
  const maxWaitS = o.dryRun ? 30 : WARMUP_S + MEASURE_S + 60;
  const { url, query } = buildUrl(o);
  const flags = chromeFlags(o.capped);
  const browser = await chromium.launch({ channel: "chrome", headless: false, args: flags });
  const cdp = new BrowserCdp(DEBUG_PORT);
  let sampler: VramSampler | null = null;
  try {
    const context = await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
    await context.addInitScript(LONG_TASK_INIT_SCRIPT);
    const page = await context.newPage();
    // CA-30 / section 5: power plan and busiest processes at the start of the run (no admin rights needed).
    const conditions = await readRunConditions();
    if (conditions.unavailable.length > 0) console.error(`conditions: ${conditions.unavailable.join(" ; ")}`);
    const consoleErrors: string[] = [];
    page.on("console", (m) => m.type() === "error" && consoleErrors.push(m.text()));
    page.on("pageerror", (e) => consoleErrors.push(`pageerror: ${e.message}`));
    await cdp.connect();
    const session = await context.newCDPSession(page);
    await session.send("Performance.enable");

    // Baseline: about:blank with a WebGL2 context so that the GPU process exists (budget 4).
    await page.goto("about:blank");
    await page.evaluate(() => document.createElement("canvas").getContext("webgl2") !== null);
    const rp = await page.evaluate(rendererProbe);
    const gi = await cdp.gpuInfo();
    const validity = checkRenderer(rp.renderer);
    const gpu = { unmaskedRenderer: rp.renderer, unmaskedVendor: rp.vendor, featureStatus: gi.featureStatus, devices: gi.devices, ...validity };
    const gpuPid = await cdp.gpuProcessPid();
    let vramNote = "";
    let baselineWindow: [number, number] = [0, 0];
    if (gpuPid !== null) {
      sampler = new VramSampler(gpuPid, VRAM_SAMPLE_PERIOD_S);
      sampler.start();
      if (!(await sampler.waitForSample(20_000))) vramNote = "typeperf delivered no sample within 20 s.";
      const b0 = sampler.now();
      await sleep(baselineS * 1000);
      baselineWindow = [b0, sampler.now()];
    } else {
      vramNote = "GPU process pid not found by SystemInfo.getProcessInfo: VRAM not measured.";
    }

    if (!validity.valid) {
      console.error(`INVALID RUN (not counted): ${validity.reason}`);
      return await writeInvalid(o, url, query, flags, gpu, browser.version(), conditions);
    }
    const navigatedAt = sampler?.now() ?? 0;
    await page.goto(url, { waitUntil: "commit" });
    let probePresent = true;
    try {
      await page.waitForFunction(() => (window as unknown as { __pandoraPerf?: unknown }).__pandoraPerf !== undefined, undefined, { timeout: 60_000 });
    } catch {
      probePresent = false;
      if (!o.allowMissingProbe) throw new Error(`window.__pandoraPerf absent after 60 s on ${url} (is &perf=1 honoured? --allow-missing-probe for a dry run)`);
    }

    // Wait for the end of the probe's measurement window, sampling the heaps every 5 s.
    let mainHeapMax = 0;
    const workerHeapMax = new Map<string, number>();
    const t0 = Date.now();
    const shotTimesS = [WARMUP_S + MEASURE_S / 6, WARMUP_S + MEASURE_S / 2, WARMUP_S + (5 * MEASURE_S) / 6]; // segments a, b, c
    let shotIndex = 0;
    let done = false;
    let lastHeapAt = 0;
    while (!done && (Date.now() - t0) / 1000 < maxWaitS) {
      await sleep(probePresent ? 500 : 1000);
      done = probePresent && (await probeDone(page));
      const elapsedS = (Date.now() - t0) / 1000;
      if (Date.now() - lastHeapAt >= 5000) {
        lastHeapAt = Date.now();
        const m = (await session.send("Performance.getMetrics")) as { metrics: { name: string; value: number }[] };
        mainHeapMax = Math.max(mainHeapMax, m.metrics.find((x) => x.name === "JSHeapUsedSize")?.value ?? 0);
        for (const w of await cdp.workerHeaps()) workerHeapMax.set(w.url, Math.max(workerHeapMax.get(w.url) ?? 0, w.usedBytes));
      }
      if (o.screenshots && shotIndex < shotTimesS.length && elapsedS >= shotTimesS[shotIndex]!) {
        await page.screenshot({ path: join(o.outDir, `${o.label}_${o.stamp}_seg-${"abc"[shotIndex]}.png`) });
        shotIndex++;
      }
    }
    const endedAt = sampler?.now() ?? 0;
    const report = probePresent ? await exportProbe(page) : null;
    const ownLongTasks = await page.evaluate(() => (window as unknown as { __qaLongTasks: { startMs: number; durationMs: number }[] }).__qaLongTasks);
    const chromeVersion = browser.version();
    sampler?.stop();

    // VRAM windows on the harness clock: baseline on about:blank; measurement = the last MEASURE_S before the end
    // of the probe window (the probe's own phase column defines the exact frames for everything else).
    const baseline = sampler?.between(baselineWindow[0], baselineWindow[1]) ?? [];
    const measureFrom = o.dryRun ? navigatedAt : Math.max(navigatedAt, endedAt - MEASURE_S * 1000);
    const measured = sampler?.between(measureFrom, endedAt) ?? [];
    const delta = vramDeltaBytes(baseline, measured);
    if (gpuPid !== null && delta === null && vramNote === "") vramNote = "typeperf produced no sample inside a window; VRAM not measured.";
    const csvFile = sampler !== null && sampler.samples.length > 0 ? `${o.label}_${o.stamp}_vram.csv` : null;
    if (csvFile !== null) writeFileSync(join(o.outDir, csvFile), sampler!.csv());

    const metrics = analyzeRun(report ?? {}, ownLongTasks, { warpYearsPerS: Number(o.warp), displayHz: o.displayHz });
    const heaps = { mainMaxBytes: mainHeapMax > 0 ? mainHeapMax : null, workers: [...workerHeapMax].map(([u, b]) => ({ url: u, maxUsedBytes: b })) };
    const vram = {
      gpuPid,
      baselineMaxBytes: baseline.length > 0 ? Math.max(...baseline.map((s) => s.bytes)) : null,
      peakBytes: measured.length > 0 ? Math.max(...measured.map((s) => s.bytes)) : null,
      deltaBytes: delta,
      csvFile,
      note: vramNote,
    };
    const partial = {
      schema: 1 as const,
      kind: o.dryRun ? ("dry-run" as const) : o.capped ? ("capped" as const) : o.path === "b" ? ("path-b" as const) : ("perf" as const),
      scene: o.scene,
      option: o.mode,
      k: o.mode === "C" ? Number(query["k"]) : null,
      run: o.run,
      url,
      query,
      commit: await git(["rev-parse", "--short", "HEAD"]),
      dirtyWorkingTree: (await git(["status", "--porcelain", "--", ...MEASURED_PATHS])).length > 0,
      startedAt: new Date(t0).toISOString(),
      chromeVersion,
      chromeFlags: flags,
      gpu,
      probeDone: done,
      perturbedByScreenshots: o.screenshots,
      probeExport: report,
      ownLongTasks,
      consoleErrors,
      vram,
      heaps,
      metrics,
    };
    const record: RunRecord = { ...partial, conditions, rows: rowsFor(metrics, partial) };
    writeFileSync(join(o.outDir, `${o.label}_${o.stamp}.json`), `${JSON.stringify(record)}\n`);
    return record;
  } finally {
    sampler?.stop();
    cdp.close();
    await browser.close();
  }
}

/** Raw record of a run rejected because the browser did not use the reference GPU (never counted). */
async function writeInvalid(o: RunOptions, url: string, query: Record<string, string>, flags: string[], gpu: RunRecord["gpu"], chromeVersion: string, conditions: RunConditions): Promise<RunRecord> {
  const metrics = analyzeRun({});
  const state = readRepoState();
  const record: RunRecord = {
    schema: 1, kind: "dry-run", scene: o.scene, option: o.mode, k: o.mode === "C" ? Number(query["k"]) : null, run: o.run, url, query,
    commit: await git(["rev-parse", "--short", "HEAD"]), dirtyWorkingTree: state.dirtyWorkingTree, startedAt: new Date().toISOString(), chromeVersion, chromeFlags: flags, gpu,
    probeDone: false, perturbedByScreenshots: false, probeExport: null, ownLongTasks: [], consoleErrors: [],
    vram: { gpuPid: null, baselineMaxBytes: null, peakBytes: null, deltaBytes: null, csvFile: null, note: "run invalid: no hardware GPU" },
    heaps: { mainMaxBytes: null, workers: [] }, metrics, rows: [], conditions,
  };
  writeFileSync(join(o.outDir, `${o.label}_${o.stamp}.INVALID.json`), `${JSON.stringify(record)}\n`);
  return record;
}

async function surveyConfig(base: string, outDir: string): Promise<void> {
  const host = await readHostInfo();
  const browser = await chromium.launch({ channel: "chrome", headless: false, args: chromeFlags(false) });
  try {
    const page = await (await browser.newContext({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 })).newPage();
    await page.goto("about:blank");
    const info = await page.evaluate(browserInfoProbe);
    const doc = { ca: "CA-30", host, browser: info, chromeVersion: browser.version(), diffsWithReference2026_10_11: diffWithReference(host, info), base, surveyedAt: new Date().toISOString() };
    mkdirSync(outDir, { recursive: true });
    writeFileSync(`${outDir}/config.json`, `${JSON.stringify(doc, null, 2)}\n`);
    console.log(JSON.stringify(doc, null, 2));
  } finally {
    await browser.close();
  }
}

/** Physics gate results (tests/physics/results/*.json) with the commit/dirty fields written by recordMeasurement. */
function readPhysicsResults(): PhysicsResult[] | undefined {
  const dir = fileURLToPath(new URL("../physics/results/", import.meta.url));
  if (!existsSync(dir)) return undefined;
  return readdirSync(dir)
    .filter((f) => f.endsWith(".json"))
    .map((f) => {
      const j = JSON.parse(readFileSync(join(dir, f), "utf8")) as { ca?: string; pass?: boolean | null; commit?: string; dirtyWorkingTree?: boolean };
      return { id: f.replace(/\.json$/, ""), ca: j.ca ?? "?", pass: j.pass ?? null, commit: j.commit, dirtyWorkingTree: j.dirtyWorkingTree };
    });
}

/** Files changed between two commits, or null when git cannot tell. Commits are validated (hex only) before use. */
function diffFiles(fromCommit: string, toCommit: string): string[] | null {
  const hex = /^[0-9a-f]{4,40}$/i;
  if (!hex.test(fromCommit) || !hex.test(toCommit)) return null;
  try {
    const out = execFileSync("git", ["diff", "--name-only", fromCommit, toCommit, "--"], { cwd: REPO_ROOT, encoding: "utf8" });
    return out.split(/\r?\n/).filter((l) => l.length > 0);
  } catch {
    return null;
  }
}

/** Harness run records of one directory (not recursive). microbench.json, config.json... are not runs and are skipped. */
function loadRecords(dir: string): RunRecord[] {
  return readdirSync(dir)
    .filter((f) => f.endsWith(".json") && f !== "summary.json")
    .flatMap((f) => {
      const parsed: unknown = JSON.parse(readFileSync(join(dir, f), "utf8"));
      return isRunRecord(parsed) ? [{ ...parsed, file: f }] : [];
    });
}

function summarize(dir: string): void {
  const records = loadRecords(dir);
  // Sub-directories (info-k2, info-eps...) hold information runs: in the aggregates, never in the verdict.
  const infoFolders = readdirSync(dir, { withFileTypes: true }).filter((d) => d.isDirectory()).map((d) => d.name).sort();
  const located: LocatedRecord[] = [
    ...records.map((record) => ({ record, folder: "" })),
    ...infoFolders.flatMap((folder) => loadRecords(join(dir, folder)).map((record) => ({ record, folder }))),
  ];
  const ctx = { physics: readPhysicsResults(), hasConfig: existsSync(join(dir, "config.json")), diffFiles };
  const info = infoFolders.length > 0 ? `

Runs d'information (hors verdict, voir aggregates.csv) : ${infoFolders.map((f) => `${f} (${located.filter((l) => l.folder === f).length})`).join(", ")}` : "";
  const text = `${renderInvalidRuns(records)}

${renderPerfRows(records)}

${renderSynthesis(records, ctx)}

${renderAuxiliary(records)}${info}
`;
  writeFileSync(join(dir, "summary.md"), text);
  writeFileSync(join(dir, "aggregates.csv"), renderAggregates(located));
  console.log(text);
}

function parseDisplayHz(raw: string): number {
  const hz = Number(raw);
  if (!Number.isFinite(hz) || hz < 30 || hz > 500) throw new Error(`--display-hz must be a number in [30, 500], got ${raw}`);
  return hz;
}

async function main(): Promise<void> {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      scene: { type: "string", default: "bench" },
      mode: { type: "string", default: "B" },
      k: { type: "string" },
      "info-k": { type: "string" },
      "info-scene": { type: "string", default: "r1" },
      list: { type: "boolean", default: false },
      run: { type: "string", default: "1" },
      path: { type: "string", default: "full" },
      logdepth: { type: "string", default: "1" },
      eps: { type: "string" },
      warp: { type: "string", default: "1" },
      // Owner's main display: 165 Hz (owner, 2026-10-12). Override for another machine.
      "display-hz": { type: "string", default: "165" },
      sim: { type: "string" },
      base: { type: "string", default: "http://localhost:4173" },
      out: { type: "string" },
      capped: { type: "boolean", default: false },
      screenshots: { type: "boolean", default: false },
      "dry-run": { type: "boolean", default: false },
      "allow-missing-probe": { type: "boolean", default: false },
    },
  });
  const command = positionals[0] ?? "help";
  const plan = planCampaign({
    k: values.k === undefined ? undefined : validateK(Number(values.k)),
    infoK: values["info-k"] === undefined ? null : validateK(Number(values["info-k"]), "--info-k"),
    infoScene: values["info-scene"] as "r1" | "bench" | "both",
  });
  if (command === "campaign" && values.list === true) {
    for (const p of plan) console.log(`${p.subdir === "" ? "." : p.subdir}/ ${p.scene} ${p.mode}${p.k === null ? "" : ` k=${p.k}`} run ${p.run}`);
    console.log(`${plan.length} runs, about ${Math.round((plan.length * 150) / 60)} min`);
    return;
  }
  const dryRun = values["dry-run"] === true;
  const commit = await git(["rev-parse", "--short", "HEAD"]);
  const date = new Date().toISOString().slice(0, 10);
  const outDir = values.out ?? join(RESULTS_ROOT, dryRun ? "_dryrun" : `${date}_${commit}`);
  mkdirSync(outDir, { recursive: true });

  const scene = values.scene;
  const mode = values.mode;
  if (scene !== "r1" && scene !== "bench") throw new Error(`--scene must be r1|bench, got ${scene}`);
  if (mode !== "A" && mode !== "B" && mode !== "C") throw new Error(`--mode must be A|B|C, got ${mode}`);
  const base: Omit<RunOptions, "label" | "stamp" | "run" | "scene" | "mode"> = {
    k: values.k === undefined ? null : Number(values.k),
    path: values.path as RunOptions["path"],
    logdepth: values.logdepth as RunOptions["logdepth"],
    eps: values.eps ?? null,
    warp: values.warp,
    displayHz: parseDisplayHz(values["display-hz"]),
    sim: values.sim ?? null,
    base: values.base,
    outDir,
    capped: values.capped === true,
    screenshots: values.screenshots === true,
    dryRun,
    allowMissingProbe: values["allow-missing-probe"] === true,
  };
  const exec = async (patch: Partial<RunOptions> & Pick<RunOptions, "scene" | "mode" | "run">): Promise<void> => {
    const o: RunOptions = { ...base, ...patch, label: "", stamp: new Date().toISOString().replace(/[-:.]/g, "") };
    const withLabel: RunOptions = { ...o, label: optionLabel(o) };
    mkdirSync(withLabel.outDir, { recursive: true });
    const rec = await runOnce(withLabel);
    console.log(`${withLabel.label}: ${rec.rows.map((r) => `${r.ca} ${r.verdict}`).join(", ")}`);
    await sleep(3000);
  };

  switch (command) {
    case "config":
      await surveyConfig(base.base, outDir);
      break;
    case "run":
      await exec({ scene, mode, run: Number(values.run) });
      break;
    case "campaign":
      for (const p of plan) await exec({ scene: p.scene, mode: p.mode, k: p.k, run: p.run, path: "full", capped: false, outDir: p.subdir === "" ? outDir : join(outDir, p.subdir) });
      summarize(outDir);
      break;
    case "logdepth":
      for (const ld of ["0", "1"] as const) for (let r = 1; r <= 3; r++) await exec({ scene, mode, run: r, path: "b", logdepth: ld });
      break;
    case "summarize":
      summarize(positionals[1] ?? outDir);
      break;
    default:
      console.log("commands: config | run | campaign | logdepth | summarize <dir>   (see the header of this file)");
  }
}

if (process.argv[1] !== undefined && fileURLToPath(import.meta.url) === resolve(process.argv[1])) {
  await main();
}
