/**
 * Simulation Worker engine: implements the I1 protocol (`contracts/messages.ts`) on top of `sim-core`.
 * Host independent (see `host.ts`); entry files wire it to a Web Worker or to Node `worker_threads`.
 * The engine contains no physics: it steps the massive `Ias15Integrator`, hands each accepted step to
 * the particle propagator of the chosen ADR-0008 strategy, samples frames on the fixed grid of
 * sequences.md 2.1 and posts them in a pool of transferable buffers (ADR-0007).
 *
 * Modes (SimulationOptions.mode):
 * - A: the particles are inside the integrator (reference);
 * - B: one local `TestParticlePropagator` shard in this thread;
 * - C: `k` particle-shard Workers; each accepted massive step is posted to all of them (pipelined, at
 *   most `MAX_STEPS_IN_FLIGHT` unreported steps); a frame is sent to the main thread only when every
 *   shard has delivered its particle positions for it, in frame order (ADR-0008: nothing leaves before
 *   the report of all the particles). There are no collisions in the prototype, so a report never
 *   rejects a massive step.
 *
 * Production rule (rule 2 of sequences.md 2.1): frames t_k <= tPresent + leadFrames * delta, nothing
 * beyond, and the massive integrator is stepped only when the next frame instant is not yet covered by
 * the last accepted step. Frame instants inside the last step are served from the dense output without
 * cutting a step (ENF-08). `paused` (setClock) is sticky until `setClock { paused: false }`.
 *
 * Steady state allocates no ArrayBuffer for frames (pool; `bufferAllocCount` counts the exceptions).
 * Mode C posts the packed polynomial of each step to the shards (a structured clone per shard, small).
 */
import {
  DEFAULT_FRAME_RATE_HZ,
  DEFAULT_LEAD_FRAMES,
  FLOATS_PER_MASSIVE_BODY,
  minimumFramePoolSize,
  stateFrameByteLength,
  validateToWorkerMessage,
} from "../contracts/index.ts";
import type {
  BodyDescriptor,
  ErrorCode,
  InitMessage,
  ReleaseMessage,
  SceneDescription,
  SetClockMessage,
  DemandMessage,
} from "../contracts/index.ts";
import { validateSceneDescription } from "../sim-core/ephemeris/scene-validation.ts";
import { Ias15Integrator } from "../sim-core/integrators/ias15.ts";
import { TestParticlePropagator, partitionParticles } from "../sim-core/particles/test-particle-propagator.ts";
import { resolveSimulationOptions } from "../sim-core/simulation/simulation.ts";
import type { ResolvedSimulationOptions } from "../sim-core/simulation/simulation.ts";
import { packStateFrame } from "../sim-core/simulation/pack-state-frame.ts";
import { FrameGrid } from "./frame-grid.ts";
import { FramePool } from "./frame-pool.ts";
import type { ShardChannel, WorkerHost } from "./host.ts";
import { packedPolynomialLength, packPolynomial } from "./shard-protocol.ts";
import type { FromShardMessage } from "./shard-protocol.ts";
import { StatsTracker } from "./stats-tracker.ts";

/** Computation time after which the production loop yields to the event loop (to read `demand` / `release`). */
const SLICE_MS = 6;
/** Massive steps posted to the shards and not yet reported by all of them (mode C pipelining). */
const MAX_STEPS_IN_FLIGHT = 4;
const STATS_PERIOD_MS = 1000;

interface FrameInProgress {
  readonly tTdbS: number;
  readonly sequence: number;
  readonly buffer: ArrayBuffer;
  readonly view: Float64Array;
  /** Shard answers still missing (mode C); 0 = ready to send. */
  awaiting: number;
}

interface ShardLink {
  readonly channel: ShardChannel;
  /** First particle index owned by the shard and its particle count. */
  readonly firstParticle: number;
  readonly particleCount: number;
}

