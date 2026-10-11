import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import type { FrameMessage, FromWorkerMessage, ReadyMessage, SceneDescription, SimulationOptions, StatsMessage } from "../contracts/index.ts";
import { minimumFramePoolSize, stateFrameByteLength, validateFromWorkerMessage } from "../contracts/index.ts";
import { Simulation } from "../sim-core/simulation/simulation.ts";
import { SimWorkerEngine } from "./engine.ts";
import type { ShardChannel, WorkerHost } from "./host.ts";
import { ShardRuntime } from "./shard-runtime.ts";
import type { FromShardMessage, ToShardMessage } from "./shard-protocol.ts";

const FULL_R1 = JSON.parse(readFileSync(new URL("../../public/data/perf/scene-r1.json", import.meta.url), "utf8")) as SceneDescription;

function subsetScene(count: number): SceneDescription {
  return {
    ...FULL_R1,
    particles: {
      count,
      positionM: FULL_R1.particles.positionM.slice(0, 3 * count),
      velocityMPerS: FULL_R1.particles.velocityMPerS.slice(0, 3 * count),
      gmM3PerS2: FULL_R1.particles.gmM3PerS2.slice(0, count),
    },
  };
}

const setImmediatePromise = (): Promise<void> => new Promise((resolve) => setImmediate(resolve));

/** In-process host: shards run in the same thread (ShardRuntime), messages are structurally cloned like real postMessage. */
class TestHost implements WorkerHost {
  readonly out: FromWorkerMessage[] = [];
  readonly shardLinks: Array<{ runtime: ShardRuntime; handler: ((m: FromShardMessage) => void) | null; terminated: boolean }> = [];
  statsCallbacks: Array<() => void> = [];
  scene: unknown;
  fetchError: Error | null = null;
  fetchedUrls: string[] = [];

  constructor(scene: unknown) {
    this.scene = scene;
  }

  postToMain(message: FromWorkerMessage, transfer?: ArrayBuffer[]): void {
    // Emulate the transfer: detach the buffers handed over.
    const copy = message.type === "frame" ? { ...message, buffer: message.buffer.slice(0) } : message;
    if (transfer !== undefined) for (const b of transfer) structuredClone(b, { transfer: [b] });
    this.out.push(copy);
  }
  nowMs = (): number => performance.now();
  timeOriginMs = (): number => performance.timeOrigin;
  yieldToEventLoop = setImmediatePromise;
  setInterval(callback: () => void): () => void {
    this.statsCallbacks.push(callback);
    return () => {
      this.statsCallbacks = this.statsCallbacks.filter((c) => c !== callback);
    };
  }
  async loadSceneJson(url: string): Promise<unknown> {
    this.fetchedUrls.push(url);
    if (this.fetchError !== null) throw this.fetchError;
    return structuredClone(this.scene);
  }
  spawnShard(): ShardChannel {
    const link: { runtime: ShardRuntime; handler: ((m: FromShardMessage) => void) | null; terminated: boolean } = {
      runtime: null as unknown as ShardRuntime,
      handler: null,
      terminated: false,
    };
    link.runtime = new ShardRuntime(
      (message, transfer) => {
        const clone = structuredClone(message, transfer === undefined ? undefined : { transfer });
        setImmediate(() => {
          if (!link.terminated) link.handler?.(clone);
        });
      },
      () => performance.now(),
    );
    this.shardLinks.push(link);
    return {
      post: (message: ToShardMessage) => {
        const clone = structuredClone(message);
        setImmediate(() => {
          if (!link.terminated) link.runtime.handle(clone);
        });
      },
      onMessage: (handler) => {
        link.handler = handler;
      },
      onError: () => undefined,
      terminate: () => {
        link.terminated = true;
      },
    };
  }

  frames(): FrameMessage[] {
    return this.out.filter((m): m is FrameMessage => m.type === "frame");
  }
  ofType<T extends FromWorkerMessage["type"]>(type: T): Array<Extract<FromWorkerMessage, { type: T }>> {
    return this.out.filter((m): m is Extract<FromWorkerMessage, { type: T }> => m.type === type);
  }
}

async function until(predicate: () => boolean, label: string, timeoutMs = 20_000): Promise<void> {
  const start = performance.now();
  while (!predicate()) {
    if (performance.now() - start > timeoutMs) throw new Error(`timeout waiting for ${label}`);
    await setImmediatePromise();
  }
}

