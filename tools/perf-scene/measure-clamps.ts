/**
 * Clock clamps of the simulation Worker under Node `worker_threads` with a REAL presentation clock (indicative, NOT
 * the official CA-33 campaign, which runs in Chrome via tests/perf):
 *
 *   node tools/perf-scene/measure-clamps.ts [--scene=r1] [--mode=B|C] [--k=2] [--seconds=10] [--warpYearsPerS=1] [--particles=N]
 *
 * Emulates the main thread: `PresentationClock` ticked at 60 Hz of real time with the time of the newest frame
 * received, one `demand` per tick, consumed frames released. A clamp is a tick where the presented time was held back
 * because the next frame was not there yet (the Worker was late). The count starts when the clock starts (two frames
 * received) and covers `seconds` of wall-clock time, i.e. `seconds * warpYearsPerS` simulated years.
 */
import { JULIAN_YEAR_S } from "../../src/sim-core/constants/constants.ts";
import { PresentationClock } from "../../src/bridge/presentation-clock.ts";
import type { FrameMessage, FromWorkerMessage, ParticleMode, ReadyMessage, WorkerStats } from "../../src/contracts/index.ts";
import { DEFAULT_LEAD_FRAMES } from "../../src/contracts/index.ts";
import { startNodeSimWorker } from "../../src/sim-worker/node-client.ts";

function arg(name: string, fallback: string): string {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
}

const scene = arg("scene", "r1");
const mode = arg("mode", "B") as ParticleMode;
const k = Number(arg("k", "1"));
const seconds = Number(arg("seconds", "10"));
const warp = Number(arg("warpYearsPerS", "1")) * JULIAN_YEAR_S;
if (!["B", "C"].includes(mode)) throw new RangeError("bad --mode (B or C)");

const worker = startNodeSimWorker();
const frames: FrameMessage[] = [];
let ready: ReadyMessage | null = null;
let latest: WorkerStats | null = null;
let failure: string | null = null;
worker.onError((error) => {
  failure = error.message;
});
worker.onMessage((message: FromWorkerMessage) => {
  if (message.type === "ready") ready = message;
  else if (message.type === "frame") frames.push(message);
  else if (message.type === "stats") latest = message.stats;
  else if (message.type === "error") failure = `${message.code}: ${message.message}`;
});
worker.post({ type: "init", sceneUrl: `/data/perf/scene-${scene}.json`, options: k > 1 ? { mode, k } : { mode }, frameRateHz: 60, leadFrames: DEFAULT_LEAD_FRAMES });

const sleep = (ms: number): Promise<void> => new Promise((resolve) => setTimeout(resolve, ms));
while (ready === null && failure === null) await sleep(10);
if (failure !== null) throw new Error(failure);
const t0 = (ready as unknown as ReadyMessage).t0TdbS;
const clock = new PresentationClock(t0, warp);

// Start-up: ask the Worker to run ahead until two frames bracket the presented time (as `SimClient.update`).
while (frames.length < 2 && failure === null) {
  worker.post({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: warp });
  await sleep(10);
}
const startMs = performance.now();
clock.start(startMs);
let ticks = 0;
let released = 0;
let seenClamps = 0;
const clampTimesS: number[] = [];
while (performance.now() - startMs < seconds * 1000 && failure === null) {
  const now = performance.now();
  const latestFrameT = frames[frames.length - 1]!.tTdbS;
  const tPresent = clock.tick(now, latestFrameT);
  if (clock.clampCount > seenClamps) {
    seenClamps = clock.clampCount;
    clampTimesS.push(Number(((now - startMs) / 1000).toFixed(2)));
  }
  worker.post({ type: "demand", tPresentTdbS: tPresent, warpSimSPerRealS: warp });
  // Release the frames that are older than the one just before the presented time.
  let keepFrom = 0;
  while (keepFrom + 1 < frames.length && frames[keepFrom + 1]!.tTdbS <= tPresent) keepFrom++;
  if (keepFrom > released) {
    worker.post({ type: "release", buffers: frames.slice(released, keepFrom).map((f) => f.buffer) }, frames.slice(released, keepFrom).map((f) => f.buffer));
    released = keepFrom;
  }
  ticks++;
  // Drift-free 60 Hz: spin on setImmediate (timers are too coarse on some platforms), the main thread has a core to itself.
  const next = startMs + ticks * (1000 / 60);
  while (performance.now() < next) await new Promise<void>((resolve) => setImmediate(resolve));
}
const wallS = (performance.now() - startMs) / 1000;
const simYears = (clock.timeTdbS - t0) / JULIAN_YEAR_S;
await worker.terminate();
if (failure !== null) throw new Error(failure);
const s = latest as WorkerStats | null;
console.log(
  JSON.stringify(
    {
      scene,
      mode,
      k: mode === "C" ? k : 1,
      warpYearsPerS: warp / JULIAN_YEAR_S,
      wallSeconds: Number(wallS.toFixed(2)),
      ticks,
      simulatedYears: Number(simYears.toFixed(3)),
      achievedYearsPerS: Number((simYears / wallS).toFixed(3)),
      clockClamps: clock.clampCount,
      clampAtWallSeconds: clampTimesS,
      clockGapLosses: clock.gapLossCount,
      framesReceived: frames.length,
      workerStats: s === null ? null : { validatedLagS: s.validatedLagS, ringLength: s.ringLength, busyRatio: s.busyRatio, bufferAllocCount: s.bufferAllocCount },
    },
    null,
    2,
  ),
);
