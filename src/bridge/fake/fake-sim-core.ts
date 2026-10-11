/**
 * FakeSimCore: protocol-level stand-in for `sim-worker` (I1), producing Keplerian StateFrames.
 * Implements the frame grid of sequences.md 2.1 (fixed grid, restart at the last emitted frame on a warp
 * change, `lead` frames ahead of the latest demand, nothing when paused / warp 0), a transferable buffer
 * pool, and `stats`. Free of Worker globals so it runs in Node tests and in a real Worker alike.
 *
 * Differences with the real Worker (to be removed at L3): no IAS15, no scene fetch (the scene URL is
 * "fake:r1" or "fake:bench"), frames are computed synchronously inside the `demand` handler, and the
 * fields `stepsPerSimYear`, `meanIterationsPerStep`, `forceEvalsPerS` are reported as 0.
 */
import {
  DEFAULT_FRAME_RATE_HZ,
  DEFAULT_LEAD_FRAMES,
  minimumFramePoolSize,
  stateFrameByteLength,
  validateToWorkerMessage,
  type ErrorCode,
  type FromWorkerMessage,
  type InitMessage,
  type WorkerStats,
} from "../../contracts/index.ts";
import { SECONDS_PER_JULIAN_YEAR, createFakeScene, sampleFakeScene, type FakeScene } from "./fake-scene.ts";

export type PostFn = (message: FromWorkerMessage, transfer: Transferable[]) => void;

export interface FakeSimClocks {
  readonly nowMs: () => number;
  readonly wallMs: () => number;
}

const SCENE_URL = /^fake:(r1|bench)$/;
/** Production is suspended when this many buffers are out and not released (back-pressure). */
const OUTSTANDING_MARGIN = 4;

export class FakeSimCore {
  private scene: FakeScene | null = null;
  private frameRateHz = DEFAULT_FRAME_RATE_HZ;
  private leadFrames = DEFAULT_LEAD_FRAMES;
  private frameByteLength = 0;

  private tGridTdbS = 0;
  private framesSinceGrid = 0;
  private lastEmittedTdbS = 0;
  private gridWarp = Number.NaN;
  private sequence = 0;
  private paused = false;

  private readonly pool: ArrayBuffer[] = [];
  private allocated = 0;
  private bufferAllocCount = 0;

  private busyMs = 0;
  private windowStartMs: number;
  private windowStartSimTdbS = 0;

  private readonly post: PostFn;
  private readonly clocks: FakeSimClocks;

  constructor(post: PostFn, clocks: FakeSimClocks) {
    this.post = post;
    this.clocks = clocks;
    this.windowStartMs = clocks.nowMs();
  }

  handle(data: unknown): void {
    const parsed = validateToWorkerMessage(data);
    if (!parsed.ok) {
      const isInit = typeof data === "object" && data !== null && (data as { type?: unknown }).type === "init";
      this.sendError(isInit ? "options-invalid" : "internal-error", `invalid message: ${parsed.error}`);
      return;
    }
    const msg = parsed.value;
    switch (msg.type) {
      case "init":
        this.init(msg);
        break;
      case "demand":
        if (this.scene !== null) this.produce(msg.tPresentTdbS, msg.warpSimSPerRealS);
        break;
      case "setClock":
        this.paused = msg.paused;
        break;
      case "release":
        for (const b of msg.buffers) {
          if (b.byteLength === this.frameByteLength) this.pool.push(b);
        }
        break;
    }
  }