const engines: SimWorkerEngine[] = [];
function makeEngine(host: TestHost): SimWorkerEngine {
  const engine = new SimWorkerEngine(host);
  engines.push(engine);
  return engine;
}
afterEach(() => {
  for (const e of engines.splice(0)) e.dispose();
});

function init(engine: SimWorkerEngine, options: SimulationOptions, extra: { frameRateHz?: number; leadFrames?: number } = {}): void {
  engine.handleMessage({ type: "init", sceneUrl: "/data/perf/scene-r1.json", options, ...extra });
}

const DAY_S = 86_400;

describe("SimWorkerEngine: handshake and frame grid (I1, sequences.md 2.1)", () => {
  it("answers init with ready (layout of the scene) then frame 0 = the T0 state, all messages valid for the main-thread validators", async () => {
    const scene = subsetScene(25);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, { mode: "B" });
    await until(() => host.frames().length >= 1, "first frame");
    const ready = host.ofType("ready")[0]!;
    expect(ready.t0TdbS).toBe(scene.epochTdbS);
    expect(ready.layoutVersion).toBe(0);
    expect(ready.bodies.map((b) => b.id)).toEqual(scene.bodies.map((b) => b.id));
    expect(ready.particleCount).toBe(25);
    expect(ready.frameByteLength).toBe(stateFrameByteLength(14, 25));
    const frame0 = host.frames()[0]!;
    expect(frame0.sequence).toBe(0);
    expect(frame0.tTdbS).toBe(scene.epochTdbS);
    const view = new Float64Array(frame0.buffer);
    expect(Array.from(view.slice(0, 6))).toEqual([...scene.bodies[0]!.positionM, ...scene.bodies[0]!.velocityMPerS]);
    expect(Array.from(view.slice(84, 87))).toEqual(scene.particles.positionM.slice(0, 3));
    for (const m of host.out) {
      expect(validateFromWorkerMessage(m, { frameByteLength: ready.frameByteLength }).ok).toBe(true);
    }
    // No demand yet: no further frame.
    await setImmediatePromise();
    expect(host.frames()).toHaveLength(1);
  });

  it("produces exactly the frames t_k <= tPresent + lead * delta on the fixed grid, bit-identical to the Simulation (mode B)", async () => {
    const scene = subsetScene(40);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, { mode: "B" }, { frameRateHz: 10, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    const warp = 2 * DAY_S * 10; // delta = 2 days
    const delta = 2 * DAY_S;
    const tPresent = scene.epochTdbS + 10 * DAY_S;
    engine.handleMessage({ type: "demand", tPresentTdbS: tPresent, warpSimSPerRealS: warp });
    // Target = T0 + 10 d + 2 * 2 d = T0 + 14 d: frames k = 0..7.
    await until(() => host.frames().length >= 8, "frames up to the target");
    await setImmediatePromise();
    await setImmediatePromise();
    const frames = host.frames();
    expect(frames).toHaveLength(8);
    frames.forEach((f, k) => {
      expect(f.sequence).toBe(k);
      expect(f.tTdbS).toBe(scene.epochTdbS + k * delta);
    });
    const sim = Simulation.create(scene, { mode: "B" });
    const expected = new Float64Array(frames[0]!.buffer.byteLength / 8);
    for (const f of frames.slice(1)) {
      sim.advanceTo(f.tTdbS);
      sim.frameInto(f.tTdbS, expected);
      const got = new Float64Array(f.buffer);
      for (let i = 0; i < got.length; i++) expect(Object.is(got[i], expected[i])).toBe(true);
    }
    // A later demand extends the production (pull model).
    engine.handleMessage({ type: "demand", tPresentTdbS: tPresent + 6 * DAY_S, warpSimSPerRealS: warp });
    await until(() => host.frames().length >= 11, "frames after the second demand");
    await setImmediatePromise();
    expect(host.frames()).toHaveLength(11);
  });

  it("re-anchors the grid at the last emitted frame when the warp changes", async () => {
    const scene = subsetScene(10);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, { mode: "B" }, { frameRateHz: 10, leadFrames: 1 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + 5 * DAY_S, warpSimSPerRealS: 10 * DAY_S }); // delta 1 d, target T0+6d
    await until(() => host.frames().length >= 7, "7 frames");
    const lastT = host.frames()[6]!.tTdbS;
    expect(lastT).toBe(scene.epochTdbS + 6 * DAY_S);
    engine.handleMessage({ type: "demand", tPresentTdbS: lastT, warpSimSPerRealS: 5 * DAY_S }); // delta 0.5 d, target lastT + 0.5 d
    await until(() => host.frames().length >= 8, "frame after the warp change");
    await setImmediatePromise();
    const frames = host.frames();
    expect(frames).toHaveLength(8);
    expect(frames[7]!.tTdbS).toBe(lastT + 0.5 * DAY_S);
    expect(frames[7]!.sequence).toBe(7);
  });

  it("pauses (sticky) and resumes with setClock; zero warp produces nothing", async () => {
    const scene = subsetScene(10);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, { mode: "A" }, { frameRateHz: 10, leadFrames: 1 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "setClock", warpSimSPerRealS: 10 * DAY_S, paused: true });
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + 10 * DAY_S, warpSimSPerRealS: 10 * DAY_S });
    for (let i = 0; i < 20; i++) await setImmediatePromise();
    expect(host.frames()).toHaveLength(1);
    engine.handleMessage({ type: "setClock", warpSimSPerRealS: 10 * DAY_S, paused: false });
    await until(() => host.frames().length >= 12, "frames after resume");
    engine.handleMessage({ type: "setClock", warpSimSPerRealS: 0, paused: false });
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + 100 * DAY_S, warpSimSPerRealS: 0 });
    const n = host.frames().length;
    for (let i = 0; i < 20; i++) await setImmediatePromise();
    expect(host.frames()).toHaveLength(n);
  });
});

