/**
 * Build-time extraction of the initial state of the 14 bodies of scene R1 (ADR-0004, spec 001 section 2.1,
 * docs/physics/validation.md "Extraction Horizons"). Not part of the application: it needs the network,
 * the app never does.
 *
 *   node tools/ephemeris/fetch-horizons-t0.ts [--jd=2461041.5] [--out=public/data/perf/horizons-t0.json]
 *
 * For each body it queries the JPL Horizons API (barycentric ICRF, geometric states, km and km/s, TDB),
 * reads the GM from the DE440 header (all float64 digits, converted with the au and day of constantes.md)
 * and checks it against the table of constantes.md. The output JSON carries the source metadata
 * required by ADR-0004 / EF-01: query URL and parameters, API version, ephemeris declared by Horizons
 * for every body, extraction date, epoch, frame and units. Numbers are the parsed Horizons decimals
 * multiplied once by 1000 (km -> m).
 *
 * Exit code 1 on any failure (network error, unexpected epoch, GM mismatch...): nothing is written then.
 */
import { mkdirSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { J2000_JD_TDB, R1_BODIES } from "../../src/sim-core/constants/constants.ts";
import { gmM3PerS2FromHeader, parseDeHeader, parseHorizonsVectorsResult } from "../../src/sim-core/ephemeris/horizons.ts";

const HORIZONS_API = "https://ssd.jpl.nasa.gov/api/horizons.api";
const DE440_HEADER_URL = "https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de440/header.440";
const DAY_S = 86_400;
const REQUEST_SPACING_MS = 300;

/** Fixed parameters of validation.md "Extraction Horizons" (COMMAND and TLIST vary per query). */
const COMMON_PARAMS: Readonly<Record<string, string>> = {
  format: "json",
  OBJ_DATA: "'NO'",
  MAKE_EPHEM: "'YES'",
  EPHEM_TYPE: "'VECTORS'",
  CENTER: "'500@0'",
  REF_SYSTEM: "'ICRF'",
  REF_PLANE: "'FRAME'",
  VEC_TABLE: "'2'",
  VEC_CORR: "'NONE'",
  OUT_UNITS: "'KM-S'",
  TIME_TYPE: "'TDB'",
  CSV_FORMAT: "'YES'",
};

function arg(name: string, fallback: string): string {
  const prefix = `--${name}=`;
  return process.argv.find((a) => a.startsWith(prefix))?.slice(prefix.length) ?? fallback;
}

async function getText(url: string): Promise<string> {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`HTTP ${response.status} for ${url}`);
  return response.text();
}

function queryUrl(command: string, jd: string): string {
  const params = new URLSearchParams({ ...COMMON_PARAMS, COMMAND: `'${command}'`, TLIST: `'${jd}'` });
  return `${HORIZONS_API}?${params.toString()}`;
}

async function main(): Promise<void> {
  const jdText = arg("jd", "2461041.5");
  const jd = Number(jdText);
  const outPath = arg("out", "public/data/perf/horizons-t0.json");
  if (!Number.isFinite(jd)) throw new Error(`--jd must be a number, got ${jdText}`);
  // T0 must lie in 1976-01-01 .. 2076-12-31 TDB (validation.md "Plage de T0"): JD 2442778.5 .. 2479668.5.
  if (jd < 2442778.5 || jd > 2479668.5) throw new Error(`T0 ${jd} outside the supported range [2442778.5, 2479668.5]`);

  const headerText = await getText(DE440_HEADER_URL);
  const header = parseDeHeader(headerText);

  const bodies = [];
  let apiVersion = "";
  for (const def of R1_BODIES) {
    const url = queryUrl(def.horizonsCommand, jdText);
    const json = JSON.parse(await getText(url)) as { result?: unknown; signature?: { version?: string; source?: string } };
    if (typeof json.result !== "string") throw new Error(`Horizons answer for ${def.id} has no result text`);
    apiVersion = json.signature?.version ?? apiVersion;
    const record = parseHorizonsVectorsResult(json.result);
    if (record.jdTdb !== jd) throw new Error(`${def.id}: Horizons returned JD ${record.jdTdb}, expected ${jd}`);
    if (!record.centerName.startsWith("Solar System Barycenter")) throw new Error(`${def.id}: unexpected centre "${record.centerName}"`);

    const gm = gmM3PerS2FromHeader(header, def.gmSource);
    const tolerance = Math.max(1e-12, 0.5 * 10 ** (1 - def.gmReferenceDigits));
    const relativeGap = Math.abs(gm / def.gmReferenceM3PerS2 - 1);
    if (!(relativeGap <= tolerance)) {
      throw new Error(`${def.id}: header GM ${gm} differs from constantes.md ${def.gmReferenceM3PerS2} by ${relativeGap} (> ${tolerance})`);
    }
    bodies.push({
      id: def.id,
      name: def.name,
      horizonsCommand: def.horizonsCommand,
      horizonsTargetName: record.targetName,
      horizonsEphemeris: record.targetEphemerisSource,
      gmM3PerS2: gm,
      gmSource: `DE440 header.440 ${def.gmSource}`,
      radiusM: def.radiusM,
      radiusSource: def.radiusSource,
      positionM: record.positionKm.map((v) => v * 1000),
      velocityMPerS: record.velocityKmPerS.map((v) => v * 1000),
    });
    console.log(`${def.id.padEnd(8)} ${record.targetName.padEnd(36)} {${record.targetEphemerisSource}}  GM gap ${relativeGap.toExponential(1)}`);
    await new Promise((r) => setTimeout(r, REQUEST_SPACING_MS));
  }

  const output = {
    formatVersion: 1,
    description: "Initial state of the 14 bodies of scene R1 (spec 001), barycentric ICRF, SI units.",
    epochJdTdb: jd,
    epochTdbS: (jd - J2000_JD_TDB) * DAY_S,
    epochCalendarTdb: "2026-01-01 00:00:00 TDB",
    frame: "ICRF (REF_SYSTEM='ICRF', REF_PLANE='FRAME'), centre 500@0 (solar system barycentre), geometric states (VEC_CORR='NONE')",
    units: "m, m/s, m^3/s^2 (Horizons km and km/s multiplied by 1000; GM converted from au^3/day^2)",
    source: {
      service: "JPL Horizons API",
      apiVersion,
      endpoint: HORIZONS_API,
      queryParameters: { ...COMMON_PARAMS, COMMAND: "<per body, see bodies[].horizonsCommand>", TLIST: `'${jdText}'` },
      queryUrlExample: queryUrl(R1_BODIES[0]!.horizonsCommand, jdText),
      fetchedAt: new Date().toISOString(),
      gmSource: DE440_HEADER_URL,
      gmNote: "GM read with all digits from header.440 (DE440), converted with au = 149597870700 m and day = 86400 s; Earth and Moon from GMB and EMRAT; checked against docs/physics/constantes.md.",
    },
    bodies,
  };
  mkdirSync(dirname(outPath), { recursive: true });
  writeFileSync(outPath, `${JSON.stringify(output, null, 2)}\n`);
  console.log(`written ${outPath} (T0 = JD ${jd} TDB, ${bodies.length} bodies)`);
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : error);
  process.exit(1);
});
