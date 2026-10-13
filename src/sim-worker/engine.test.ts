import { readFileSync } from "node:fs";
import { afterEach, describe, expect, it } from "vitest";
import type { FrameMessage, FromWorkerMessage, ReadyMessage, SceneDescription, SimulationOptions, StatsMessage } from "../contracts/index.ts";
import { minimumFramePoolSize, stateFrameByteLength, validateFromWorkerMessage } from "../contracts/index.ts";
import { PARTICLE_DT_MAX_S } from "../sim-core/constants/constants.ts";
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
    // D21 statistics (ADR-0009): informative, present and plausible in mode B.
    expect(stats.stats.particleSubstepsPerSimYear).toBeGreaterThan(5);
    expect(stats.stats.particleSubstepsPerSimYear).toBeLessThan(40);
    expect(stats.stats.particleForceEvalsPerSubstep).toBeGreaterThan(8);
    expect(stats.stats.particleForceEvalsPerSubstep).toBeLessThanOrEqual(30);
    expect(stats.stats.ringLength).toBeGreaterThan(0);
    expect(stats.stats.validatedLagS).toBeGreaterThanOrEqual(0);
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

/**
 * Host whose shards answer `block-run` with a controlled latency in TICKS (one tick = one frame period of the
 * emulated main thread): the compute is instantaneous, the `block-report` is held back until `latencyTicks` ticks
 * have elapsed. Deterministic: no wall-clock dependence.
 */
class LatencyHost extends TestHost {
  tick = 0;
  private readonly held: Array<{ dueTick: number; deliver: () => void }> = [];

  private readonly latencyTicks: number;

  constructor(scene: unknown, latencyTicks: number) {
    super(scene);
    this.latencyTicks = latencyTicks;
  }

