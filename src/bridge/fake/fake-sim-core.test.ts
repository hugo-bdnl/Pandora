import { describe, expect, it } from "vitest";
import type { FromWorkerMessage, FrameMessage, ReadyMessage } from "../../contracts/index.ts";
import { DEFAULT_LEAD_FRAMES, minimumFramePoolSize, stateFrameByteLength } from "../../contracts/index.ts";
import { AU_M } from "./kepler.ts";
import { FakeSimCore } from "./fake-sim-core.ts";
import { createFakeScene, sampleFakeScene, SECONDS_PER_JULIAN_YEAR } from "./fake-scene.ts";

function harness() {
  const out: FromWorkerMessage[] = [];
  let now = 0;
  const core = new FakeSimCore((m) => out.push(m), { nowMs: () => now, wallMs: () => 1e12 + now });
  const frames = () => out.filter((m): m is FrameMessage => m.type === "frame");
  return { core, out, frames, advance: (ms: number) => (now += ms) };
}

const WARP_1YR_PER_S = SECONDS_PER_JULIAN_YEAR;

describe("FakeSimCore protocol", () => {
  it("rejects an unknown scene URL with an error message", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "/data/perf/scene-r1.json", options: { mode: "B" } });
    expect(h.out).toHaveLength(1);
    expect(h.out[0]).toMatchObject({ type: "error", code: "scene-fetch-failed" });
  });

  it("rejects invalid frame cadence", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" }, leadFrames: 0 });
    expect(h.out[0]).toMatchObject({ type: "error", code: "options-invalid" });
  });

  it("answers init with ready (14 bodies, 10^4 particles) then the T0 frame", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" } });
    const ready = h.out[0] as ReadyMessage;
    expect(ready.type).toBe("ready");
    expect(ready.bodies).toHaveLength(14);
    expect(ready.particleCount).toBe(10_000);
    expect(ready.frameByteLength).toBe(stateFrameByteLength(14, 10_000));
    const first = h.frames()[0];
    expect(first.tTdbS).toBe(ready.t0TdbS);
    expect(first.buffer.byteLength).toBe(ready.frameByteLength);
  });

  it("bench scene adds 286 synthetic bodies", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:bench", options: { mode: "B" } });
    expect((h.out[0] as ReadyMessage).bodies).toHaveLength(300);
  });

  it("produces frames on the fixed grid up to demand + lead frames and nothing beyond", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" }, frameRateHz: 60, leadFrames: 2 });
    const t0 = h.frames()[0].tTdbS;
    const delta = WARP_1YR_PER_S / 60;
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: WARP_1YR_PER_S });
    const times = h.frames().map((f) => f.tTdbS);
    expect(times).toHaveLength(3); // T0, T0 + delta, T0 + 2 delta
    expect(times[2] - t0).toBeCloseTo(2 * delta, 3);
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames()).toHaveLength(3); // idempotent
    h.core.handle({ type: "demand", tPresentTdbS: t0 + delta * 0.5, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames()).toHaveLength(3); // horizon t0 + 2.5 delta, next is 3 delta
    h.core.handle({ type: "demand", tPresentTdbS: t0 + delta * 1.2, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames()).toHaveLength(4);
    expect(h.frames().map((f) => f.sequence)).toEqual([0, 1, 2, 3]);
  });

  it("restarts the grid at the last emitted frame when the warp changes", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" } });
    const t0 = h.frames()[0].tTdbS;
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: WARP_1YR_PER_S });
    const last = h.frames()[h.frames().length - 1].tTdbS;
    h.core.handle({ type: "demand", tPresentTdbS: last, warpSimSPerRealS: WARP_1YR_PER_S / 2 });
    const next = h.frames()[h.frames().length - 1].tTdbS;
    expect(next).toBeGreaterThan(last);
    const firstAfter = h.frames().find((f) => f.tTdbS > last);
    expect(firstAfter!.tTdbS - last).toBeCloseTo(WARP_1YR_PER_S / 2 / 60, 3);
  });

  it("produces nothing when paused or at warp 0", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" } });
    const t0 = h.frames()[0].tTdbS;
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: 0 });
    h.core.handle({ type: "setClock", warpSimSPerRealS: WARP_1YR_PER_S, paused: true });
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames()).toHaveLength(1);
    h.core.handle({ type: "setClock", warpSimSPerRealS: WARP_1YR_PER_S, paused: false });
    h.core.handle({ type: "demand", tPresentTdbS: t0, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames().length).toBeGreaterThan(1);
  });

  it("recycles released buffers: allocation count stops growing", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" } });
    let t = h.frames()[0].tTdbS;
    const delta = WARP_1YR_PER_S / 60;
    let released = 0;
    for (let i = 0; i < 60; i++) {
      t += delta;
      h.core.handle({ type: "demand", tPresentTdbS: t, warpSimSPerRealS: WARP_1YR_PER_S });
      const fs = h.frames();
      // The consumer keeps the 2 newest frames and releases the others.
      const toRelease = fs.slice(released, Math.max(released, fs.length - 3)).map((f) => f.buffer);
      released += toRelease.length;
      if (toRelease.length > 0) h.core.handle({ type: "release", buffers: toRelease });
    }
    h.core.emitStats();
    const stats = h.out.filter((m) => m.type === "stats").pop();
    expect(stats?.type === "stats" && stats.stats.bufferAllocCount).toBeLessThanOrEqual(7);
    expect(h.frames().length).toBeGreaterThan(55);
  });

  it("applies back-pressure when the consumer never releases", () => {
    const h = harness();
    h.core.handle({ type: "init", sceneUrl: "fake:r1", options: { mode: "B" } });
    const t0 = h.frames()[0].tTdbS;
    h.core.handle({ type: "demand", tPresentTdbS: t0 + 1e12, warpSimSPerRealS: WARP_1YR_PER_S });
    expect(h.frames().length).toBeLessThanOrEqual(minimumFramePoolSize(DEFAULT_LEAD_FRAMES) + 4); // pool (lead + 2) + margin 4
  });
});