/** Everything that exists between a successful `init` and the next `init`. */
interface Run {
  readonly scene: SceneDescription;
  readonly options: ResolvedSimulationOptions;
  readonly layoutVersion: number;
  readonly massiveCount: number;
  readonly particleCount: number;
  /** Particles living inside the integrator (mode A only). */
  readonly integratedParticles: number;
  readonly leadFrames: number;
  readonly integrator: Ias15Integrator;
  readonly pool: FramePool;
  readonly grid: FrameGrid;
  readonly stats: StatsTracker;
  readonly posScratch: Float64Array;
  readonly velScratch: Float64Array;
  readonly propagator: TestParticlePropagator | null;
  readonly shards: ShardLink[];
  readonly packed: Float64Array;
  readonly queue: FrameInProgress[];
  readonly samplePending: Map<number, FrameInProgress>;
  readonly stepPending: Map<number, number>;
  readonly waiters: Array<() => void>;
  sequence: number;
  stepId: number;
  inFlightSteps: number;
  lastEmittedTdbS: number;
  cancelStats: (() => void) | null;
}

export class SimWorkerEngine {
  private readonly host: WorkerHost;
  private run: Run | null = null;
  private generation = 0;
  private nextLayoutVersion = 0;
  private producing = false;
  private failed = false;
  private tPresentTdbS = Number.NEGATIVE_INFINITY;
  private warpSimSPerRealS = 0;
  private paused = false;

  constructor(host: WorkerHost) {
    this.host = host;
  }

  /** Entry point for every message received from the main thread. Never throws. */
  handleMessage(raw: unknown): void {
    const checked = validateToWorkerMessage(raw);
    if (!checked.ok) {
      const isInit = typeof raw === "object" && raw !== null && (raw as { type?: unknown }).type === "init";
      this.postError(isInit ? "options-invalid" : "internal-error", `invalid message: ${checked.error}`);
      return;
    }
    const message = checked.value;
    switch (message.type) {
      case "init":
        void this.initialize(message).catch((error: unknown) => this.fail(error));
        break;
      case "demand":
        this.onDemand(message);
        break;
      case "setClock":
        this.onSetClock(message);
        break;
      case "release":
        this.onRelease(message);
        break;
    }
  }

  /** Stops timers and shard Workers. The engine must not be used afterwards. */
  dispose(): void {
    this.generation++;
    this.teardown();
  }

  // ------------------------------------------------------------------ protocol handlers

  private onDemand(message: DemandMessage): void {
    this.tPresentTdbS = message.tPresentTdbS;
    this.warpSimSPerRealS = message.warpSimSPerRealS;
    this.applyClock();
  }

  private onSetClock(message: SetClockMessage): void {
    this.warpSimSPerRealS = message.warpSimSPerRealS;
    this.paused = message.paused;
    this.applyClock();
  }

  private applyClock(): void {
    const run = this.run;
    if (run === null) return;
    run.grid.setWarp(this.warpSimSPerRealS, run.lastEmittedTdbS);
    this.kick();
  }

  private onRelease(message: ReleaseMessage): void {
    const run = this.run;
    if (run === null) return;
    for (const buffer of message.buffers) run.pool.release(buffer);
  }

  // ------------------------------------------------------------------ initialisation

  private async initialize(message: InitMessage): Promise<void> {
    const generation = ++this.generation;
    this.teardown();
    this.failed = false;

    let sceneJson: unknown;
    try {
      sceneJson = await this.host.loadSceneJson(message.sceneUrl);
    } catch (error) {
      this.postError("scene-fetch-failed", `${message.sceneUrl}: ${describeError(error)}`);
      return;
    }
    if (generation !== this.generation) return;

    let scene: SceneDescription;
    try {
      scene = validateSceneDescription(sceneJson);
    } catch (error) {
      this.postError("scene-invalid", describeError(error));
      return;
    }
    let options: ResolvedSimulationOptions;
    try {
      options = resolveSimulationOptions(message.options);
    } catch (error) {
      this.postError("options-invalid", describeError(error));
      return;
    }
    const frameRateHz = message.frameRateHz ?? DEFAULT_FRAME_RATE_HZ;
    const leadFrames = message.leadFrames ?? DEFAULT_LEAD_FRAMES;

    const run = this.buildRun(scene, options, frameRateHz, leadFrames);
    if (options.mode === "C") await this.startShards(run, generation);
    if (generation !== this.generation) {
      this.disposeRun(run);
      return;
    }
    this.run = run;
    this.nextLayoutVersion++;

    const bodies: BodyDescriptor[] = scene.bodies.map((b) => ({ id: b.id, name: b.name, gmM3PerS2: b.gmM3PerS2, radiusM: b.radiusM }));
    this.host.postToMain({
      type: "ready",
      t0TdbS: scene.epochTdbS,
      layoutVersion: run.layoutVersion,
      bodies,
      particleCount: run.particleCount,
      frameByteLength: run.pool.byteLength,
    });
    this.emitInitialFrame(run);
    run.cancelStats = this.host.setInterval(() => this.postStats(run), STATS_PERIOD_MS);
    this.applyClock();
  }

