import { describe, expect, it } from "vitest";
import { PARTICLE_DT_MAX_S, PARTICLE_LEVEL_MAX } from "../constants/constants.ts";
import { chooseLevel, levelStepS, stepEndRelS } from "./block-grid.ts";

const H = PARTICLE_DT_MAX_S;

describe("block grid: dyadic levels (schema 2.3)", () => {
  it("dt_max is 32 d and level l has dt_max / 2^l, exactly", () => {
    expect(H).toBe(2_764_800);
    expect(levelStepS(H, 0)).toBe(H);
    expect(levelStepS(H, 1)).toBe(H / 2);
    expect(levelStepS(H, 12)).toBe(675);
    expect(levelStepS(H, PARTICLE_LEVEL_MAX)).toBe(675 * 2 ** -19);
    // k dt_l exact in float64 for any level up to 31 and k up to a century of steps.
    const dt = levelStepS(H, PARTICLE_LEVEL_MAX);
    const k = 3_155_760_000 / dt - 1;
    expect(Number.isSafeInteger(k * 675)).toBe(true);
  });

  it("chooses the smallest level whose step does not exceed the wanted step", () => {
    expect(chooseLevel(H, 10 * H)).toBe(0);
    expect(chooseLevel(H, H)).toBe(0);
    expect(chooseLevel(H, H * 0.999)).toBe(1);
    expect(chooseLevel(H, H / 2)).toBe(1);
    expect(chooseLevel(H, 0.3 * H)).toBe(2);
    expect(chooseLevel(H, 0.01 * 86_400)).toBe(12);
    for (const wanted of [1e6, 123_456, 40_000, 3_000, 77, 1.5, 0.01]) {
      const l = chooseLevel(H, wanted);
      expect(levelStepS(H, l)).toBeLessThanOrEqual(wanted);
      if (l > 0 && l < PARTICLE_LEVEL_MAX) expect(levelStepS(H, l - 1)).toBeGreaterThan(wanted);
    }
  });

  it("clamps to the deepest level for a zero, negative or tiny wanted step, and rejects NaN", () => {
    expect(chooseLevel(H, 0)).toBe(PARTICLE_LEVEL_MAX);
    expect(chooseLevel(H, -5)).toBe(PARTICLE_LEVEL_MAX);
    expect(chooseLevel(H, 1e-12)).toBe(PARTICLE_LEVEL_MAX);
    expect(() => chooseLevel(H, Number.NaN)).toThrow(RangeError);
  });
});

describe("block grid: end of step (schema 2.3, 'Fin du pas')", () => {
  it("an aligned time ends one step later, on the grid of the level", () => {
    const dt = levelStepS(H, 3);
    expect(stepEndRelS(0, dt)).toBe(dt);
    expect(stepEndRelS(5 * dt, dt)).toBe(6 * dt);
  });

  it("an unaligned time ends at the NEXT grid point of that level: the step is shorter than dt_l (rise only at grid points)", () => {
    const dt = levelStepS(H, 2);
    const t = 3 * levelStepS(H, 4); // aligned on level 4, not on level 2
    const end = stepEndRelS(t, dt);
    expect(end).toBe(dt);
    expect(end - t).toBeLessThan(dt);
    expect(end - t).toBe(levelStepS(H, 4));
    // Going finer from an aligned time keeps the grid: a level-5 step from a level-3 point ends on level 5.
    expect(stepEndRelS(7 * levelStepS(H, 3), levelStepS(H, 5))).toBe(7 * levelStepS(H, 3) + levelStepS(H, 5));
  });

  it("all levels share the block boundaries: a step never crosses a multiple of dt_max", () => {
    for (let l = 0; l <= PARTICLE_LEVEL_MAX; l += 3) {
      const dt = levelStepS(H, l);
      for (const t of [0, 0.37 * H, 0.999 * H, H - 3 * dt]) {
        if (t < 0) continue;
        const end = stepEndRelS(t, dt);
        expect(Math.floor((end - 1e-9) / H)).toBe(Math.floor(t / H));
      }
    }
  });

  it("skips a grid point closer than 1 microsecond", () => {
    const dt = levelStepS(H, 5);
    const t = 4 * dt - 4e-7;
    expect(stepEndRelS(t, dt)).toBe(5 * dt);
  });

  it("works backwards (negative time, CA-12): the grid is extended to the past", () => {
    const dt = levelStepS(H, 3);
    expect(stepEndRelS(0, dt, -1)).toBe(-dt);
    expect(stepEndRelS(-dt, dt, -1)).toBe(-2 * dt);
    expect(stepEndRelS(-0.5 * dt, dt, -1)).toBe(-dt);
    expect(stepEndRelS(-dt + 3e-7, dt, -1)).toBe(-2 * dt);
  });
});
