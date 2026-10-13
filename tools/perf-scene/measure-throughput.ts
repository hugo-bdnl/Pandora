/**
 * Quick headless throughput measurement of the simulation Worker under Node `worker_threads`
 * (indicative, NOT the official campaign of spec 001 section 6, which runs in Chrome via tests/perf):
 *
 *   node tools/perf-scene/measure-throughput.ts [--scene=r1|bench] [--mode=A|B|C] [--k=3] [--seconds=20] [--warmup=4] [--warpYearsPerS=1] [--eps=1e-9] [--lead=4]
 *
 * A main-thread emulation consumes each frame immediately (release + new demand with the frame time as
 * presented time), so the Worker is never starved by the clock: the reported simulated years per
 * second is its capacity at the chosen frame cadence (60 Hz of simulated time at `warpYearsPerS`, lead `--lead`, default `DEFAULT_LEAD_FRAMES`).
 * Statistics are the `stats` messages of the Worker (I1) averaged over the measurement window.
 */
import { availableParallelism } from "node:os";
import { DEFAULT_LEAD_FRAMES } from "../../src/contracts/index.ts";
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import type { FrameMessage, FromWorkerMessage, ParticleMode, ReadyMessage, WorkerStats } from "../../src/contracts/index.ts";
import { startNodeSimWorker } from "../../src/sim-worker/node-client.ts";

function arg(name: string, fallback: string): string {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
}

const scene = arg("scene", "r1");
const mode = arg("mode", "B") as ParticleMode;
const k = Number(arg("k", "1"));
const seconds = Number(arg("seconds", "20"));
const warmupS = Number(arg("warmup", "4"));
const warp = Number(arg("warpYearsPerS", "1")) * JULIAN_YEAR_S;
const eps = Number(arg("eps", "1e-9"));
const lead = Number(arg("lead", String(DEFAULT_LEAD_FRAMES)));
if (!["r1", "bench"].includes(scene) || !["A", "B", "C"].includes(mode)) throw new RangeError("bad --scene or --mode");

const worker = startNodeSimWorker();
const stats: WorkerStats[] = [];
let ready: ReadyMessage | null = null;
let framesReceived = 0;
let tFirst = Number.NaN;
let tLast = Number.NaN;
let wallFirst = 0;
let wallLast = 0;
let wallStart = 0;
let failure: string | null = null;

worker.onError((error) => {
  failure = error.message;
});
worker.onMessage((message: FromWorkerMessage) => {
  if (message.type === "ready") {
    ready = message;
    wallStart = performance.now();
    worker.post({ type: "demand", tPresentTdbS: message.t0TdbS, warpSimSPerRealS: warp });
  } else if (message.type === "frame") {
    onFrame(message);
  } else if (message.type === "stats") {
    if ((performance.now() - wallStart) / 1000 > warmupS) stats.push(message.stats);
  } else if (message.type === "error") {
    failure = `${message.code}: ${message.message}`;
  }
});

function onFrame(frame: FrameMessage): void {
  framesReceived++;
  const now = performance.now();
  const elapsed = (now - wallStart) / 1000;
  if (elapsed >= warmupS && Number.isNaN(tFirst)) {
    tFirst = frame.tTdbS;
    wallFirst = now;
  }
  tLast = frame.tTdbS;
  wallLast = now;
  worker.post({ type: "release", buffers: [frame.buffer] });
  worker.post({ type: "demand", tPresentTdbS: frame.tTdbS, warpSimSPerRealS: warp });
}

worker.post({ type: "init", sceneUrl: `/data/perf/scene-${scene}.json`, options: { mode, k, eps }, frameRateHz: 60, leadFrames: lead });

const deadline = performance.now() + (warmupS + seconds) * 1000 + 60_000;
while (performance.now() - wallStart < (warmupS + seconds) * 1000 || ready === null) {
  if (failure !== null) break;
  if (performance.now() > deadline) failure = "timeout";
  await new Promise((r) => setTimeout(r, 50));
  if (ready === null) wallStart = performance.now();
}
await worker.terminate();
if (failure !== null) {
  console.error(`FAILED: ${failure}`);
  process.exit(1);
}

const mean = (xs: number[]): number => (xs.length === 0 ? Number.NaN : xs.reduce((a, b) => a + b, 0) / xs.length);
const measuredYears = (tLast - tFirst) / JULIAN_YEAR_S;
const measuredS = (wallLast - wallFirst) / 1000;
const workerCount = stats[0]?.busyRatio.length ?? 0;
const result = {
  scene,
  mode,
  k: mode === "C" ? k : undefined,
  eps,
  node: process.version,
  logicalCores: availableParallelism(),
  warmupS,
  windowS: Number(measuredS.toFixed(2)),
  framesReceived,
  simYearsPerS_fromFrames: Number((measuredYears / measuredS).toFixed(4)),
  simYearsPerS_fromStats: Number(mean(stats.map((s) => s.simYearsPerS)).toFixed(4)),
  stepsPerSimYear: Number(mean(stats.map((s) => s.stepsPerSimYear)).toFixed(1)),
  meanIterationsPerStep: Number(mean(stats.map((s) => s.meanIterationsPerStep)).toFixed(2)),
  forceEvalsPerS: Math.round(mean(stats.map((s) => s.forceEvalsPerS))),
  busyRatioPerWorker: Array.from({ length: workerCount }, (_, i) => Number(mean(stats.map((s) => s.busyRatio[i]?.busyRatio ?? Number.NaN)).toFixed(3))),
  bufferAllocCount: stats.at(-1)?.bufferAllocCount,
  statsWindows: stats.length,
  particleCount: (ready as ReadyMessage | null)?.particleCount,
};
console.log(JSON.stringify(result));
