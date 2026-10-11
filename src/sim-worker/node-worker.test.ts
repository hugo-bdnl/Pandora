import { afterEach, describe, expect, it } from "vitest";
import type { FrameMessage, FromWorkerMessage, ReadyMessage, SimulationOptions } from "../contracts/index.ts";
import { validateFromWorkerMessage } from "../contracts/index.ts";
import { startNodeSimWorker } from "./node-client.ts";
import type { NodeSimWorker } from "./node-client.ts";

/**
 * End-to-end check of the protocol through real Node `worker_threads` (the same engine and entry wiring
 * as the browser Worker, real postMessage with transfer, real shard Workers in mode C).
 */
const workers: NodeSimWorker[] = [];
afterEach(async () => {
  await Promise.all(workers.splice(0).map((w) => w.terminate()));
});

const DAY_S = 86_400;
const T0_TDB_S = 820_497_600;

async function run(options: SimulationOptions, sceneUrl = "/data/perf/scene-r1.json"): Promise<{ messages: FromWorkerMessage[]; worker: NodeSimWorker }> {
  const worker = startNodeSimWorker();
  workers.push(worker);
  const messages: FromWorkerMessage[] = [];
  worker.onMessage((m) => messages.push(m));
  const failures: Error[] = [];
  worker.onError((e) => failures.push(e));
  worker.post({ type: "init", sceneUrl, options, frameRateHz: 10, leadFrames: 2 });
  const start = performance.now();
  while (!messages.some((m) => m.type === "frame" || m.type === "error")) {
    if (failures.length > 0) throw failures[0]!;
    if (performance.now() - start > 30_000) throw new Error("timeout waiting for the first frame");
    await new Promise((r) => setTimeout(r, 5));
  }
  return { messages, worker };
}

describe("simulation Worker over Node worker_threads", () => {
  for (const options of [{ mode: "A" }, { mode: "B" }, { mode: "C", k: 2 }] as const) {
    it(`mode ${options.mode}: init, demand, frames with transferred buffers, release, valid stats`, async () => {
      const { messages, worker } = await run(options);
      const ready = messages.find((m): m is ReadyMessage => m.type === "ready")!;
      expect(ready.bodies).toHaveLength(14);
      expect(ready.particleCount).toBe(10_000);
      worker.post({ type: "demand", tPresentTdbS: T0_TDB_S + 2 * DAY_S, warpSimSPerRealS: 2 * DAY_S * 10 });
      const start = performance.now();
      const frames = (): FrameMessage[] => messages.filter((m): m is FrameMessage => m.type === "frame");
      // Delta = 2 d, target = T0 + 6 d: frames at 0, 2, 4, 6 days.
      while (frames().length < 4) {
        if (performance.now() - start > 120_000) throw new Error(`timeout: ${frames().length} frames`);
        await new Promise((r) => setTimeout(r, 5));
      }
      await new Promise((r) => setTimeout(r, 50));
      expect(frames().map((f) => f.tTdbS)).toEqual([0, 1, 2, 3].map((k) => T0_TDB_S + k * 2 * DAY_S));
      for (const m of messages) expect(validateFromWorkerMessage(m, { frameByteLength: ready.frameByteLength }).ok).toBe(true);
      const view = new Float64Array(frames()[3]!.buffer);
      expect(view.every(Number.isFinite)).toBe(true);
      // The Sun moved by less than a few thousand km in 6 days: sanity of the whole chain.
      const sun0 = new Float64Array(frames()[0]!.buffer);
      expect(Math.hypot(view[0]! - sun0[0]!, view[1]! - sun0[1]!, view[2]! - sun0[2]!)).toBeLessThan(1e7);
      worker.post({ type: "release", buffers: [frames()[0]!.buffer, frames()[1]!.buffer] });
    }, 180_000);
  }

  it("reports scene-fetch-failed for an unknown scene", async () => {
    const { messages } = await run({ mode: "B" }, "/data/perf/does-not-exist.json");
    const error = messages.find((m) => m.type === "error");
    expect(error).toMatchObject({ type: "error", code: "scene-fetch-failed" });
  });
});
