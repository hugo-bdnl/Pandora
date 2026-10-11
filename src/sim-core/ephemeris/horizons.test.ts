import { describe, expect, it } from "vitest";
import { R1_BODIES } from "../constants/constants.ts";
import { gmHeaderToSi, gmM3PerS2FromHeader, HorizonsParseError, parseDeHeader, parseHorizonsVectorsResult } from "./horizons.ts";

// Excerpt of a real Horizons API answer (query of docs/physics/validation.md, fetched 2026-10-11, target 399).
const EARTH = `
*******************************************************************************
Ephemeris / API_USER Sun Oct 11 11:00:17 2026 Pasadena, USA      / Horizons
*******************************************************************************
Target body name: Earth (399)                     {source: DE441}
Center body name: Solar System Barycenter (0)     {source: DE441}
Center-site name: BODY CENTER
*******************************************************************************
            JDTDB,            Calendar Date (TDB),                      X,                      Y,                      Z,                     VX,                     VY,                     VZ,
**************************************************************************************************************************************************************************************************
$$SOE
2461041.500000000, A.D. 2026-Jan-01 00:00:00.0000, -2.653100241556548E+07,  1.320643995462592E+08,  5.726870337495859E+07, -2.977650610770464E+01, -4.950768712267514E+00, -2.146229769311948E+00,
$$EOE
**************************************************************************************************************************************************************************************************
`;

describe("parseHorizonsVectorsResult", () => {
  it("extracts source metadata, epoch and the state with all digits", () => {
    const r = parseHorizonsVectorsResult(EARTH);
    expect(r.targetName).toBe("Earth (399)");
    expect(r.targetEphemerisSource).toBe("DE441");
    expect(r.centerName).toBe("Solar System Barycenter (0)");
    expect(r.jdTdb).toBe(2461041.5);
    expect(r.calendarTdb).toBe("A.D. 2026-Jan-01 00:00:00.0000");
    expect(r.positionKm).toEqual([-2.653100241556548e7, 1.320643995462592e8, 5.726870337495859e7]);
    expect(r.velocityKmPerS[0]).toBe(-29.77650610770464);
  });

  it("rejects answers without a table, with several rows or with missing columns", () => {
    expect(() => parseHorizonsVectorsResult("Target body name: X (1)  {source: DE441}\nCenter body name: Y (0)  {source: DE441}\nNo ephemeris for target")).toThrow(HorizonsParseError);
    expect(() => parseHorizonsVectorsResult(EARTH.replace("$$EOE", () => "2461042.5, A.D., 1,2,3,4,5,6,7,\n$$EOE"))).toThrow(/exactly one/);
    expect(() => parseHorizonsVectorsResult(EARTH.replace(", -2.146229769311948E+00,", ","))).toThrow(/8 columns/);
    expect(() => parseHorizonsVectorsResult(EARTH.replace("-2.653100241556548E+07", "abc"))).toThrow(/not a finite/);
    expect(() => parseHorizonsVectorsResult(EARTH.replace(/Target body name.*\n/, ""))).toThrow(/Target body name/);
  });
});

const HEADER = `KSIZE= 2036    NCOEFF= 1018

GROUP   1040

   5
  AU      EMRAT   GMB     GM1     GMS
  
GROUP   1041

   5
  0.149597870699999988D+09  0.813005682214972154D+02  0.899701139294734660D-09  0.491250019488931818D-10
  0.295912208284119561D-03

GROUP   1050
`;

describe("parseDeHeader / GM conversion (constantes.md)", () => {
  it("reads names and Fortran D values in order", () => {
    const h = parseDeHeader(HEADER);
    expect(h.size).toBe(5);
    expect(h.get("AU")).toBe(149597870.69999999);
    expect(h.get("GMS")).toBe(0.295912208284119561e-3);
  });

  it("converts the Sun GM to the DE440 SI value of constantes.md (1.32712440041279419e20) within 1e-12", () => {
    const h = parseDeHeader(HEADER);
    // The real header has GMS = 0.295912208284119561D-03; the table gives 1.327 124 400 412 794 19e20.
    expect(Math.abs(gmM3PerS2FromHeader(h, "GMS") / 1.32712440041279419e20 - 1)).toBeLessThan(1e-12);
    expect(Math.abs(gmHeaderToSi(1) / ((149_597_870_700 ** 3) / 86_400 ** 2) - 1)).toBeLessThan(1e-15);
  });

  it("splits the Earth-Moon barycentre with EMRAT", () => {
    const h = parseDeHeader(HEADER);
    const earth = gmM3PerS2FromHeader(h, "EARTH");
    const moon = gmM3PerS2FromHeader(h, "MOON");
    expect(Math.abs(earth / moon - 81.30056822149722) / 81.3).toBeLessThan(1e-15);
    expect(Math.abs((earth + moon) / gmHeaderToSi(0.89970113929473466e-9) - 1)).toBeLessThan(1e-15);
  });

  it("rejects an inconsistent header and unknown constants", () => {
    expect(() => parseDeHeader("GROUP   1040\n\n 2\n A B\n\nGROUP   1041\n\n 2\n 1.0D+00\n")).toThrow(HorizonsParseError);
    expect(() => parseDeHeader("nothing")).toThrow(HorizonsParseError);
    expect(() => gmM3PerS2FromHeader(parseDeHeader(HEADER), "GM9")).toThrow(/no constant/);
  });
});

describe("R1_BODIES table", () => {
  it("lists the 14 bodies of EF-02 with unique ids, Sun first, positive radii", () => {
    expect(R1_BODIES).toHaveLength(14);
    expect(R1_BODIES[0]!.id).toBe("sun");
    expect(new Set(R1_BODIES.map((b) => b.id)).size).toBe(14);
    for (const b of R1_BODIES) {
      expect(b.radiusM).toBeGreaterThan(0);
      expect(b.gmReferenceM3PerS2).toBeGreaterThan(0);
    }
  });
});
