import { describe, expect, it } from "vitest";
import {
  DEFAULT_LEAD_FRAMES,
  isFromWorkerMessage,
  isToWorkerMessage,
  minimumFramePoolSize,
  stateFrameByteLength,
  validateFromWorkerMessage,
  validateSimulationOptions,
  validateToWorkerMessage,
} from "./index.ts";

const goodInit = {
  type: "init",
  sceneUrl: "/data/perf/scene-r1.json",
  options: { mode: "C", k: 3, eps: 1e-9, pn: true },
  frameRateHz: 60,
  leadFrames: DEFAULT_LEAD_FRAMES,
};

function bad(value: unknown): string {
  const r = validateToWorkerMessage(value);
  if (r.ok) throw new Error("expected rejection");
  return r.error;
}

describe("validateToWorkerMessage (trust boundary)", () => {
  it("accepts well-formed messages and returns a clean copy without unknown fields", () => {
    const r = validateToWorkerMessage({ ...goodInit, evil: "x", options: { ...goodInit.options, extra: 1 } });
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.value).toEqual(goodInit);
      expect("evil" in r.value).toBe(false);
    }
    expect(validateToWorkerMessage({ type: "init", sceneUrl: "a", options: { mode: "B" } }).ok).toBe(true);
    expect(validateToWorkerMessage({ type: "demand", tPresentTdbS: -5e8, warpSimSPerRealS: 0 }).ok).toBe(true);
    expect(validateToWorkerMessage({ type: "setClock", warpSimSPerRealS: 3e7, paused: false }).ok).toBe(true);
    expect(validateToWorkerMessage({ type: "release", buffers: [new ArrayBuffer(8)] }).ok).toBe(true);
  });

  it("rejects non-objects and unknown or non-string types", () => {
    for (const v of [null, undefined, 3, "init", [], { type: 3 }, { type: "frame" }, {}]) expect(bad(v)).toBeTruthy();
  });

  it("init: rejects bad scene url, options, frameRateHz and leadFrames", () => {
    expect(bad({ ...goodInit, sceneUrl: "" })).toMatch(/sceneUrl/);
    expect(bad({ ...goodInit, sceneUrl: 3 })).toMatch(/sceneUrl/);
    expect(bad({ ...goodInit, options: null })).toMatch(/options/);
    expect(bad({ ...goodInit, options: { mode: "D" } })).toMatch(/mode/);
    expect(bad({ ...goodInit, options: { mode: "C", k: 0 } })).toMatch(/k/);
    expect(bad({ ...goodInit, options: { mode: "C", k: 2.5 } })).toMatch(/k/);
    expect(bad({ ...goodInit, options: { mode: "B", eps: 0 } })).toMatch(/eps/);
    expect(bad({ ...goodInit, options: { mode: "B", eps: Number.NaN } })).toMatch(/eps/);
    expect(bad({ ...goodInit, options: { mode: "B", pn: "yes" } })).toMatch(/pn/);
    expect(bad({ ...goodInit, frameRateHz: 0 })).toMatch(/frameRateHz/);
    expect(bad({ ...goodInit, frameRateHz: Number.POSITIVE_INFINITY })).toMatch(/frameRateHz/);
    expect(bad({ ...goodInit, leadFrames: 0 })).toMatch(/leadFrames/);
    expect(bad({ ...goodInit, leadFrames: 1.5 })).toMatch(/leadFrames/);
  });

  it("demand / setClock: finite times, warp >= 0, boolean paused", () => {
    expect(bad({ type: "demand", tPresentTdbS: Number.NaN, warpSimSPerRealS: 1 })).toMatch(/tPresentTdbS/);
    expect(bad({ type: "demand", tPresentTdbS: 0, warpSimSPerRealS: -1 })).toMatch(/warpSimSPerRealS/);
    expect(bad({ type: "demand", tPresentTdbS: 0, warpSimSPerRealS: Number.POSITIVE_INFINITY })).toMatch(/warp/);
    expect(bad({ type: "demand", tPresentTdbS: "0", warpSimSPerRealS: 1 })).toMatch(/tPresentTdbS/);
    expect(bad({ type: "setClock", warpSimSPerRealS: 1, paused: 0 })).toMatch(/paused/);
    expect(bad({ type: "setClock", warpSimSPerRealS: -2, paused: false })).toMatch(/warp/);
  });

  it("release: array of ArrayBuffer only", () => {
    expect(bad({ type: "release", buffers: "x" })).toMatch(/buffers/);
    expect(bad({ type: "release", buffers: [new Float64Array(2)] })).toMatch(/buffers/);
    expect(bad({ type: "release", buffers: [new ArrayBuffer(8), {}] })).toMatch(/buffers/);
  });

  it("isToWorkerMessage is the boolean form", () => {
    expect(isToWorkerMessage(goodInit)).toBe(true);
    expect(isToWorkerMessage({ ...goodInit, leadFrames: 0 })).toBe(false);
  });
});

