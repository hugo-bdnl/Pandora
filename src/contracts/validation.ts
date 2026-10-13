/**
 * Runtime validators for the Worker protocol (trust boundary, I1).
 *
 * Every message crossing `postMessage` is untrusted input. Validators check types exactly, reject
 * non-finite numbers, ignore unknown fields (the returned value is a clean copy that contains only
 * known fields) and return a descriptive error instead of throwing. Buffers are passed through by
 * reference (never copied).
 */
import type { SimulationOptions } from "./options.ts";
import type {
  DemandMessage,
  ErrorCode,
  ErrorMessage,
  FrameMessage,
  FromWorkerMessage,
  InitMessage,
  ReadyMessage,
  ReleaseMessage,
  SetClockMessage,
  StatsMessage,
  ToWorkerMessage,
} from "./messages.ts";
import type { WorkerBusy, WorkerStats } from "./stats.ts";
import { BYTES_PER_FLOAT64, stateFrameByteLength } from "./state-frame.ts";
import type { BodyDescriptor } from "./state-frame.ts";

export type ValidationResult<T> = { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: string };

/** Context known to the receiver, used for cross-checks that a message alone cannot decide. */
export interface FromWorkerContext {
  /** Byte length announced by `ready`; a `frame` buffer must match it exactly. */
  readonly frameByteLength?: number;
}

const ok = <T>(value: T): ValidationResult<T> => ({ ok: true, value });
const fail = <T>(error: string): ValidationResult<T> => ({ ok: false, error });

type Rec = Readonly<Record<string, unknown>>;

function isRecord(v: unknown): v is Rec {
  return typeof v === "object" && v !== null && !Array.isArray(v);
}
const isFiniteNumber = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);
const isIntAtLeast = (v: unknown, min: number): v is number => Number.isInteger(v) && (v as number) >= min;

const ERROR_CODES: readonly ErrorCode[] = ["scene-fetch-failed", "scene-invalid", "options-invalid", "internal-error"];

/** Validates `SimulationOptions` (used by `init` and by `Simulation.create`). */
export function validateSimulationOptions(value: unknown): ValidationResult<SimulationOptions> {
  if (!isRecord(value)) return fail("options must be an object");
  const { mode, k, eps, pn } = value;
  if (mode !== "A" && mode !== "B" && mode !== "C") return fail(`options.mode must be "A", "B" or "C"`);
  if (k !== undefined && !isIntAtLeast(k, 1)) return fail("options.k must be an integer >= 1");
  if (eps !== undefined && !(isFiniteNumber(eps) && eps > 0)) return fail("options.eps must be finite and > 0");
  if (pn !== undefined && typeof pn !== "boolean") return fail("options.pn must be a boolean");
  return ok({
    mode,
    ...(k !== undefined ? { k: k as number } : {}),
    ...(eps !== undefined ? { eps: eps as number } : {}),
    ...(pn !== undefined ? { pn: pn as boolean } : {}),
  });
}

function validateInit(v: Rec): ValidationResult<InitMessage> {
  if (typeof v["sceneUrl"] !== "string" || v["sceneUrl"].length === 0) return fail("sceneUrl must be a non-empty string");
  const options = validateSimulationOptions(v["options"]);
  if (!options.ok) return options;
  const rate = v["frameRateHz"];
  if (rate !== undefined && !(isFiniteNumber(rate) && rate > 0)) return fail("frameRateHz must be finite and > 0");
  const lead = v["leadFrames"];
  if (lead !== undefined && !isIntAtLeast(lead, 1)) return fail("leadFrames must be an integer >= 1");
  return ok({
    type: "init",
    sceneUrl: v["sceneUrl"],
    options: options.value,
    ...(rate !== undefined ? { frameRateHz: rate as number } : {}),
    ...(lead !== undefined ? { leadFrames: lead as number } : {}),
  });
}

const isWarp = (w: unknown): w is number => isFiniteNumber(w) && w >= 0;

function validateDemand(v: Rec): ValidationResult<DemandMessage> {
  if (!isFiniteNumber(v["tPresentTdbS"])) return fail("tPresentTdbS must be a finite number");
  if (!isWarp(v["warpSimSPerRealS"])) return fail("warpSimSPerRealS must be finite and >= 0");
  return ok({ type: "demand", tPresentTdbS: v["tPresentTdbS"], warpSimSPerRealS: v["warpSimSPerRealS"] });
}