  /** Emits the 1 Hz `stats` message (called by the Worker entry on a timer). */
  emitStats(): void {
    const now = this.clocks.nowMs();
    const elapsedS = Math.max(1e-9, (now - this.windowStartMs) / 1000);
    const simYears = (this.lastEmittedTdbS - this.windowStartSimTdbS) / SECONDS_PER_JULIAN_YEAR;
    const stats: WorkerStats = {
      simYearsPerS: simYears / elapsedS,
      busyRatio: [{ workerId: 0, role: "massive", busyRatio: Math.min(1, this.busyMs / 1000 / elapsedS) }],
      stepsPerSimYear: 0,
      meanIterationsPerStep: 0,
      forceEvalsPerS: 0,
      bufferAllocCount: this.bufferAllocCount,
      sentAtMs: this.clocks.wallMs(),
    };
    this.windowStartMs = now;
    this.windowStartSimTdbS = this.lastEmittedTdbS;
    this.busyMs = 0;
    this.post({ type: "stats", stats }, []);
  }

  private init(msg: InitMessage): void {
    const match = SCENE_URL.exec(msg.sceneUrl);
    if (match === null) {
      this.sendError("scene-fetch-failed", `fake Worker only serves "fake:r1" and "fake:bench", got "${msg.sceneUrl}"`);
      return;
    }
    const frameRateHz = msg.frameRateHz ?? DEFAULT_FRAME_RATE_HZ;
    const leadFrames = msg.leadFrames ?? DEFAULT_LEAD_FRAMES;
    if (!(Number.isFinite(frameRateHz) && frameRateHz > 0) || !Number.isInteger(leadFrames) || leadFrames < 1) {
      this.sendError("options-invalid", "frameRateHz must be finite > 0 and leadFrames an integer >= 1");
      return;
    }
    this.frameRateHz = frameRateHz;
    this.leadFrames = leadFrames;
    const scene = createFakeScene(match[1] as "r1" | "bench");
    this.scene = scene;
    this.frameByteLength = stateFrameByteLength(scene.bodies.length, scene.particleOrbits.length);
    this.tGridTdbS = scene.t0TdbS;
    this.framesSinceGrid = 0;
    this.lastEmittedTdbS = scene.t0TdbS;
    this.windowStartSimTdbS = scene.t0TdbS;
    this.post(
      {
        type: "ready",
        t0TdbS: scene.t0TdbS,
        layoutVersion: 0,
        bodies: scene.bodies,
        particleCount: scene.particleOrbits.length,
        frameByteLength: this.frameByteLength,
      },
      [],
    );
    this.emitFrame(scene.t0TdbS);
  }

  private produce(tPresentTdbS: number, warpSimSPerRealS: number): void {
    if (this.paused || !(warpSimSPerRealS > 0)) return;
    const start = this.clocks.nowMs();
    if (warpSimSPerRealS !== this.gridWarp) {
      this.tGridTdbS = this.lastEmittedTdbS;
      this.framesSinceGrid = 0;
      this.gridWarp = warpSimSPerRealS;
    }
    const deltaS = warpSimSPerRealS / this.frameRateHz;
    const horizon = tPresentTdbS + this.leadFrames * deltaS;
    const outstandingLimit = minimumFramePoolSize(this.leadFrames) + OUTSTANDING_MARGIN;
    for (;;) {
      const t = this.tGridTdbS + (this.framesSinceGrid + 1) * deltaS;
      if (t > horizon || this.allocated - this.pool.length >= outstandingLimit) break;
      this.framesSinceGrid++;
      this.emitFrame(t);
    }
    this.busyMs += this.clocks.nowMs() - start;
  }

  private emitFrame(tTdbS: number): void {
    const scene = this.scene;
    if (scene === null) return;
    let buffer = this.pool.pop();
    if (buffer === undefined) {
      buffer = new ArrayBuffer(this.frameByteLength);
      this.allocated++;
      this.bufferAllocCount++;
    }
    sampleFakeScene(scene, tTdbS, new Float64Array(buffer));
    this.lastEmittedTdbS = tTdbS;
    this.post(
      {
        type: "frame",
        tTdbS,
        layoutVersion: 0,
        sequence: this.sequence++,
        sentAtMs: this.clocks.wallMs(),
        buffer,
      },
      [buffer],
    );
  }

  private sendError(code: ErrorCode, message: string): void {
    this.post({ type: "error", code, message }, []);
  }
}
