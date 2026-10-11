import { describe, expect, it } from "vitest";
import type { SceneDescription } from "../../contracts/index.ts";
import { DEFAULT_EPS, SCENE_FORMAT_VERSION } from "../../contracts/index.ts";
import { NotImplementedError, resolveSimulationOptions, Simulation } from "./simulation.ts";

describe("resolveSimulationOptions (boundary validation)", () => {
  it("applies defaults: eps 1e-9, 1PN on, k = 1", () => {
    expect(resolveSimulationOptions({ mode: "B" })).toEqual({ mode: "B", k: 1, eps: DEFAULT_EPS, pn: true });
  });

  it("keeps explicit values", () => {
    expect(resolveSimulationOptions({ mode: "C", k: 9, eps: 1e-7, pn: false })).toEqual({
      mode: "C",
      k: 9,
      eps: 1e-7,
      pn: false,
    });
  });

  it("forces k to 1 unless mode C, but still rejects an invalid k", () => {
    expect(resolveSimulationOptions({ mode: "B", k: 4 }).k).toBe(1);
    expect(resolveSimulationOptions({ mode: "A", k: 4 }).k).toBe(1);
    expect(resolveSimulationOptions({ mode: "C", k: 4 }).k).toBe(4);
    expect(() => resolveSimulationOptions({ mode: "B", k: 0 })).toThrow(RangeError);
  });

  it("rejects invalid values explicitly (no silent default)", () => {
    expect(() => resolveSimulationOptions({ mode: "D" as never })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "C", k: 0 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "C", k: 1.5 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: 0 })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: Number.NaN })).toThrow(RangeError);
    expect(() => resolveSimulationOptions({ mode: "B", eps: Number.POSITIVE_INFINITY })).toThrow(RangeError);
  });
});

describe("Simulation.create (I2 stub until L2)", () => {
  const scene: SceneDescription = {
    formatVersion: SCENE_FORMAT_VERSION,
    name: "empty",
    epochTdbS: 0,
    seed: 0,
    primaryIndex: -1,
    bodies: [],
    particles: { count: 0, positionM: [], velocityMPerS: [], gmM3PerS2: [] },
  };

  it("validates options first, then reports the missing IAS15 explicitly", () => {
    expect(() => Simulation.create(scene, { mode: "Z" as never })).toThrow(RangeError);
    expect(() => Simulation.create(scene, { mode: "B" })).toThrow(NotImplementedError);
  });
});