  private buildRun(scene: SceneDescription, options: ResolvedSimulationOptions, frameRateHz: number, leadFrames: number): Run {
    const n = scene.bodies.length;
    const p = scene.particles.count;
    const integratedParticles = options.mode === "A" ? p : 0;
    const pos = new Float64Array(3 * (n + integratedParticles));
    const vel = new Float64Array(3 * (n + integratedParticles));
    const gm = new Float64Array(n);
    scene.bodies.forEach((b, i) => {
      gm[i] = b.gmM3PerS2;
      pos.set(b.positionM, 3 * i);
      vel.set(b.velocityMPerS, 3 * i);
    });
    const particlePos = Float64Array.from(scene.particles.positionM);
    const particleVel = Float64Array.from(scene.particles.velocityMPerS);
    if (integratedParticles > 0) {
      pos.set(particlePos, 3 * n);
      vel.set(particleVel, 3 * n);
    }
    const integrator = new Ias15Integrator({ eps: options.eps, pn: options.pn });
    integrator.reset({
      tTdbS: scene.epochTdbS,
      positionM: pos,
      velocityMPerS: vel,
      gmM3PerS2: gm,
      primaryIndex: scene.primaryIndex,
      testParticleCount: integratedParticles,
    });

    let propagator: TestParticlePropagator | null = null;
    if (options.mode === "B") {
      propagator = new TestParticlePropagator({
        massiveCount: n,
        gmM3PerS2: gm,
        primaryIndex: scene.primaryIndex,
        eps: options.eps,
        pn: options.pn,
        shardCount: 1,
      });
      propagator.load(particlePos, particleVel);
    }
    const shardCount = options.mode === "C" ? options.k : 0;
    const frameBytes = stateFrameByteLength(n, p);
    return {
      scene,
      options,
      layoutVersion: this.nextLayoutVersion,
      massiveCount: n,
      particleCount: p,
      integratedParticles,
      leadFrames,
      integrator,
      pool: new FramePool(frameBytes, minimumFramePoolSize(leadFrames)),
      grid: new FrameGrid(scene.epochTdbS, frameRateHz),
      stats: new StatsTracker(this.host.nowMs(), shardCount, p),
      posScratch: new Float64Array(3 * (n + integratedParticles)),
      velScratch: new Float64Array(3 * (n + integratedParticles)),
      propagator,
      shards: [],
      packed: new Float64Array(packedPolynomialLength(n)),
      queue: [],
      samplePending: new Map(),
      stepPending: new Map(),
      waiters: [],
      sequence: 0,
      stepId: 0,
      inFlightSteps: 0,
      lastEmittedTdbS: scene.epochTdbS,
      cancelStats: null,
    };
  }

  /** Spawns the shard Workers, hands each its particles and waits until all are ready. */
  private async startShards(run: Run, generation: number): Promise<void> {
    const boundaries = partitionParticles(run.particleCount, run.options.k);
    const gm = Float64Array.from(run.scene.bodies.map((b) => b.gmM3PerS2));
    const ready: Array<Promise<void>> = [];
    for (let s = 0; s < run.options.k; s++) {
      const first = boundaries[s]!;
      const last = boundaries[s + 1]!;
      const channel = this.host.spawnShard(s);
      run.shards.push({ channel, firstParticle: first, particleCount: last - first });
      ready.push(
        new Promise<void>((resolve, reject) => {
          channel.onError((error) => reject(error));
          channel.onMessage((message) => {
            if (message.type === "shard-ready") resolve();
            else if (generation === this.generation) this.onShardMessage(run, message);
          });
        }),
      );
      channel.post({
        type: "shard-init",
        shardIndex: s,
        massiveCount: run.massiveCount,
        gmM3PerS2: gm.slice(),
        primaryIndex: run.scene.primaryIndex,
        eps: run.options.eps,
        pn: run.options.pn,
        positionM: Float64Array.from(run.scene.particles.positionM.slice(3 * first, 3 * last)),
        velocityMPerS: Float64Array.from(run.scene.particles.velocityMPerS.slice(3 * first, 3 * last)),
      });
    }
    await Promise.all(ready);
    // After the handshake, later failures of a shard are fatal for the run.
    for (const link of run.shards) link.channel.onError((error) => this.fail(error));
  }