describe("validateSimulationOptions", () => {
  it("mirrors the init rules", () => {
    expect(validateSimulationOptions({ mode: "A" }).ok).toBe(true);
    expect(validateSimulationOptions({ mode: "A", k: -1 }).ok).toBe(false);
    expect(validateSimulationOptions(5).ok).toBe(false);
  });
});

describe("validateFromWorkerMessage", () => {
  const body = { id: "sun", name: "Sun", gmM3PerS2: 1.3e20, radiusM: 6.957e8 };
  const ready = {
    type: "ready",
    t0TdbS: 7.88e8,
    layoutVersion: 0,
    bodies: [body, { ...body, id: "earth" }],
    particleCount: 3,
    frameByteLength: stateFrameByteLength(2, 3),
  };
  const frame = (bytes: number) => ({
    type: "frame",
    tTdbS: 7.88e8,
    layoutVersion: 0,
    sequence: 4,
    sentAtMs: 1.7e12,
    buffer: new ArrayBuffer(bytes),
  });

  it("accepts ready and checks frameByteLength against the layout", () => {
    expect(validateFromWorkerMessage(ready).ok).toBe(true);
    expect(validateFromWorkerMessage({ ...ready, frameByteLength: 8 }).ok).toBe(false);
    expect(validateFromWorkerMessage({ ...ready, bodies: [{ ...body, gmM3PerS2: -1 }] }).ok).toBe(false);
    expect(validateFromWorkerMessage({ ...ready, particleCount: 1.5 }).ok).toBe(false);
  });

  it("frame: checks buffer type, alignment and expected byte length when provided", () => {
    const len = stateFrameByteLength(2, 3);
    expect(validateFromWorkerMessage(frame(len)).ok).toBe(true);
    expect(validateFromWorkerMessage(frame(len), { frameByteLength: len }).ok).toBe(true);
    expect(validateFromWorkerMessage(frame(len + 8), { frameByteLength: len }).ok).toBe(false);
    expect(validateFromWorkerMessage(frame(len + 3)).ok).toBe(false);
    expect(validateFromWorkerMessage({ ...frame(len), buffer: new Float64Array(4) }).ok).toBe(false);
    expect(validateFromWorkerMessage({ ...frame(len), sequence: -1 }).ok).toBe(false);
    expect(validateFromWorkerMessage({ ...frame(len), tTdbS: Number.NaN }).ok).toBe(false);
  });

  it("stats and error", () => {
    const stats = {
      simYearsPerS: 1.2,
      busyRatio: [{ workerId: 0, role: "massive", busyRatio: 0.5 }],
      stepsPerSimYear: 286,
      meanIterationsPerStep: 2,
      forceEvalsPerS: 1e4,
      bufferAllocCount: 0,
      sentAtMs: 1,
    };
    expect(validateFromWorkerMessage({ type: "stats", stats }).ok).toBe(true);
    expect(validateFromWorkerMessage({ type: "stats", stats: { ...stats, busyRatio: [{ workerId: 0, role: "x", busyRatio: 1 }] } }).ok).toBe(false);
    expect(validateFromWorkerMessage({ type: "stats", stats: { ...stats, simYearsPerS: Number.NaN } }).ok).toBe(false);
    expect(validateFromWorkerMessage({ type: "error", code: "scene-invalid", message: "m" }).ok).toBe(true);
    expect(validateFromWorkerMessage({ type: "error", code: "nope", message: "m" }).ok).toBe(false);
    expect(isFromWorkerMessage({ type: "demand" })).toBe(false);
    expect(isFromWorkerMessage(null)).toBe(false);
  });
});

describe("minimumFramePoolSize", () => {
  it("is leadFrames + 2 (sequences.md 2.1 rule 6)", () => {
    expect(minimumFramePoolSize(2)).toBe(4);
    expect(minimumFramePoolSize(1)).toBe(3);
    expect(minimumFramePoolSize(DEFAULT_LEAD_FRAMES)).toBe(DEFAULT_LEAD_FRAMES + 2);
  });
});
