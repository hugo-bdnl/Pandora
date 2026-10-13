/**
 * Simulation Worker engine: implements the I1 protocol (`contracts/messages.ts`) on top of `sim-core`.
 * Host independent (see `host.ts`); entry files wire it to a Web Worker or to Node `worker_threads`.
 * The engine contains no physics: it steps the massive `Ias15Integrator`, hands the polynomials to the particle
 * shards of the chosen ADR-0009 strategy, samples frames on the fixed grid of sequences.md 2.1 and posts them
 * in a pool of transferable buffers (ADR-0007).
 *
 * Modes (SimulationOptions.mode):
 * - A: the particles are inside the integrator (reference of the D4 tests; massive and particle steps coupled);
 * - B and C (D21, ADR-0009): the massive integrator runs ahead in a `MassiveTrack` (ring of polynomials); the
 *   particles are propagated BLOCK by block (dt_max = 32 d, dyadic sub-steps) by `k` shards: C posts the new
 *   polynomials (`ring-push`) and `block-run` to `k` shard Workers and waits for their `block-report`; B runs the
 *   same orchestration with ONE shard in this thread through a loopback channel (B == C(k = 1)). A frame t_k
 *   is produced only when t_k <= t_V, the end of the last validated block (ADR-0009 rule 4); the massive part
 *   comes from the ring, the particle part from the shards' dense output of that block (sampled before the next
 *   block starts).
 *
 * Production rule (rule 2 of sequences.md 2.1): frames t_k <= tPresent + leadFrames * delta, nothing
 * beyond. Particle blocks run AHEAD (ADR-0009 rule 4): the target of the validated time t_V is the end of the block
 * that contains tPresent + leadFrames * delta, plus one block; `block-run(m + 1)` is posted as soon as block m is
 * validated (after the frames of m that are due have been requested), so that the massive integrator, the shards and
 * the frame sampling work in parallel and a frame never waits for a block at constant warp. The dense-output records
 * of the blocks are kept by the shards (`SHARD_RECORD_SETS`) until `block-retire`. Limit: when the frame spacing exceeds
 * about two blocks (more than ~10 years/s at 60 Hz) a forced block start may overwrite a record set that a later warp
 * decrease would need; sampling it then fails with an explicit `shard-error` (-> `internal-error`), never silently. Nothing is started while paused.
 *
 * Pre-integration (A14, mode C only: in B the shard shares the thread): while block m is in flight the massive integrator, otherwise idle, already integrates block m + 1
 * (one natural step per iteration of the production loop, which yields to the event loop every `SLICE_MS`, so the
 * `shard-sample` answers are not delayed), so that `ring-push(m + 1)` + `block-run(m + 1)` leave at the validation of m without
 * massive work on the critical path. Only the integration moves in time: the polynomials are still posted to the shards at
 * the start of their block, in the same messages and order, and the step sequence depends only on the state (ADR-0009 rules
 * 1 and 9). The ring therefore holds one more block (about 7 MB at n = 300); the Worker has no hard synchronisation (no
 * generation change in the prototype), the one of `Simulation` / `MassiveTrack.cutAt` discards polynomials after the cut.
 * `paused` (setClock) is sticky until `setClock { paused: false }`.
 *
 * Steady state allocates no ArrayBuffer for frames (pool; `bufferAllocCount` counts the exceptions).
 * Generations: the prototype stays in generation 0 (no rollback, no events); the field is on every message.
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
import { PARTICLE_DT_MAX_S } from "../sim-core/constants/constants.ts";
import { validateSceneDescription } from "../sim-core/ephemeris/scene-validation.ts";
import { Ias15Integrator } from "../sim-core/integrators/ias15.ts";
import { partitionParticles } from "../sim-core/particles/test-particle-propagator.ts";
import { MassiveTrack } from "../sim-core/simulation/massive-track.ts";
import { resolveSimulationOptions } from "../sim-core/simulation/simulation.ts";
import type { ResolvedSimulationOptions } from "../sim-core/simulation/simulation.ts";
import { packStateFrame } from "../sim-core/simulation/pack-state-frame.ts";
import { FrameGrid } from "./frame-grid.ts";
import { FramePool } from "./frame-pool.ts";
import type { ShardChannel, WorkerHost } from "./host.ts";
import { LoopbackShardChannel } from "./loopback-shard.ts";
import { SHARD_RECORD_SETS } from "./shard-protocol.ts";
import type { FromShardMessage } from "./shard-protocol.ts";
import { StatsTracker } from "./stats-tracker.ts";

/** Computation time after which the production loop yields to the event loop (to read `demand` / `release`). */
const SLICE_MS = 6;
const STATS_PERIOD_MS = 1000;
/** Generation of the prototype (no rollback, no event: spec 001 section 11). */
const GENERATION = 0;