  private emitInitialFrame(run: Run): void {
    const buffer = run.pool.acquire();
    const view = new Float64Array(buffer);
    const n = run.massiveCount;
    const scene = run.scene;
    for (let i = 0; i < n; i++) {
      const b = scene.bodies[i]!;
      view.set(b.positionM, FLOATS_PER_MASSIVE_BODY * i);
      view.set(b.velocityMPerS, FLOATS_PER_MASSIVE_BODY * i + 3);
    }
    view.set(scene.particles.positionM, FLOATS_PER_MASSIVE_BODY * n);
    this.send({ tTdbS: scene.epochTdbS, sequence: run.sequence, buffer, view, awaiting: 0 }, run);
    run.sequence++;
  }

  // ------------------------------------------------------------------ production loop

  /** Starts the production loop if it is not running. */
  private kick(): void {
    if (this.producing || this.run === null || this.failed) return;
    void this.produceLoop(this.run).catch((error: unknown) => this.fail(error));
  }

  private async produceLoop(run: Run): Promise<void> {
    this.producing = true;
    let sliceStart = this.host.nowMs();
    try {
      for (;;) {
        if (this.run !== run || this.failed || this.paused) return;
        const tk = run.grid.nextTimeTdbS();
        if (tk === null || tk > run.grid.targetTdbS(this.tPresentTdbS, run.leadFrames)) return;
        const start = this.host.nowMs();
        if (run.integrator.timeTdbS < tk) {
          if (run.inFlightSteps >= MAX_STEPS_IN_FLIGHT) {
            await new Promise<void>((resolve) => run.waiters.push(resolve));
            sliceStart = this.host.nowMs();
            continue;
          }
          this.massiveStep(run);
        } else {
          this.emitFrame(run, tk);
        }
        const now = this.host.nowMs();
        run.stats.addMassiveBusy(now - start);
        if (now - sliceStart > SLICE_MS) {
          await this.host.yieldToEventLoop();
          sliceStart = this.host.nowMs();
        }
      }
    } finally {
      this.producing = false;
      // A new run may have been installed while this loop was waiting or yielding.
      if (this.run !== null && this.run !== run) this.kick();
    }
  }

  /** One accepted massive step, handed to the particle strategy. */
  private massiveStep(run: Run): void {
    const integrator = run.integrator;
    const t0 = integrator.timeTdbS;
    const evals0 = integrator.forceEvalCount;
    const iterations0 = integrator.iterationCount;
    integrator.step();
    run.stats.recordMassiveStep(integrator.iterationCount - iterations0, integrator.forceEvalCount - evals0, integrator.timeTdbS - t0);
    if (run.propagator !== null) {
      const before = run.propagator.forceEvalCount;
      run.propagator.advanceMassiveStep(integrator.livePolynomial());
      run.stats.recordParticleEvals(run.propagator.forceEvalCount - before);
    } else if (run.options.mode === "C") {
      packPolynomial(integrator.livePolynomial(), run.packed);
      const stepId = run.stepId++;
      run.stepPending.set(stepId, run.shards.length);
      run.inFlightSteps++;
      // Structured clone at each `post`: the packing buffer is free again as soon as they return.
      for (const link of run.shards) link.channel.post({ type: "shard-step", stepId, packedPolynomial: run.packed });
    }
  }