  override spawnShard(): ShardChannel {
    const link: { runtime: ShardRuntime; handler: ((m: FromShardMessage) => void) | null; terminated: boolean } = {
      runtime: null as unknown as ShardRuntime,
      handler: null,
      terminated: false,
    };
    link.runtime = new ShardRuntime(
      (message, transfer) => {
        const clone = structuredClone(message, transfer === undefined ? undefined : { transfer });
        const deliver = (): void => {
          if (!link.terminated) link.handler?.(clone);
        };
        if (clone.type === "block-report") this.held.push({ dueTick: this.tick + this.latencyTicks, deliver });
        else setImmediate(deliver);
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

  /** Delivers the reports that are due at the current tick. */
  releaseDue(): void {
    for (let i = 0; i < this.held.length; ) {
      if (this.held[i]!.dueTick <= this.tick) this.held.splice(i, 1)[0]!.deliver();
      else i++;
    }
  }
}

/** Lets the engine and the shards process everything that is pending (several macrotasks without new output). */
async function settle(host: TestHost): Promise<void> {
  let stable = 0;
  let last = -1;
  while (stable < 6) {
    await setImmediatePromise();
    const n = host.out.length;
    stable = n === last ? stable + 1 : 0;
    last = n;
  }
}

describe("SimWorkerEngine: block anticipation (ADR-0009 rule 4, R-M2)", () => {
  const frameRateHz = 10;
  const deltaS = 0.5 * DAY_S;
  const warp = deltaS * frameRateHz;

  async function drive(latencyTicks: number, ticks: number, mode: "B" | "C"): Promise<{ host: LatencyHost; engine: SimWorkerEngine; waitsAfterStartup: number }> {
    const scene = subsetScene(30);
    const host = new LatencyHost(scene, latencyTicks);
    const engine = makeEngine(host);
    init(engine, mode === "C" ? { mode, k: 2 } : { mode }, { frameRateHz, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    let waitsAfterStartup = -1;
    for (let step = 1; step <= ticks; step++) {
      host.tick = step;
      host.releaseDue();
      engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + step * deltaS, warpSimSPerRealS: warp });
      await settle(host);
      // Frames are consumed as soon as they are presented: release their buffers (steady-state pool).
      if (step === 3) waitsAfterStartup = engine.framesDelayedByBlocks;
    }
    return { host, engine, waitsAfterStartup };
  }

  it("at constant warp no due frame waits for a block once the first one is validated (shards 20 ticks late, a block lasts 64 ticks)", async () => {
    const { host, engine, waitsAfterStartup } = await drive(20, 150, "C");
    // 150 frames of 0.5 d = 75 d: the second and third blocks were crossed.
    expect(host.frames().length).toBeGreaterThan(150);
    expect(waitsAfterStartup).toBeLessThanOrEqual(1);
    expect(engine.framesDelayedByBlocks).toBe(waitsAfterStartup);
  }, 60_000);

  it("the counter does count: shards slower than a block (100 ticks for 64) make frames wait", async () => {
    const { engine } = await drive(100, 150, "C");
    expect(engine.framesDelayedByBlocks).toBeGreaterThan(1);
  }, 60_000);

  it("mode B (loopback shard) never delays a frame either", async () => {
    const { engine, waitsAfterStartup } = await drive(0, 150, "B");
    expect(waitsAfterStartup).toBeLessThanOrEqual(1);
    expect(engine.framesDelayedByBlocks).toBe(waitsAfterStartup);
  }, 60_000);

  it("anticipation: with the present at the epoch and 2 frames of lead, blocks 0 and 1 are started (t_V >= end of the block containing the target + one block)", async () => {
    const scene = subsetScene(10);
    const host = new LatencyHost(scene, 0);
    const engine = makeEngine(host);
    init(engine, { mode: "C", k: 1 }, { frameRateHz, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    host.tick = 1;
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS, warpSimSPerRealS: warp });
    for (let i = 0; i < 4; i++) {
      await settle(host);
      host.releaseDue();
    }
    await settle(host);
    // Frames 1 and 2 are due (block 0), and the anticipation block is validated too: t_V = end of block 1 = 64 d.
    expect(engine.validatedTimeTdbS).toBe(scene.epochTdbS + 2 * PARTICLE_DT_MAX_S);
    host.statsCallbacks[0]!();
    const lag = (host.ofType("stats").at(-1) as StatsMessage).stats.validatedLagS;
    expect(lag).toBeGreaterThanOrEqual(0);
    expect(lag).toBeLessThan(5 * DAY_S);
    // Paused: nothing more is started.
    engine.handleMessage({ type: "setClock", warpSimSPerRealS: warp, paused: true });
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + 200 * DAY_S, warpSimSPerRealS: warp });
    const before = host.out.length;
    for (let i = 0; i < 10; i++) await setImmediatePromise();
    expect(host.out.length).toBe(before);
  }, 60_000);
});

describe("SimWorkerEngine: pre-integration of the next massive block (A14)", () => {
  const frameRateHz = 10;
  const deltaS = 0.5 * DAY_S;
  const warp = deltaS * frameRateHz;

  it("at the validation of block m the massive integrator already covers block m + 1, and does not run further than that", async () => {
    const scene = subsetScene(20);
    const host = new LatencyHost(scene, 1_000_000); // block reports are held until the test releases them
    const engine = makeEngine(host);
    init(engine, { mode: "C", k: 2 }, { frameRateHz, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    expect(engine.massiveTimeTdbS).toBe(scene.epochTdbS);
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS, warpSimSPerRealS: warp });
    await settle(host);
    // The pre-integration yields after each step when a frame is waiting: one macrotask per step, wait for it.
    await until(() => engine.massiveTimeTdbS! >= scene.epochTdbS + 2 * PARTICLE_DT_MAX_S, "block 1 integrated ahead");
    await settle(host);
    // Block 0 is in flight (its report is held): the validated time has not moved, block 1 is already integrated.
    expect(engine.validatedTimeTdbS).toBe(scene.epochTdbS);
    expect(engine.massiveTimeTdbS).toBeGreaterThanOrEqual(scene.epochTdbS + 2 * PARTICLE_DT_MAX_S);
    const massiveAtValidation = engine.massiveTimeTdbS;
    // Not beyond what the production rule needs (blocks 0 and 1 for a target in block 0): one step past the end of block 1 at most.
    expect(massiveAtValidation).toBeLessThan(scene.epochTdbS + 3 * PARTICLE_DT_MAX_S);
    host.tick = 2_000_000;
    host.releaseDue();
    await settle(host);
    // Block 0 validated, block 1 started without any massive work (it was ready), block 2 not needed yet.
    expect(engine.validatedTimeTdbS).toBeGreaterThanOrEqual(scene.epochTdbS + PARTICLE_DT_MAX_S);
    expect(engine.massiveTimeTdbS).toBe(massiveAtValidation);
  }, 60_000);

  it("mode B: the shard shares the thread, so the massive integrator does not run ahead while a block is in flight", async () => {
    const scene = subsetScene(2000);
    const host = new TestHost(scene);
    const engine = makeEngine(host);
    init(engine, { mode: "B" }, { frameRateHz, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS, warpSimSPerRealS: warp });
    let checked = 0;
    // Block 0 is in flight until validated: the massive time stays at the end of block 0 (+ one step), never at block 1.
    while (engine.validatedTimeTdbS === scene.epochTdbS && checked < 1000) {
      const t = engine.massiveTimeTdbS!;
      if (t > scene.epochTdbS) expect(t).toBeLessThan(scene.epochTdbS + 1.5 * PARTICLE_DT_MAX_S);
      await setImmediatePromise();
      checked++;
    }
    expect(engine.validatedTimeTdbS).toBeGreaterThan(scene.epochTdbS);
  }, 60_000);

  it("paused: nothing is integrated ahead", async () => {
    const scene = subsetScene(10);
    const host = new LatencyHost(scene, 1_000_000);
    const engine = makeEngine(host);
    init(engine, { mode: "C", k: 1 }, { frameRateHz, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "setClock", warpSimSPerRealS: warp, paused: true });
    engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS, warpSimSPerRealS: warp });
    await settle(host);
    expect(engine.massiveTimeTdbS).toBe(scene.epochTdbS);
  }, 60_000);