interface FrameInProgress {
  readonly tTdbS: number;
  readonly sequence: number;
  readonly buffer: ArrayBuffer;
  readonly view: Float64Array;
  /** Shard answers still missing (modes B and C); 0 = ready to send. */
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
  /** Massive side of modes B and C (null in mode A). */
  readonly track: MassiveTrack | null;
  readonly pool: FramePool;
  readonly grid: FrameGrid;
  readonly stats: StatsTracker;
  readonly posScratch: Float64Array;
  readonly velScratch: Float64Array;
  readonly shards: ShardLink[];
  readonly queue: FrameInProgress[];
  readonly samplePending: Map<number, FrameInProgress>;
  readonly waiters: Array<() => void>;
  sequence: number;
  lastEmittedTdbS: number;
  cancelStats: (() => void) | null;
  /** Index of the next block to start (modes B and C). */
  blockIndex: number;
  /** Polynomials integrated ahead (pre-integration) that the shards have not received yet; sent with the next `block-run`. */
  readonly aheadPushes: Float64Array[];
  /** End of the last validated block, s TDB: frames with t_k <= this can be produced (t_V). */
  validatedTdbS: number;
  /** Blocks before this index are retired: no frame of them can be requested any more (their records and massive polynomials are freed). */
  retiredBlocks: number;
  /** Frames that were due while their block was not validated (a frame waited for a block); diagnostics. */
  blockWaits: number;
  /** Instant of the last frame counted in `blockWaits`. */
  lastWaitTk: number;
  /** Mode B: time of the first (synchronous) slice of a block inside the current loop iteration; counted by its `block-report`, not by the loop. */
  inlineShardMs: number;
  /** Shard reports still awaited for the block in flight (0 = none). */
  blockReportsPending: number;
  /** Sub-steps reported so far for the block in flight. */
  blockSubsteps: number;
  cancelled: boolean;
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

  /** Frames that had to wait for a particle block since the last `init` (0 at constant warp once the first blocks are ahead). Diagnostics. */
  get framesDelayedByBlocks(): number {
    return this.run?.blockWaits ?? 0;
  }

  /** Time reached by the massive integrator, s TDB (ahead of the validated time; modes B and C), or null before `init`. Diagnostics. */
  get massiveTimeTdbS(): number | null {
    return this.run?.integrator.timeTdbS ?? null;
  }

  /** End of the last validated particle block, s TDB (t_V of ADR-0009; modes B and C), or null before `init`. Diagnostics. */
  get validatedTimeTdbS(): number | null {
    return this.run?.validatedTdbS ?? null;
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
    if (options.mode !== "A") await this.startShards(run, generation);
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
    if (integratedParticles > 0) {
      pos.set(scene.particles.positionM, 3 * n);
      vel.set(scene.particles.velocityMPerS, 3 * n);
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
      track: options.mode === "A" ? null : new MassiveTrack(integrator, false),
      pool: new FramePool(frameBytes, minimumFramePoolSize(leadFrames)),
      grid: new FrameGrid(scene.epochTdbS, frameRateHz),
      stats: new StatsTracker(this.host.nowMs(), shardCount, p),
      posScratch: new Float64Array(3 * (n + integratedParticles)),
      velScratch: new Float64Array(3 * (n + integratedParticles)),
      shards: [],
      queue: [],
      samplePending: new Map(),
      waiters: [],
      sequence: 0,
      lastEmittedTdbS: scene.epochTdbS,
      cancelStats: null,
      blockIndex: 0,
      aheadPushes: [],
      retiredBlocks: 0,
      inlineShardMs: 0,
      blockWaits: 0,
      lastWaitTk: Number.NaN,
      validatedTdbS: scene.epochTdbS,
      blockReportsPending: 0,
      blockSubsteps: 0,
      cancelled: false,
    };
  }