function validateSetClock(v: Rec): ValidationResult<SetClockMessage> {
  if (!isWarp(v["warpSimSPerRealS"])) return fail("warpSimSPerRealS must be finite and >= 0");
  if (typeof v["paused"] !== "boolean") return fail("paused must be a boolean");
  return ok({ type: "setClock", warpSimSPerRealS: v["warpSimSPerRealS"], paused: v["paused"] });
}

function validateRelease(v: Rec): ValidationResult<ReleaseMessage> {
  const buffers = v["buffers"];
  if (!Array.isArray(buffers) || !buffers.every((b) => b instanceof ArrayBuffer)) {
    return fail("buffers must be an array of ArrayBuffer");
  }
  return ok({ type: "release", buffers: buffers as ArrayBuffer[] });
}

/** Validates a message received by the Worker. */
export function validateToWorkerMessage(value: unknown): ValidationResult<ToWorkerMessage> {
  if (!isRecord(value)) return fail("message must be an object");
  switch (value["type"]) {
    case "init":
      return validateInit(value);
    case "demand":
      return validateDemand(value);
    case "setClock":
      return validateSetClock(value);
    case "release":
      return validateRelease(value);
    default:
      return fail("unknown message type");
  }
}

function validateBody(v: unknown): ValidationResult<BodyDescriptor> {
  if (!isRecord(v)) return fail("body must be an object");
  if (typeof v["id"] !== "string" || v["id"].length === 0) return fail("body.id must be a non-empty string");
  if (typeof v["name"] !== "string") return fail("body.name must be a string");
  if (!(isFiniteNumber(v["gmM3PerS2"]) && v["gmM3PerS2"] > 0)) return fail("body.gmM3PerS2 must be finite and > 0");
  if (!(isFiniteNumber(v["radiusM"]) && v["radiusM"] > 0)) return fail("body.radiusM must be finite and > 0");
  return ok({ id: v["id"], name: v["name"], gmM3PerS2: v["gmM3PerS2"], radiusM: v["radiusM"] });
}

function validateReady(v: Rec): ValidationResult<ReadyMessage> {
  if (!isFiniteNumber(v["t0TdbS"])) return fail("t0TdbS must be a finite number");
  if (!isIntAtLeast(v["layoutVersion"], 0)) return fail("layoutVersion must be an integer >= 0");
  if (!isIntAtLeast(v["particleCount"], 0)) return fail("particleCount must be an integer >= 0");
  if (!Array.isArray(v["bodies"])) return fail("bodies must be an array");
  const bodies: BodyDescriptor[] = [];
  for (const raw of v["bodies"] as unknown[]) {
    const b = validateBody(raw);
    if (!b.ok) return b;
    bodies.push(b.value);
  }
  const expected = stateFrameByteLength(bodies.length, v["particleCount"]);
  if (v["frameByteLength"] !== expected) return fail(`frameByteLength must equal ${expected} for this layout`);
  return ok({
    type: "ready",
    t0TdbS: v["t0TdbS"],
    layoutVersion: v["layoutVersion"],
    bodies,
    particleCount: v["particleCount"],
    frameByteLength: expected,
  });
}

function validateFrame(v: Rec, context: FromWorkerContext): ValidationResult<FrameMessage> {
  if (!isFiniteNumber(v["tTdbS"])) return fail("tTdbS must be a finite number");
  if (!isIntAtLeast(v["layoutVersion"], 0)) return fail("layoutVersion must be an integer >= 0");
  if (!isIntAtLeast(v["sequence"], 0)) return fail("sequence must be an integer >= 0");
  if (!isFiniteNumber(v["sentAtMs"])) return fail("sentAtMs must be a finite number");
  const buffer = v["buffer"];
  if (!(buffer instanceof ArrayBuffer)) return fail("buffer must be an ArrayBuffer");
  if (buffer.byteLength % BYTES_PER_FLOAT64 !== 0) return fail("buffer.byteLength must be a multiple of 8");
  if (context.frameByteLength !== undefined && buffer.byteLength !== context.frameByteLength) {
    return fail(`buffer.byteLength must equal ${context.frameByteLength}`);
  }
  return ok({
    type: "frame",
    tTdbS: v["tTdbS"],
    layoutVersion: v["layoutVersion"],
    sequence: v["sequence"],
    sentAtMs: v["sentAtMs"],
    buffer,
  });
}