describe("fake scene content", () => {
  it("places Earth near 1 au and the Moon within the real Earth-Moon distance range", () => {
    const scene = createFakeScene("r1");
    const frame = new Float64Array(6 * 14 + 3 * 10_000);
    const index = (id: string) => scene.bodies.findIndex((b) => b.id === id);
    for (const dt of [0, 1e7, 2.2e7, 3e7]) {
      sampleFakeScene(scene, scene.t0TdbS + dt, frame);
      const e = 6 * index("earth");
      const m = 6 * index("moon");
      expect(Math.hypot(frame[e], frame[e + 1], frame[e + 2]) / AU_M).toBeGreaterThan(0.98);
      expect(Math.hypot(frame[e], frame[e + 1], frame[e + 2]) / AU_M).toBeLessThan(1.02);
      const d = Math.hypot(frame[m] - frame[e], frame[m + 1] - frame[e + 1], frame[m + 2] - frame[e + 2]);
      expect(d).toBeGreaterThan(3.5e8);
      expect(d).toBeLessThan(4.1e8);
    }
  });

  it("keeps 8 000 belt particles in 2.1(1-0.2)..3.3(1+0.2) au and 2 000 beyond 27 au", () => {
    const scene = createFakeScene("r1");
    const frame = new Float64Array(6 * 14 + 3 * 10_000);
    sampleFakeScene(scene, scene.t0TdbS + 5e7, frame);
    const base = 6 * 14;
    for (let k = 0; k < 10_000; k++) {
      const r = Math.hypot(frame[base + 3 * k], frame[base + 3 * k + 1], frame[base + 3 * k + 2]) / AU_M;
      if (k < 8000) {
        expect(r).toBeGreaterThan(2.1 * 0.8 - 1e-9);
        expect(r).toBeLessThan(3.3 * 1.2 + 1e-9);
      } else {
        expect(r).toBeGreaterThan(27);
        expect(r).toBeLessThan(55);
      }
    }
  });

  it("is deterministic for the fixed seed", () => {
    const a = new Float64Array(6 * 14 + 3 * 10_000);
    const b = new Float64Array(a.length);
    sampleFakeScene(createFakeScene("r1"), 9e8, a);
    sampleFakeScene(createFakeScene("r1"), 9e8, b);
    expect(Buffer.from(a.buffer).equals(Buffer.from(b.buffer))).toBe(true);
  });
});