describe("SimWorkerEngine: the three particle strategies give the same frames", () => {
  const scene = subsetScene(60);
  const options = { frameRateHz: 10, leadFrames: 2 } as const;
  const warp = 3 * DAY_S * 10;

  async function frames(mode: SimulationOptions["mode"], k?: number): Promise<FrameMessage[]> {
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, k === undefined ? { mode } : { mode, k }, options);
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + 30 * DAY_S, warpSimSPerRealS: warp });
    await until(() => host.frames().length >= 13, `13 frames in mode ${mode}`);
    await setImmediatePromise();
    return host.frames();
  }

  it("B and C (k = 1, 3, 7) are bit-identical; A agrees with B to well below a metre; every frame matches Simulation.frameInto", async () => {
    const fb = await frames("B");
    expect(fb).toHaveLength(13);
    for (const k of [1, 3, 7]) {
      const fc = await frames("C", k);
      expect(fc.map((f) => f.tTdbS)).toEqual(fb.map((f) => f.tTdbS));
      fc.forEach((f, i) => {
        const a = new Float64Array(f.buffer);
        const b = new Float64Array(fb[i]!.buffer);
        for (let j = 0; j < a.length; j++) expect(Object.is(a[j], b[j])).toBe(true);
      });
    }
    const fa = await frames("A");
    fa.forEach((f, i) => {
      const a = new Float64Array(f.buffer);
      const b = new Float64Array(fb[i]!.buffer);
      for (let j = 0; j < a.length; j++) expect(Math.abs(a[j]! - b[j]!)).toBeLessThan(1);
    });
    // Frames are the sampling of Simulation (mode C with k = 3 for the particle part).
    const sim = Simulation.create(scene, { mode: "C", k: 3 });
    const out = new Float64Array(fb[0]!.buffer.byteLength / 8);
    for (const f of fb.slice(1)) {
      sim.advanceTo(f.tTdbS);
      sim.frameInto(f.tTdbS, out);
      const got = new Float64Array(f.buffer);
      for (let j = 0; j < got.length; j++) expect(Object.is(got[j], out[j])).toBe(true);
    }
  });
});

