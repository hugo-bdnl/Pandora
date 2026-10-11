/**
 * Worker protocol (interface I1, spec 001 8.2). Messages are structured-cloneable plain objects
 * discriminated by `type`. Buffers move by transfer (ADR-0007): the sender must list them in the
 * transfer list and must not touch them afterwards.
 *
 * Time is TDB seconds since J2000 (`epochTdbS` / `tTdbS`); warp is simulated seconds per real second.
 * Payloads are untrusted at both ends: use `validateToWorkerMessage` / `validateFromWorkerMessage`
 * (validation.ts) before reading any field.
 *
 * Frame sampling rules (docs/architecture/sequences.md section 2.1):
 * - Frames lie on a fixed grid in simulated time, t_k = tGrid + k * delta, delta = warp / frameRateHz
 *   (s TDB). tGrid = T0 at start, then the instant of the last emitted frame at every warp change.
 * - The Worker emits every t_k <= tPresent + leadFrames * delta (latest `demand`), nothing beyond.
 * - Each frame is sampled from the integrator dense output without cutting a step; test particles
 *   are sampled at the same t_k. Massive bodies carry velocities for cubic Hermite interpolation.
 * - Paused or warp = 0: no frames (delta = 0 is forbidden). Negative warp is rejected.
 * - Buffer pool: at least `minimumFramePoolSize(leadFrames)` = leadFrames + 2 buffers.
 */
import type { BodyDescriptor } from "./state-frame.ts";
import type { SimulationOptions } from "./options.ts";
import type { WorkerStats } from "./stats.ts";

// ---------------------------------------------------------------- main thread -> Worker

/** First message. The Worker fetches and validates the scene, then answers `ready` or `error`. */
export interface InitMessage {
  readonly type: "init";
  /** Same-origin URL of a `SceneDescription` JSON (e.g. "/data/perf/scene-r1.json"). */
  readonly sceneUrl: string;
  readonly options: SimulationOptions;
  /** Frame cadence in Hz used to size frame spacing and `lead`. Default `DEFAULT_FRAME_RATE_HZ`. */
  readonly frameRateHz?: number;
  /** Frames of simulated time the Worker stays ahead of the demand. Default `DEFAULT_LEAD_FRAMES`. */
  readonly leadFrames?: number;
}

/** Presentation time and speed at the moment of the request; the Worker computes up to demand + lead. */
export interface DemandMessage {
  readonly type: "demand";
  /** Presented simulation time, s TDB. */
  readonly tPresentTdbS: number;
  /** Simulated seconds per real second, finite and >= 0 (0 = no production). */
  readonly warpSimSPerRealS: number;
}

/** Changes the clock without a time request. `paused`: the Worker stops advancing (EF-05). */
export interface SetClockMessage {
  readonly type: "setClock";
  readonly warpSimSPerRealS: number;
  readonly paused: boolean;
}

/** Gives consumed frame buffers back to the Worker pool (transferred). */
export interface ReleaseMessage {
  readonly type: "release";
  readonly buffers: readonly ArrayBuffer[];
}

export type ToWorkerMessage = InitMessage | DemandMessage | SetClockMessage | ReleaseMessage;

// ---------------------------------------------------------------- Worker -> main thread

/** Scene loaded and first frame about to follow. Defines layout `layoutVersion` (starts at 0). */
export interface ReadyMessage {
  readonly type: "ready";
  readonly t0TdbS: number;
  readonly layoutVersion: number;
  /** Massive bodies in StateFrame order. */
  readonly bodies: readonly BodyDescriptor[];
  readonly particleCount: number;
  /** Byte length of every frame buffer of this layout (see `stateFrameByteLength`). */
  readonly frameByteLength: number;
}

/** One sampled state (layout in `state-frame.ts`). `buffer` is transferred, not copied. */
export interface FrameMessage {
  readonly type: "frame";
  /** Sampling instant of the buffer content, s TDB. */
  readonly tTdbS: number;
  readonly layoutVersion: number;
  /** Monotonic frame counter from 0. */
  readonly sequence: number;
  /** Send time, ms: `performance.timeOrigin + performance.now()` in the Worker (latency M1). */
  readonly sentAtMs: number;
  readonly buffer: ArrayBuffer;
}

export interface StatsMessage {
  readonly type: "stats";
  readonly stats: WorkerStats;
}

/** Machine-readable error categories. */
export type ErrorCode =
  | "scene-fetch-failed"
  | "scene-invalid"
  | "options-invalid"
  | "internal-error";

export interface ErrorMessage {
  readonly type: "error";
  readonly code: ErrorCode;
  /** Human-readable detail for logs (not a UI string). */
  readonly message: string;
}

export type FromWorkerMessage = ReadyMessage | FrameMessage | StatsMessage | ErrorMessage;
