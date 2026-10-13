/**
 * SimClient: main-thread side of the Worker protocol (I1, ADR-0007).
 *
 * Per rendered frame (`update`): advance the PresentationClock, send `demand`, bracket the presented
 * time in the StateBuffer, interpolate (Hermite / linear), release consumed buffers. Incoming messages
 * are validated at the boundary (`validateFromWorkerMessage`); frames are only stored, never copied.
 *
 * Reads simulation output, never changes it (rendering rule 2).
 */
import {
  DEFAULT_FRAME_RATE_HZ,
  DEFAULT_LEAD_FRAMES,
  validateFromWorkerMessage,
  type BodyDescriptor,
  type FromWorkerMessage,
  type ReadyMessage,
  type SimulationOptions,
  type ToWorkerMessage,
  type WorkerStats,
} from "../contracts/index.ts";
import { createInterpolatedState, interpolateFrames, type InterpolatedState } from "./interpolator.ts";
import { PresentationClock } from "./presentation-clock.ts";
import { StateBuffer } from "./state-buffer.ts";
import type { WorkerPort } from "./worker-port.ts";

/** Observer for instrumentation (PerfProbe, I3). All callbacks are optional and must not throw. */
export interface SimClientHooks {
  /** Called after each message handler, with its duration and, for frames, the transfer latency. */
  readonly onMessageHandled?: (type: FromWorkerMessage["type"], handlerMs: number, latencyMs: number | null) => void;
  readonly onStats?: (stats: WorkerStats) => void;
  /** Worker `error` message or Worker failure after `ready` (before `ready` the `start()` promise rejects). */
  readonly onError?: (error: Error) => void;
}

/** Wall clocks, injectable for tests. */
export interface BridgeClocks {
  /** High resolution monotonic clock, ms (performance.now). */
  readonly nowMs: () => number;
  /** Epoch-based clock comparable with the Worker `sentAtMs` (timeOrigin + now). */
  readonly wallMs: () => number;
}

export const DEFAULT_CLOCKS: BridgeClocks = {
  nowMs: () => performance.now(),
  wallMs: () => performance.timeOrigin + performance.now(),
};

export interface SimClientConfig {
  readonly port: WorkerPort;
  readonly sceneUrl: string;
  readonly options: SimulationOptions;
  /** Simulated seconds per real second. */
  readonly warpSimSPerRealS: number;
  readonly frameRateHz?: number;
  readonly leadFrames?: number;
  readonly hooks?: SimClientHooks;
  readonly clocks?: BridgeClocks;
}

export interface BridgeCounters {
  framesReceived: number;
  framesRejected: number;
  invalidMessages: number;
  clockClamps: number;
  /** Informative: groups of clamped ticks less than 50 ms apart (A16). CA-33 stays on `clockClamps`. */
  clockClampEvents: number;
  clockGapLosses: number;
  starvedUpdates: number;
}

export class SimClient {
  private readonly port: WorkerPort;
  private readonly hooks: SimClientHooks;
  private readonly clocks: BridgeClocks;
  private readonly buffer = new StateBuffer();
  private readonly releaseScratch: ArrayBuffer[] = [];
  private readonly warpSimSPerRealS: number;
  private readonly initMessage: ToWorkerMessage;

  private ready: ReadyMessage | null = null;
  private clock: PresentationClock | null = null;
  private state: InterpolatedState | null = null;
  private latestStats: WorkerStats | null = null;
  private clockStarted = false;
  private resolveReady: ((r: ReadyMessage) => void) | null = null;
  private rejectReady: ((e: Error) => void) | null = null;
  private disposed = false;

  readonly counters: BridgeCounters = {
    framesReceived: 0,
    framesRejected: 0,
    invalidMessages: 0,
    clockClamps: 0,
    clockClampEvents: 0,
    clockGapLosses: 0,
    starvedUpdates: 0,
  };

  constructor(config: SimClientConfig) {
    this.port = config.port;
    this.hooks = config.hooks ?? {};
    this.clocks = config.clocks ?? DEFAULT_CLOCKS;
    this.warpSimSPerRealS = config.warpSimSPerRealS;
    this.initMessage = {
      type: "init",
      sceneUrl: config.sceneUrl,
      options: config.options,
      frameRateHz: config.frameRateHz ?? DEFAULT_FRAME_RATE_HZ,
      leadFrames: config.leadFrames ?? DEFAULT_LEAD_FRAMES,
    };
    this.port.addEventListener("message", (e) => this.onMessage(e.data));
    this.port.addEventListener("error", (e) => this.fail(new Error(`Worker error: ${e.message}`)));
  }

  /** Sends `init` and resolves with `ready` (first frame follows). Rejects on `error` or Worker failure. */
  start(): Promise<ReadyMessage> {
    return new Promise<ReadyMessage>((resolve, reject) => {
      this.resolveReady = resolve;
      this.rejectReady = reject;
      this.port.postMessage(this.initMessage);
    });
  }

