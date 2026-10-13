/**
 * Guard against drift: the TOL values hard-coded in helpers/tolerances.ts must equal docs/physics/tolerances.md.
 * If the astrophysicist changes a threshold in the document, this test fails until the helper is updated
 * (the test code never silently keeps an outdated tolerance, and a tolerance is never edited to make a test pass).
 */
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";
import * as tol from "./helpers/tolerances.ts";

const doc = readFileSync(fileURLToPath(new URL("../../docs/physics/tolerances.md", import.meta.url)), "utf8");

const SUPERSCRIPT: Readonly<Record<string, string>> = { "⁰": "0", "¹": "1", "²": "2", "³": "3", "⁴": "4", "⁵": "5", "⁶": "6", "⁷": "7", "⁸": "8", "⁹": "9", "⁻": "-" };

/** "1 × 10⁻¹²" -> 1e-12 ; "2,5" -> 2.5 ; plain numbers pass through. */
function parseNumber(text: string): number {
  const t = text.trim().replace(/\s/g, "");
  const sci = /^([\d,.]+)×10([⁰¹²³⁴⁵⁶⁷⁸⁹⁻]+)$/.exec(t);
  if (sci !== null) {
    const exp = [...sci[2]!].map((c) => SUPERSCRIPT[c]).join("");
    return Number(`${sci[1]!.replace(",", ".")}e${exp}`);
  }
  return Number(t.replace(",", "."));
}

function row(id: string): string[] {
  const line = doc.split("\n").find((l) => l.startsWith(`| ${id} |`));
  if (line === undefined) throw new Error(`${id} not found in tolerances.md`);
  // Backticked formulas contain literal pipes (|dE/E_0|): drop them before splitting into cells.
  return line.replace(/`[^`]*`/g, "").split("|").slice(1, -1).map((c) => c.trim());
}

describe("helpers/tolerances.ts matches docs/physics/tolerances.md", () => {
  it.each([
    ["TOL-01", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-01"]],
    ["TOL-02", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-02"]],
    ["TOL-03", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-03"]],
    ["TOL-04", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-04"]],
    ["TOL-05", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-05"]],
    ["TOL-06", tol.TOL_HORIZONS_PLUS_1Y_KM["TOL-06"]],
  ] as const)("%s, column T0 + 1 an (km)", (id, value) => {
    // | TOL-xx | corps | +1 an | +10 ans | +100 ans | statut | mesure |
    expect(parseNumber(row(id)[2]!)).toBe(value);
  });

  it.each([
    ["TOL-10", tol.TOL_10_ENERGY_100Y],
    ["TOL-11", tol.TOL_11_ANGULAR_MOMENTUM_100Y],
    ["TOL-12", tol.TOL_12_LINEAR_MOMENTUM_100Y],
    ["TOL-14", tol.TOL_14_ENERGY_1PN_100Y],
    ["TOL-15", tol.TOL_15_CONSERVATION_10Y],
    ["TOL-16", tol.TOL_16_KEPLER_CIRCULAR],
    ["TOL-17", tol.TOL_17_KEPLER_ECCENTRIC],
    ["TOL-18", tol.TOL_18_REVERSIBILITY],
  ] as const)("%s (dimensionless threshold)", (id, value) => {
    // | TOL-xx | grandeur | seuil | statut | mesure |
    expect(parseNumber(row(id)[2]!)).toBe(value);
  });

  it("TOL-13 is 1 m", () => {
    expect(row("TOL-13")[2]).toBe("1 m");
    expect(tol.TOL_13_BARYCENTRE_M).toBe(1);
  });

  it("TOL-35 is 1 km at +100 yr and TOL-35b is 1e-6 x periapsis + 1 km", () => {
    expect(row("TOL-35")[2]).toBe("1 km à + 100 ans");
    expect(tol.TOL_35_D4_NO_ENCOUNTER_M).toBe(1000);
    expect(row("TOL-35b")[2]).toBe("1 × 10⁻⁶ × distance de périastre + 1 km");
    expect(tol.tol35bM(1e9)).toBe(1e-6 * 1e9 + 1000);
  });

  it("TOL-37 is 1 m (dense output of a test particle vs Kepler, CA-18)", () => {
    // | TOL-37 | grandeur | seuil | statut | mesure |
    expect(row("TOL-37")[2]).toBe("1 m");
    expect(tol.TOL_37_DENSE_OUTPUT_M).toBe(1);
  });

  it("every body of the Horizons fixture has a TOL id", () => {
    for (const id of Object.keys(tol.TOL_ID_OF_BODY)) expect(tol.TOL_HORIZONS_PLUS_1Y_KM[tol.TOL_ID_OF_BODY[id]!]).toBeGreaterThan(0);
    expect(Object.keys(tol.TOL_ID_OF_BODY)).toHaveLength(14);
  });
});