  it("changes no result: frames are bit-identical to the Simulation (no pre-integration) in modes B and C, at several warps", async () => {
    const scene = subsetScene(40);
    const out = new Float64Array(stateFrameByteLength(14, 40) / 8);
    let compared = 0;
    for (const [mode, deltaDays] of [["B", 3], ["C", 0.7], ["C", 6], ["C", 12]] as const) {
      const host = new TestHost(scene);
      const engine = makeEngine(host);
      init(engine, mode === "C" ? { mode, k: 3 } : { mode }, { frameRateHz: 10, leadFrames: 4 });
      await until(() => host.frames().length >= 1, "first frame");
      const warpHere = deltaDays * DAY_S * 10;
      for (let step = 1; step <= 8; step++) {
        engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + step * 12 * DAY_S, warpSimSPerRealS: warpHere });
        await settle(host);
      }
      const frames = host.frames();
      expect(frames.length).toBeGreaterThan(8);
      const reference = Simulation.create(scene, { mode: "C", k: 3 });
      for (const f of frames.slice(1)) {
        reference.advanceTo(f.tTdbS);
        reference.frameInto(f.tTdbS, out);
        const got = new Float64Array(f.buffer);
        for (let j = 0; j < got.length; j++) expect(Object.is(got[j], out[j]), `${mode} delta ${deltaDays} d, t=${f.tTdbS}, float ${j}`).toBe(true);
        compared++;
      }
    }
    expect(compared).toBeGreaterThan(40);
  }, 180_000);
});

describe("SimWorkerEngine: frames do not depend on the warp (production cadence, D5)", () => {
  it("two warps give bit-identical frames at their common instants (modes B and C)", async () => {
    const scene = subsetScene(40);
    const run = async (mode: "B" | "C", deltaDays: number): Promise<Map<number, Float64Array>> => {
      const host = new TestHost(scene);
      const engine = makeEngine(host);
      init(engine, mode === "C" ? { mode, k: 3 } : { mode }, { frameRateHz: 10, leadFrames: 2 });
      await until(() => host.frames().length >= 1, "first frame");
      const warp = deltaDays * DAY_S * 10;
      // The main thread walks through 100 days (three blocks) in 10 steps.
      for (let step = 1; step <= 10; step++) {
        engine.handleMessage({ type: "demand", tPresentTdbS: scene.epochTdbS + step * 10 * DAY_S, warpSimSPerRealS: warp });
        await settle(host);
      }
      const byTime = new Map<number, Float64Array>();
      for (const f of host.frames()) byTime.set(f.tTdbS, new Float64Array(f.buffer));
      return byTime;
    };
    const reference = await run("B", 2);
    for (const [mode, deltaDays] of [["B", 5], ["C", 4], ["C", 10]] as const) {
      const other = await run(mode, deltaDays);
      let common = 0;
      for (const [t, frame] of other) {
        const ref = reference.get(t);
        if (ref === undefined) continue;
        common++;
        for (let j = 0; j < frame.length; j++) expect(Object.is(frame[j], ref[j]), `${mode} delta ${deltaDays} d, t=${t}, float ${j}`).toBe(true);
      }
      expect(common).toBeGreaterThan(8);
    }
  }, 120_000);
});

describe("SimWorkerEngine: a shard failing after the handshake is reported (MA1)", () => {
  it("shard-error after shard-ready becomes an internal-error message and stops the run", async () => {
    class FailingHost extends TestHost {
      override spawnShard(): ShardChannel {
        let handler: ((m: FromShardMessage) => void) | null = null;
        return {
          post: (message: ToShardMessage) => {
            if (message.type === "shard-init") setImmediate(() => handler?.({ type: "shard-ready", shardIndex: 0 }));
            if (message.type === "block-run") setImmediate(() => handler?.({ type: "shard-error", shardIndex: 0, message: "boom" }));
          },
          onMessage: (h) => {
            handler = h;
          },
          onError: () => undefined,
          terminate: () => undefined,
        };
      }
    }
    const host = new FailingHost(subsetScene(5));
    const engine = makeEngine(host);
    init(engine, { mode: "C", k: 1 }, { frameRateHz: 10, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: FULL_R1.epochTdbS + DAY_S, warpSimSPerRealS: 10 * DAY_S });
    await until(() => host.ofType("error").length > 0, "error message");
    const err = host.ofType("error")[0]!;
    expect(err.code).toBe("internal-error");
    expect(err.message).toContain("boom");
  });

  it("stats carry the cumulative count of frames delayed by a block (A12), valid for the main-thread validator", async () => {
    const host = new TestHost(subsetScene(5));
    const engine = makeEngine(host);
    init(engine, { mode: "B" }, { frameRateHz: 10, leadFrames: 2 });
    await until(() => host.frames().length >= 1, "first frame");
    engine.handleMessage({ type: "demand", tPresentTdbS: FULL_R1.epochTdbS + 5 * DAY_S, warpSimSPerRealS: 10 * DAY_S });
    await until(() => host.frames().length >= 6, "frames");
    host.statsCallbacks[0]!();
    const m = host.ofType("stats").at(-1)!;
    expect(validateFromWorkerMessage(m).ok).toBe(true);
    expect(m.stats.framesDelayedByBlocks).toBe(engine.framesDelayedByBlocks);
  });
});
