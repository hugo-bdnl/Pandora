import { describe, expect, it } from "vitest";
import { DEFAULT_LEAD_FRAMES } from "../contracts/index.ts";
import type { WorkerPort } from "./worker-port.ts";
import { SimClient, type BridgeClocks } from "./sim-client.ts";
import { createInMemoryFakeWorker } from "./fake/in-memory-port.ts";
import { SECONDS_PER_JULIAN_YEAR, createFakeScene, sampleFakeScene } from "./fake/fake-scene.ts";
import { hermiteValue } from "./interpolator.ts";

const WARP = SECONDS_PER_JULIAN_YEAR; // 1 yr/s

function setup(sceneName: "r1" | "bench" = "r1") {
  let now = 0;
  const clocks: BridgeClocks = { nowMs: () => now, wallMs: () => 1e12 + now };
  const { port, core } = createInMemoryFakeWorker(clocks);
  const handled: { type: string; handlerMs: number; latencyMs: number | null }[] = [];
  const client = new SimClient({
    port,
    sceneUrl: `fake:${sceneName}`,
    options: { mode: "B" },
    warpSimSPerRealS: WARP,
    clocks,
    hooks: { onMessageHandled: (type, handlerMs, latencyMs) => handled.push({ type, handlerMs, latencyMs }) },
  });
  return { client, core, handled, setNow: (ms: number) => (now = ms), getNow: () => now };
}