describe("SimWorkerEngine: buffer pool and statistics (ADR-0007, I1 stats)", () => {
  it("reuses released buffers: no allocation after warm-up, stats are valid and report the physics", async () => {
    const scene = subsetScene(30);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    const lead = 2;
    init(engine, { mode: "B" }, { frameRateHz: 10, leadFrames: lead });
    await until(() => host.frames().length >= 1, "first frame");
    const warp = 5 * DAY_S * 10; // 5 days per frame
    let consumed = 0;
    // Main-thread emulation: present time follows the frames, buffers are released after use.
    for (let step = 1; step <= 40; step++) {
      engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + step * 5 * DAY_S, warpSimSPerRealS: warp });
      await until(() => host.frames().length >= step + 1 + lead, `frame ${step + lead}`);
      const frames = host.frames();
      while (consumed < frames.length - lead) {
        engine.handleMessage({ type: "release", buffers: [frames[consumed]!.buffer] });
        consumed++;
      }
    }
    expect(host.statsCallbacks).toHaveLength(1);
    host.statsCallbacks[0]!();
    const stats = host.ofType("stats")[0]! as StatsMessage;
    expect(validateFromWorkerMessage(stats).ok).toBe(true);
    expect(stats.stats.bufferAllocCount).toBeLessThanOrEqual(minimumFramePoolSize(lead) + 1);
    expect(stats.stats.stepsPerSimYear).toBeGreaterThan(229);
    expect(stats.stats.stepsPerSimYear).toBeLessThan(358);
    expect(stats.stats.meanIterationsPerStep).toBeGreaterThanOrEqual(2);
    expect(stats.stats.forceEvalsPerS).toBeGreaterThan(0);
    expect(stats.stats.busyRatio).toHaveLength(1);
    expect(stats.stats.busyRatio[0]!.role).toBe("massive");
    const allocBefore = stats.stats.bufferAllocCount;
    // Continue 20 more frames with release: the allocation counter must not move.
    for (let step = 41; step <= 60; step++) {
      engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + step * 5 * DAY_S, warpSimSPerRealS: warp });
      await until(() => host.frames().length >= step + 1 + lead, `frame ${step + lead}`);
      const frames = host.frames();
      while (consumed < frames.length - lead) {
        engine.handleMessage({ type: "release", buffers: [frames[consumed]!.buffer] });
        consumed++;
      }
    }
    host.statsCallbacks[0]!();
    const later = host.ofType("stats")[1]! as StatsMessage;
    expect(later.stats.bufferAllocCount).toBe(allocBefore);
  });

  it("mode C reports one busy ratio per shard Worker", async () => {
    const host = new TestHost(subsetScene(30));
    const engine = makeEngine(host);
    init(engine, { mode: "C", k: 3 }, { frameRateHz: 10, leadFrames: 1 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: FULL_R1.epochTdbS + 20 * DAY_S, warpSimSPerRealS: 100 * DAY_S });
    await until(() => host.frames().length >= 4, "frames");
    host.statsCallbacks[0]!();
    const stats = host.ofType("stats")[0]! as StatsMessage;
    expect(stats.stats.busyRatio.map((b) => [b.workerId, b.role])).toEqual([
      [0, "massive"],
      [1, "particles"],
      [2, "particles"],
      [3, "particles"],
    ]);
    expect(host.shardLinks).toHaveLength(3);
    engine.dispose();
    expect(host.shardLinks.every((l) => l.terminated)).toBe(true);
  });
});

describe("SimWorkerEngine: errors are reported, never thrown (I1 error codes)", () => {
  it("scene-fetch-failed when the scene cannot be loaded", async () => {
    const host = new TestHost(subsetScene(1));
    host.fetchError = new Error("HTTP 404");
    const engine = makeEngine(host);
    init(engine, { mode: "B" });
    await until(() => host.ofType("error").length > 0, "error");
    expect(host.ofType("error")[0]!.code).toBe("scene-fetch-failed");
    expect(host.ofType("ready")).toHaveLength(0);
  });

  it("scene-invalid for a scene that fails validation", async () => {
    const host = new TestHost({ ...subsetScene(1), primaryIndex: 99 });
    const engine = makeEngine(host);
    init(engine, { mode: "B" });
    await until(() => host.ofType("error").length > 0, "error");
    expect(host.ofType("error")[0]!.code).toBe("scene-invalid");
  });

  it("options-invalid for an invalid init, internal-error for any other invalid message", async () => {
    const host = new TestHost(subsetScene(1));
    const engine = makeEngine(host);
    engine.handleMessage({ type: "init", sceneUrl: "/x.json", options: { mode: "Z" } });
    engine.handleMessage({ type: "demand", tPresentTdbS: Number.NaN, warpSimSPerRealS: 1 });
    engine.handleMessage(42);
    const codes = host.ofType("error").map((e) => e.code);
    expect(codes).toEqual(["options-invalid", "internal-error", "internal-error"]);
  });

  it("a second init restarts cleanly with the next layoutVersion", async () => {
    const host = new TestHost(subsetScene(5));
    const engine = makeEngine(host);
    init(engine, { mode: "B" });
    await until(() => host.frames().length >= 1, "first frame");
    init(engine, { mode: "C", k: 2 });
    await until(() => host.ofType("ready").length >= 2, "second ready");
    const ready = host.ofType("ready")[1] as ReadyMessage;
    expect(ready.layoutVersion).toBe(1);
    await until(() => host.frames().length >= 2, "frame after restart");
    expect(host.frames()[1]!.layoutVersion).toBe(1);
    expect(host.frames()[1]!.sequence).toBe(0);
  });
});