function validateBusy(v: unknown): ValidationResult<WorkerBusy> {
  if (!isRecord(v)) return fail("busyRatio entry must be an object");
  if (!isIntAtLeast(v["workerId"], 0)) return fail("workerId must be an integer >= 0");
  if (v["role"] !== "massive" && v["role"] !== "particles") return fail("role must be massive or particles");
  const r = v["busyRatio"];
  if (!(isFiniteNumber(r) && r >= 0 && r <= 1)) return fail("busyRatio must be in [0, 1]");
  return ok({ workerId: v["workerId"], role: v["role"], busyRatio: r });
}

function validateStats(v: Rec): ValidationResult<StatsMessage> {
  const s = v["stats"];
  if (!isRecord(s)) return fail("stats must be an object");
  const numeric = ["simYearsPerS", "stepsPerSimYear", "meanIterationsPerStep", "forceEvalsPerS", "bufferAllocCount", "sentAtMs"] as const;
  for (const key of numeric) {
    if (!(isFiniteNumber(s[key]) && (s[key] as number) >= 0)) return fail(`stats.${key} must be finite and >= 0`);
  }
  const optional = ["particleSubstepsPerSimYear", "particleForceEvalsPerSubstep", "ringLength", "validatedLagS", "framesDelayedByBlocks"] as const;
  for (const key of optional) {
    if (s[key] !== undefined && !(isFiniteNumber(s[key]) && (s[key] as number) >= 0)) return fail(`stats.${key} must be finite and >= 0 when present`);
  }
  if (!Array.isArray(s["busyRatio"])) return fail("stats.busyRatio must be an array");
  const busy: WorkerBusy[] = [];
  for (const raw of s["busyRatio"] as unknown[]) {
    const b = validateBusy(raw);
    if (!b.ok) return b;
    busy.push(b.value);
  }
  const stats: WorkerStats = {
    simYearsPerS: s["simYearsPerS"] as number,
    busyRatio: busy,
    stepsPerSimYear: s["stepsPerSimYear"] as number,
    meanIterationsPerStep: s["meanIterationsPerStep"] as number,
    forceEvalsPerS: s["forceEvalsPerS"] as number,
    bufferAllocCount: s["bufferAllocCount"] as number,
    sentAtMs: s["sentAtMs"] as number,
    ...(s["particleSubstepsPerSimYear"] !== undefined ? { particleSubstepsPerSimYear: s["particleSubstepsPerSimYear"] as number } : {}),
    ...(s["particleForceEvalsPerSubstep"] !== undefined ? { particleForceEvalsPerSubstep: s["particleForceEvalsPerSubstep"] as number } : {}),
    ...(s["ringLength"] !== undefined ? { ringLength: s["ringLength"] as number } : {}),
    ...(s["validatedLagS"] !== undefined ? { validatedLagS: s["validatedLagS"] as number } : {}),
    ...(s["framesDelayedByBlocks"] !== undefined ? { framesDelayedByBlocks: s["framesDelayedByBlocks"] as number } : {}),
  };
  return ok({ type: "stats", stats });
}

function validateError(v: Rec): ValidationResult<ErrorMessage> {
  const code = v["code"];
  if (typeof code !== "string" || !ERROR_CODES.includes(code as ErrorCode)) return fail("code is not a known error code");
  if (typeof v["message"] !== "string") return fail("message must be a string");
  return ok({ type: "error", code: code as ErrorCode, message: v["message"] });
}

/** Validates a message received by the main thread. */
export function validateFromWorkerMessage(value: unknown, context: FromWorkerContext = {}): ValidationResult<FromWorkerMessage> {
  if (!isRecord(value)) return fail("message must be an object");
  switch (value["type"]) {
    case "ready":
      return validateReady(value);
    case "frame":
      return validateFrame(value, context);
    case "stats":
      return validateStats(value);
    case "error":
      return validateError(value);
    default:
      return fail("unknown message type");
  }
}

/** Boolean form of `validateToWorkerMessage`. */
export function isToWorkerMessage(value: unknown): value is ToWorkerMessage {
  return validateToWorkerMessage(value).ok;
}

/** Boolean form of `validateFromWorkerMessage`. */
export function isFromWorkerMessage(value: unknown, context: FromWorkerContext = {}): value is FromWorkerMessage {
  return validateFromWorkerMessage(value, context).ok;
}
