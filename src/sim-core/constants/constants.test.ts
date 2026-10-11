import { describe, expect, it } from "vitest";
import { AU_M, DAY_S, GM_SUN_M3_PER_S2, JULIAN_YEAR_S, SPEED_OF_LIGHT_M_PER_S } from "./constants.ts";

describe("constants (docs/physics/constantes.md)", () => {
  it("holds the exact defined values", () => {
    expect(SPEED_OF_LIGHT_M_PER_S).toBe(299_792_458);
    expect(AU_M).toBe(149_597_870_700);
    expect(DAY_S).toBe(86_400);
    expect(JULIAN_YEAR_S).toBe(365.25 * 86_400);
  });

  it("uses the DE440 GM of the Sun (not G x M, not the Horizons header value)", () => {
    expect(GM_SUN_M3_PER_S2).toBe(1.32712440041279419e20);
  });
});

describe("1PN coefficients derived from beta = gamma = 1", () => {
  it("are 4, 1, 4", async () => {
    const c = await import("./constants.ts");
    expect([c.PN_COEFF_MU_OVER_R, c.PN_COEFF_V2, c.PN_COEFF_RDOTV]).toEqual([4, 1, 4]);
  });
});