  /** Samples frame instant `tk` (covered by the last accepted step) into a pool buffer and queues it. */
  private emitFrame(run: Run, tk: number): void {
    const buffer = run.pool.acquire();
    const view = new Float64Array(buffer);
    const n = run.massiveCount;
    run.integrator.denseOutputInto(tk, run.posScratch, run.velScratch);
    packStateFrame(run.posScratch, run.velScratch, n, run.integratedParticles, view);
    const frame: FrameInProgress = { tTdbS: tk, sequence: run.sequence, buffer, view, awaiting: 0 };
    const particleOffset = FLOATS_PER_MASSIVE_BODY * n;
    if (run.propagator !== null) {
      run.propagator.sampleInto(tk, view, particleOffset);
    } else if (run.options.mode === "C" && run.particleCount > 0) {
      frame.awaiting = run.shards.length;
      run.samplePending.set(frame.sequence, frame);
      for (const link of run.shards) link.channel.post({ type: "shard-sample", requestId: frame.sequence, tTdbS: tk });
    }
    run.stats.recordEmittedSimSeconds(tk - run.lastEmittedTdbS);
    run.grid.advance();
    run.lastEmittedTdbS = tk;
    run.sequence++;
    run.queue.push(frame);
    this.flush(run);
  }

  /** Sends, in order, the frames at the head of the queue that are complete. */
  private flush(run: Run): void {
    while (run.queue.length > 0 && run.queue[0]!.awaiting === 0) this.send(run.queue.shift()!, run);
  }

  private send(frame: FrameInProgress, run: Run): void {
    this.host.postToMain(
      {
        type: "frame",
        tTdbS: frame.tTdbS,
        layoutVersion: run.layoutVersion,
        sequence: frame.sequence,
        sentAtMs: this.host.timeOriginMs() + this.host.nowMs(),
        buffer: frame.buffer,
      },
      [frame.buffer],
    );
  }

  // ------------------------------------------------------------------ shard answers (mode C)

  private onShardMessage(run: Run, message: FromShardMessage): void {
    if (this.run !== run) return;
    switch (message.type) {
      case "shard-report": {
        run.stats.addShardBusy(message.shardIndex, message.computeMs);
        run.stats.recordParticleEvals(message.particleEvals);
        const remaining = (run.stepPending.get(message.stepId) ?? 1) - 1;
        if (remaining <= 0) {
          run.stepPending.delete(message.stepId);
          run.inFlightSteps--;
          for (const wake of run.waiters.splice(0)) wake();
          this.kick();
        } else {
          run.stepPending.set(message.stepId, remaining);
        }
        break;
      }
      case "shard-samples": {
        run.stats.addShardBusy(message.shardIndex, message.computeMs);
        const frame = run.samplePending.get(message.requestId);
        if (frame === undefined) return;
        const link = run.shards[message.shardIndex]!;
        frame.view.set(message.positionM, FLOATS_PER_MASSIVE_BODY * run.massiveCount + 3 * link.firstParticle);
        frame.awaiting--;
        if (frame.awaiting === 0) run.samplePending.delete(message.requestId);
        this.flush(run);
        break;
      }
      case "shard-error":
        this.fail(new Error(`particle shard ${message.shardIndex}: ${message.message}`));
        break;
      case "shard-ready":
        break;
    }
  }

  // ------------------------------------------------------------------ stats, errors, teardown

  private postStats(run: Run): void {
    if (this.run !== run) return;
    const stats = run.stats.closeWindow(this.host.nowMs(), this.host.timeOriginMs(), run.pool.allocationCount);
    this.host.postToMain({ type: "stats", stats });
  }

  private postError(code: ErrorCode, message: string): void {
    this.host.postToMain({ type: "error", code, message });
  }

  private fail(error: unknown): void {
    if (this.failed) return;
    this.failed = true;
    this.postError("internal-error", describeError(error));
    this.teardown();
  }

  private teardown(): void {
    const run = this.run;
    this.run = null;
    if (run !== null) this.disposeRun(run);
  }

  private disposeRun(run: Run): void {
    run.cancelStats?.();
    run.cancelStats = null;
    for (const link of run.shards) link.channel.terminate();
    run.shards.length = 0;
    for (const wake of run.waiters.splice(0)) wake();
  }
}

function describeError(error: unknown): string {
  return error instanceof Error ? `${error.name}: ${error.message}` : String(error);
}