  get bodies(): readonly BodyDescriptor[] {
    return this.ready?.bodies ?? [];
  }

  get workerStats(): WorkerStats | null {
    return this.latestStats;
  }

  get presentedTimeTdbS(): number {
    return this.clock?.timeTdbS ?? Number.NaN;
  }

  /**
   * One display frame. Returns the interpolated state at the presented time, or null while fewer than
   * two frames are available (start-up) or the Worker is starved. The returned object is reused.
   */
  update(nowMs: number): InterpolatedState | null {
    const ready = this.ready;
    const clock = this.clock;
    const state = this.state;
    if (this.disposed || ready === null || clock === null || state === null) return null;

    if (!this.clockStarted) {
      // Start-up: ask the Worker to run ahead of T0 until two frames bracket the presented time.
      this.port.postMessage({ type: "demand", tPresentTdbS: clock.timeTdbS, warpSimSPerRealS: clock.warp });
      if (this.buffer.length < 2) return null;
      clock.start(nowMs);
      this.clockStarted = true;
    }

    const tPresent = clock.tick(nowMs, this.buffer.latestTimeTdbS);
    this.counters.clockClamps = clock.clampCount;
    this.counters.clockClampEvents = clock.clampEventCount;
    this.counters.clockGapLosses = clock.gapLossCount;
    this.port.postMessage({ type: "demand", tPresentTdbS: tPresent, warpSimSPerRealS: clock.isPaused ? 0 : clock.warp });

    const bracket = this.buffer.bracket(tPresent);
    this.releaseConsumed();
    if (bracket === null) {
      this.counters.starvedUpdates++;
      return null;
    }
    interpolateFrames(state, bracket.a.data, bracket.a.tTdbS, bracket.b.data, bracket.b.tTdbS, tPresent);
    return state;
  }

  setPaused(paused: boolean): void {
    this.clock?.setPaused(paused);
    this.port.postMessage({ type: "setClock", warpSimSPerRealS: this.warpSimSPerRealS, paused });
  }

  dispose(): void {
    this.disposed = true;
    this.port.terminate();
  }

  private releaseConsumed(): void {
    const scratch = this.releaseScratch;
    scratch.length = 0;
    this.buffer.takeConsumed(scratch);
    if (scratch.length > 0) {
      const buffers = scratch.slice();
      this.port.postMessage({ type: "release", buffers }, buffers);
    }
  }

  private onMessage(data: unknown): void {
    const t0 = this.clocks.nowMs();
    const receivedWallMs = this.clocks.wallMs();
    const parsed = validateFromWorkerMessage(data, this.ready ? { frameByteLength: this.ready.frameByteLength } : {});
    if (!parsed.ok) {
      this.counters.invalidMessages++;
      console.error(`[bridge] invalid message from Worker: ${parsed.error}`);
      return;
    }
    const msg = parsed.value;
    let latencyMs: number | null = null;
    switch (msg.type) {
      case "ready":
        this.onReady(msg);
        break;
      case "frame":
        latencyMs = receivedWallMs - msg.sentAtMs;
        this.onFrame(msg);
        break;
      case "stats":
        this.latestStats = msg.stats;
        this.hooks.onStats?.(msg.stats);
        break;
      case "error":
        this.fail(new Error(`Worker error [${msg.code}]: ${msg.message}`));
        break;
    }
    this.hooks.onMessageHandled?.(msg.type, this.clocks.nowMs() - t0, latencyMs);
  }

  private onReady(msg: ReadyMessage): void {
    this.ready = msg;
    this.clock = new PresentationClock(msg.t0TdbS, this.warpSimSPerRealS);
    this.state = createInterpolatedState(msg.bodies.length, msg.particleCount);
    this.resolveReady?.(msg);
    this.resolveReady = null;
    this.rejectReady = null;
  }

  private onFrame(msg: Extract<FromWorkerMessage, { type: "frame" }>): void {
    const ready = this.ready;
    if (ready === null || msg.layoutVersion !== ready.layoutVersion) {
      this.counters.framesRejected++;
      return;
    }
    this.counters.framesReceived++;
    const accepted = this.buffer.push({
      tTdbS: msg.tTdbS,
      sequence: msg.sequence,
      sentAtMs: msg.sentAtMs,
      buffer: msg.buffer,
      data: new Float64Array(msg.buffer),
    });
    if (!accepted) {
      this.counters.framesRejected++;
      const buffers = [msg.buffer];
      this.port.postMessage({ type: "release", buffers }, buffers);
    }
  }

  private fail(error: Error): void {
    if (this.rejectReady !== null) {
      this.rejectReady(error);
      this.rejectReady = null;
      this.resolveReady = null;
    } else {
      console.error(`[bridge] ${error.message}`);
      this.hooks.onError?.(error);
    }
  }
}