describe("SimClient with the fake Worker", () => {
  it("resolves ready with 14 bodies and presents T0 on the first update (start-up demand)", async () => {
    const s = setup();
    const ready = await s.client.start();
    expect(ready.bodies).toHaveLength(14);
    const state = s.client.update(0); // sends a demand at T0, the Worker answers with frames
    expect(state?.tTdbS).toBe(ready.t0TdbS);
  });

  it("returns null while the Worker has produced a single frame", async () => {
    const clocks: BridgeClocks = { nowMs: () => 0, wallMs: () => 0 };
    const real = createInMemoryFakeWorker(clocks);
    const port: WorkerPort = {
      ...real.port,
      postMessage: (m, t) => {
        if ((m as { type: string }).type !== "demand") real.port.postMessage(m, t); // demands are lost
      },
    };
    const client = new SimClient({ port, sceneUrl: "fake:r1", options: { mode: "B" }, warpSimSPerRealS: WARP, clocks });
    await client.start();
    expect(client.update(0)).toBeNull();
    expect(client.update(16)).toBeNull();
  });

  it("presents interpolated states whose time follows warp x real time without clamping", async () => {
    const s = setup();
    const ready = await s.client.start();
    s.client.update(0);
    let state = s.client.update(0);
    expect(state).not.toBeNull();
    const t0 = ready.t0TdbS;
    for (let ms = 16; ms <= 1000; ms += 16) {
      s.setNow(ms);
      state = s.client.update(ms);
      expect(state).not.toBeNull();
    }
    expect(state!.tTdbS - t0).toBeCloseTo(WARP * 0.992, -2); // 62 ticks of 16 ms
    expect(s.client.counters.clockClamps).toBe(0);
    expect(s.client.counters.starvedUpdates).toBe(0);
    expect(s.client.counters.invalidMessages).toBe(0);
  });

  it("matches the analytic fake scene within Hermite accuracy for slow bodies, and recycles buffers", async () => {
    const s = setup();
    const ready = await s.client.start();
    s.client.update(0);
    s.client.update(0);
    let last = null as ReturnType<SimClient["update"]>;
    for (let ms = 7; ms <= 2000; ms += 7) {
      s.setNow(ms);
      last = s.client.update(ms);
    }
    expect(last).not.toBeNull();
    const scene = createFakeScene("r1");
    const truth = new Float64Array(6 * 14 + 3 * 10_000);
    sampleFakeScene(scene, last!.tTdbS, truth);
    const earth = 3;
    const err = Math.hypot(
      last!.bodyPositionM[3 * earth] - truth[6 * earth],
      last!.bodyPositionM[3 * earth + 1] - truth[6 * earth + 1],
      last!.bodyPositionM[3 * earth + 2] - truth[6 * earth + 2],
    );
    expect(err).toBeLessThan(2e8); // Earth turns 6 degrees per frame: Hermite error well below 0.2e9 m
    s.core.emitStats();
    expect(ready.particleCount).toBe(10_000);
    expect(s.client.workerStats?.bufferAllocCount).toBeLessThanOrEqual(8);
  });

  it("reports handler duration for every message and a latency for frames only", async () => {
    const s = setup();
    await s.client.start();
    s.setNow(5);
    s.client.update(5);
    const types = new Set(s.handled.map((h) => h.type));
    expect(types.has("ready")).toBe(true);
    expect(types.has("frame")).toBe(true);
    for (const h of s.handled) {
      if (h.type === "frame") expect(h.latencyMs).toBeGreaterThanOrEqual(-1e-6);
      else expect(h.latencyMs).toBeNull();
    }
  });

  it("counts clock clamps when the Worker is late and presents a held state", async () => {
    // A port that swallows demands: only the T0 frame and what the init produced exist.
    const clocks: BridgeClocks = { nowMs: () => 0, wallMs: () => 0 };
    const real = createInMemoryFakeWorker(clocks);
    let demands = 0;
    const port: WorkerPort = {
      ...real.port,
      postMessage: (m, t) => {
        if ((m as { type: string }).type === "demand") {
          demands++;
          if (demands === 1) real.port.postMessage(m, t); // one demand then starvation
          return;
        }
        real.port.postMessage(m, t);
      },
    };
    const client = new SimClient({ port, sceneUrl: "fake:r1", options: { mode: "B" }, warpSimSPerRealS: WARP, clocks });
    await client.start();
    client.update(0); // sends the only honoured demand -> frames T0, +d, +2d
    client.update(0);
    for (let ms = 100; ms <= 500; ms += 100) client.update(ms);
    expect(client.counters.clockClamps).toBeGreaterThan(0);
    expect(client.counters.clockClampEvents).toBeGreaterThan(0);
    expect(client.counters.clockClampEvents).toBeLessThanOrEqual(client.counters.clockClamps);
    expect(client.presentedTimeTdbS).toBeLessThanOrEqual(createFakeScene("r1").t0TdbS + (DEFAULT_LEAD_FRAMES * WARP) / 60 + 1e-6);
  });

  it("rejects start() when the Worker answers with an error", async () => {
    const clocks: BridgeClocks = { nowMs: () => 0, wallMs: () => 0 };
    const { port } = createInMemoryFakeWorker(clocks);
    const client = new SimClient({ port, sceneUrl: "/data/perf/scene-r1.json", options: { mode: "B" }, warpSimSPerRealS: WARP, clocks });
    await expect(client.start()).rejects.toThrow(/scene-fetch-failed/);
  });
});

describe("Hermite is what the client uses for massive bodies", () => {
  it("hermiteValue matches the client output at a mid-interval time", async () => {
    const s = setup();
    const ready = await s.client.start();
    s.client.update(0);
    s.client.update(0);
    s.setNow(8);
    const state = s.client.update(8)!;
    const scene = createFakeScene("r1");
    const delta = WARP / 60;
    const fa = new Float64Array(6 * 14 + 3 * 10_000);
    const fb = new Float64Array(fa.length);
    sampleFakeScene(scene, ready.t0TdbS, fa);
    sampleFakeScene(scene, ready.t0TdbS + delta, fb);
    const sNorm = (state.tTdbS - ready.t0TdbS) / delta;
    const mercury = 1;
    const expected = hermiteValue(fa[6 * mercury], fa[6 * mercury + 3], fb[6 * mercury], fb[6 * mercury + 3], delta, sNorm);
    expect(state.bodyPositionM[3 * mercury]).toBeCloseTo(expected, 3);
  });
});