  /** Creates the shards (Workers in mode C, one loopback shard in mode B), hands each its particles and waits until all are ready. */
  private async startShards(run: Run, generation: number): Promise<void> {
    const shardCount = run.options.mode === "C" ? run.options.k : 1;
    const boundaries = partitionParticles(run.particleCount, shardCount);
    const gm = Float64Array.from(run.scene.bodies.map((b) => b.gmM3PerS2));
    const radius = Float64Array.from(run.scene.bodies.map((b) => b.radiusM));
    const ready: Array<Promise<void>> = [];
    for (let s = 0; s < shardCount; s++) {
      const first = boundaries[s]!;
      const last = boundaries[s + 1]!;
      const channel = run.options.mode === "C" ? this.host.spawnShard(s) : new LoopbackShardChannel(() => this.host.nowMs(), () => this.host.yieldToEventLoop());
      run.shards.push({ channel, firstParticle: first, particleCount: last - first });
      ready.push(
        new Promise<void>((resolve, reject) => {
          channel.onError((error) => reject(error));
          channel.onMessage((message) => {
            if (message.type === "shard-ready") resolve();
            else if (message.type === "shard-error") {
              // Before the handshake this rejects `ready`; after it the promise is settled, so the error must also reach the engine.
              reject(new Error(message.message));
              if (generation === this.generation) this.onShardMessage(run, message);
            } else if (generation === this.generation) this.onShardMessage(run, message);
          });
        }),
      );
      channel.post({
        type: "shard-init",
        shardIndex: s,
        massiveCount: run.massiveCount,
        gmM3PerS2: gm.slice(),
        radiusM: radius.slice(),
        primaryIndex: run.scene.primaryIndex,
        primaryPositionM: run.scene.primaryIndex >= 0 ? Float64Array.from(run.scene.bodies[run.scene.primaryIndex]!.positionM) : new Float64Array(3),
        eps: run.options.eps,
        pn: run.options.pn,
        gridOriginTdbS: run.scene.epochTdbS,
        dtMaxS: PARTICLE_DT_MAX_S,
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
    let yieldAfterStep = false;
    try {
      for (;;) {
        if (this.run !== run || this.failed || this.paused) return;
        const tk = run.grid.nextTimeTdbS();
        if (tk === null) return;
        const target = run.grid.targetTdbS(this.tPresentTdbS, run.leadFrames);
        const start = this.host.nowMs();
        if (run.track === null) {
          if (tk > target) return;
          if (run.integrator.timeTdbS < tk) this.massiveStepGlobal(run);
          else this.emitFrame(run, tk);
        } else if (tk <= target) {
          if (tk <= run.validatedTdbS) {
            this.emitFrame(run, tk);
            this.retireBlocks(run);
          } else {
            // A due frame is not validated yet: the block is late (counted; zero at constant warp once ahead).
            if (tk !== run.lastWaitTk) {
              run.lastWaitTk = tk;
              run.blockWaits++;
            }
            if (run.blockReportsPending > 0) {
              // The block in flight is late: use the wait to integrate the next one (pre-integration) instead of idling.
              if (!this.preIntegrateStep(run, target)) {
                await new Promise<void>((resolve) => run.waiters.push(resolve));
                sliceStart = this.host.nowMs();
                continue;
              }
              // A frame is waiting for the block in flight: its report must not wait behind another massive step.
              yieldAfterStep = true;
            } else {
              this.startBlock(run);
            }
          }
        } else if (!this.startAheadBlock(run, target) && !this.preIntegrateStep(run, target)) {
          return;
        }
        const now = this.host.nowMs();
        run.stats.addMassiveBusy(Math.max(0, now - start - run.inlineShardMs));
        run.inlineShardMs = 0;
        if (yieldAfterStep || now - sliceStart > SLICE_MS) {
          yieldAfterStep = false;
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

  /**
   * Block anticipation (ADR-0009 rule 4): starts block m when t_V is below the end of the block that contains `target`
   * plus one block, nothing is in flight and the shards have a free record set. Returns false when there is nothing to do.
   */
  private startAheadBlock(run: Run, target: number): boolean {
    if (!Number.isFinite(target) || run.blockReportsPending > 0) return false;
    const targetBlock = Math.max(0, Math.floor((target - run.scene.epochTdbS) / PARTICLE_DT_MAX_S));
    const m = run.blockIndex;
    if (m >= targetBlock + 2) return false;
    this.retireBlocks(run);
    if (m - run.retiredBlocks >= SHARD_RECORD_SETS) return false;
    this.startBlock(run);
    return true;
  }

  /**
   * Pre-integration (A14): while a block is in flight, takes ONE natural massive step towards the end of the next block to
   * start, if the production rule will start it. Returns false when there is nothing to do (nothing in flight, block not needed
   * yet, already covered). The polynomials wait in `aheadPushes` for their `ring-push`. In place of idling: the shards work.
   */
  private preIntegrateStep(run: Run, target: number): boolean {
    // Mode B: the shard computes in this very thread, so integrating ahead would only take its time slices (no parallelism).
    if (run.track === null || run.options.mode !== "C" || !Number.isFinite(target) || run.blockReportsPending <= 0) return false;
    const targetBlock = Math.max(0, Math.floor((target - run.scene.epochTdbS) / PARTICLE_DT_MAX_S));
    const next = run.blockIndex;
    if (next >= targetBlock + 2) return false;
    const integrator = run.integrator;
    if (integrator.timeTdbS >= run.scene.epochTdbS + (next + 1) * PARTICLE_DT_MAX_S) return false;
    const t0 = integrator.timeTdbS;
    const evals0 = integrator.forceEvalCount;
    const iterations0 = integrator.iterationCount;
    run.track.stepOnce((entry) => run.aheadPushes.push(entry.packed));
    run.stats.recordMassiveSteps(1, integrator.iterationCount - iterations0, integrator.forceEvalCount - evals0, integrator.timeTdbS - t0);
    return true;
  }

  /** Retires the validated blocks whose frames are all behind us (every future frame is after `lastEmittedTdbS`): shards free their records. */
  private retireBlocks(run: Run): void {
    while (run.retiredBlocks < run.blockIndex - (run.blockReportsPending > 0 ? 1 : 0)) {
      const j = run.retiredBlocks;
      if (run.scene.epochTdbS + (j + 1) * PARTICLE_DT_MAX_S > run.lastEmittedTdbS) break;
      for (const link of run.shards) link.channel.post({ type: "block-retire", generation: GENERATION, blockIndex: j });
      run.retiredBlocks = j + 1;
    }
  }

  /** Mode A: one accepted step of the global integrator (particles inside it). */
  private massiveStepGlobal(run: Run): void {
    const integrator = run.integrator;
    const t0 = integrator.timeTdbS;
    const evals0 = integrator.forceEvalCount;
    const iterations0 = integrator.iterationCount;
    integrator.step();
    run.stats.recordMassiveStep(integrator.iterationCount - iterations0, integrator.forceEvalCount - evals0, integrator.timeTdbS - t0);
  }

  /**
   * Starts the next block (modes B and C): the massive integrator runs ahead until it covers the block end, the new
   * polynomials go to every shard (`ring-push`), then `block-run`. The frames of validated blocks that are due have
   * been requested before this point (messages to a shard are processed in order); the ring keeps the blocks that
   * are not retired yet.
   */
  private startBlock(run: Run): void {
    const track = run.track!;
    const m = run.blockIndex;
    const blockEndTdbS = run.scene.epochTdbS + (m + 1) * PARTICLE_DT_MAX_S;
    track.ring.dropBefore(run.scene.epochTdbS + run.retiredBlocks * PARTICLE_DT_MAX_S);
    const integrator = run.integrator;
    const t0 = integrator.timeTdbS;
    const evals0 = integrator.forceEvalCount;
    const iterations0 = integrator.iterationCount;
    const steps0 = integrator.acceptedStepCount;
    // Starts with what the pre-integration already produced (same polynomials, same order as without it).
    const pushed = run.aheadPushes.splice(0);
    track.advanceToCover(blockEndTdbS, (entry) => pushed.push(entry.packed));
    run.stats.recordMassiveSteps(
      integrator.acceptedStepCount - steps0,
      integrator.iterationCount - iterations0,
      integrator.forceEvalCount - evals0,
      integrator.timeTdbS - t0,
    );
    run.blockReportsPending = run.shards.length;
    run.blockSubsteps = 0;
    run.blockIndex = m + 1;
    const postStart = this.host.nowMs();
    for (const link of run.shards) {
      if (pushed.length > 0) link.channel.post({ type: "ring-push", generation: GENERATION, polynomials: pushed });
      link.channel.post({ type: "block-run", generation: GENERATION, blockIndex: m });
    }
    if (run.options.mode === "B") run.inlineShardMs += this.host.nowMs() - postStart;
  }

  /** Samples frame instant `tk` into a pool buffer and queues it. Mode A: dense output of the last step; B and C: t_k <= t_V. */
  private emitFrame(run: Run, tk: number): void {
    const buffer = run.pool.acquire();
    const view = new Float64Array(buffer);
    const n = run.massiveCount;
    const frame: FrameInProgress = { tTdbS: tk, sequence: run.sequence, buffer, view, awaiting: 0 };
    if (run.track === null) {
      run.integrator.denseOutputInto(tk, run.posScratch, run.velScratch);
      packStateFrame(run.posScratch, run.velScratch, n, run.integratedParticles, view);
    } else {
      if (tk === run.track.timeTdbS) {
        const s = run.integrator.state();
        packStateFrame(s.positionM, s.velocityMPerS, n, 0, view);
      } else {
        run.track.stateAtInto(tk, run.posScratch, run.velScratch);
        packStateFrame(run.posScratch, run.velScratch, n, 0, view);
      }
      if (run.particleCount > 0) {
        frame.awaiting = run.shards.length;
        run.samplePending.set(frame.sequence, frame);
        for (const link of run.shards) {
          link.channel.post({ type: "shard-sample", generation: GENERATION, requestId: frame.sequence, tTdbS: tk });
        }
      }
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

  // ------------------------------------------------------------------ shard answers (modes B and C)

  private onShardMessage(run: Run, message: FromShardMessage): void {
    if (this.run !== run) return;
    switch (message.type) {
      case "block-report": {
        if (message.generation !== GENERATION) return; // stale generation: ignored (ADR-0009 rule 8)
        // Mode B computes in this thread (sliced, outside the timed iterations of the production loop): massive Worker busy time.
        if (run.options.mode === "C") run.stats.addShardBusy(message.shardIndex, message.computeMs);
        else run.stats.addMassiveBusy(message.computeMs);
        run.stats.recordParticleEvals(message.particleEvals);
        run.blockSubsteps += message.particleSteps;
        run.blockReportsPending--;
        if (run.blockReportsPending <= 0) {
          run.blockReportsPending = 0;
          run.validatedTdbS = run.scene.epochTdbS + (message.blockIndex + 1) * PARTICLE_DT_MAX_S;
          run.stats.recordParticleBlock(run.blockSubsteps, PARTICLE_DT_MAX_S);
          for (const wake of run.waiters.splice(0)) wake();
          this.kick();
        }
        break;
      }
      case "shard-samples": {
        if (message.generation !== GENERATION) return;
        if (run.options.mode === "C") run.stats.addShardBusy(message.shardIndex, message.computeMs);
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
    const extras = {
      ringLength: run.track?.ring.length ?? 0,
      validatedLagS: run.track === null ? 0 : run.integrator.timeTdbS - run.validatedTdbS,
      framesDelayedByBlocks: run.track === null ? 0 : run.blockWaits,
    };
    const stats = run.stats.closeWindow(this.host.nowMs(), this.host.timeOriginMs(), run.pool.allocationCount, extras);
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
    run.cancelled = true;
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
