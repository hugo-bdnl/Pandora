/**
 * Parsers for the external data of the initial state (ADR-0004, docs/physics/validation.md
 * "Extraction Horizons"): the text returned by the JPL Horizons API (VECTORS table) and the DE440
 * header (`header.440`, GROUP 1040/1041). Pure functions on strings: the network access lives in
 * `tools/ephemeris/`. Both inputs are external data and are validated strictly.
 */
import { AU_M, DAY_S } from "../constants/constants.ts";

export class HorizonsParseError extends Error {
  constructor(detail: string) {
    super(`Horizons data: ${detail}`);
    this.name = "HorizonsParseError";
  }
}

export interface HorizonsVectorsRecord {
  /** "Target body name" line, e.g. "Earth (399)". */
  readonly targetName: string;
  /** Ephemeris declared by Horizons for the target, e.g. "DE441" or "JPL#48". */
  readonly targetEphemerisSource: string;
  /** "Center body name" line. */
  readonly centerName: string;
  readonly centerEphemerisSource: string;
  /** Julian date, TDB, of the (single) table row. */
  readonly jdTdb: number;
  /** Calendar date text of the row, as printed by Horizons. */
  readonly calendarTdb: string;
  /** Position, km, as parsed (no unit conversion). */
  readonly positionKm: readonly [number, number, number];
  /** Velocity, km/s. */
  readonly velocityKmPerS: readonly [number, number, number];
}

function sourceLine(text: string, kind: "Target" | "Center"): { name: string; source: string } {
  const re = new RegExp(`^\\s*${kind} body name:\\s*(.+?)\\s*\\{source:\\s*([^}]+?)\\s*\\}\\s*$`, "m");
  const m = re.exec(text);
  if (m === null) throw new HorizonsParseError(`no "${kind} body name ... {source: ...}" line`);
  return { name: m[1]!, source: m[2]! };
}

/** Parses the `result` text of a Horizons VECTORS query with a single epoch (`CSV_FORMAT='YES'`, `VEC_TABLE='2'`, `OUT_UNITS='KM-S'`). */
export function parseHorizonsVectorsResult(resultText: string): HorizonsVectorsRecord {
  const target = sourceLine(resultText, "Target");
  const center = sourceLine(resultText, "Center");
  const soe = resultText.indexOf("$$SOE");
  const eoe = resultText.indexOf("$$EOE");
  if (soe < 0 || eoe < soe) throw new HorizonsParseError("no $$SOE ... $$EOE table (query rejected or ambiguous target?)");
  const rows = resultText
    .slice(soe + "$$SOE".length, eoe)
    .split("\n")
    .map((l) => l.trim())
    .filter((l) => l.length > 0);
  if (rows.length !== 1) throw new HorizonsParseError(`expected exactly one table row, got ${rows.length}`);
  const cells = rows[0]!.split(",").map((c) => c.trim()).filter((c, i, all) => !(i === all.length - 1 && c === ""));
  if (cells.length !== 8) throw new HorizonsParseError(`expected 8 columns (JDTDB, date, X, Y, Z, VX, VY, VZ), got ${cells.length}`);
  const num = (s: string, what: string): number => {
    const v = Number(s);
    if (!Number.isFinite(v)) throw new HorizonsParseError(`${what} is not a finite number: "${s}"`);
    return v;
  };
  return {
    targetName: target.name,
    targetEphemerisSource: target.source,
    centerName: center.name,
    centerEphemerisSource: center.source,
    jdTdb: num(cells[0]!, "JDTDB"),
    calendarTdb: cells[1]!,
    positionKm: [num(cells[2]!, "X"), num(cells[3]!, "Y"), num(cells[4]!, "Z")],
    velocityKmPerS: [num(cells[5]!, "VX"), num(cells[6]!, "VY"), num(cells[7]!, "VZ")],
  };
}

/**
 * Parses GROUP 1040 (constant names) and GROUP 1041 (values, Fortran `D` exponents) of a DE header
 * into a name -> value map. Values keep every digit of the file (float64 parse of the decimal text).
 */
export function parseDeHeader(headerText: string): ReadonlyMap<string, number> {
  const groupBody = (id: number): string[] => {
    const start = headerText.search(new RegExp(`^GROUP\\s+${id}\\b`, "m"));
    if (start < 0) throw new HorizonsParseError(`header has no GROUP ${id}`);
    const rest = headerText.slice(start);
    const lines = rest.split("\n").slice(1);
    const out: string[] = [];
    for (const line of lines) {
      if (/^GROUP\s+\d+/.test(line)) break;
      out.push(line);
    }
    return out;
  };
  const names1040 = groupBody(1040).join(" ").trim().split(/\s+/);
  const count = Number(names1040[0]);
  const names = names1040.slice(1);
  const values1041 = groupBody(1041).join(" ").trim().split(/\s+/);
  const valuesCount = Number(values1041[0]);
  const rawValues = values1041.slice(1);
  if (!Number.isInteger(count) || count !== valuesCount || names.length !== count || rawValues.length !== count) {
    throw new HorizonsParseError(`inconsistent header: ${names.length} names, ${rawValues.length} values, counts ${count}/${valuesCount}`);
  }
  const map = new Map<string, number>();
  for (let i = 0; i < count; i++) {
    const v = Number(rawValues[i]!.replace(/[dD]/, "e"));
    if (!Number.isFinite(v)) throw new HorizonsParseError(`header value ${names[i]} is not finite`);
    map.set(names[i]!, v);
  }
  return map;
}

function headerValue(header: ReadonlyMap<string, number>, name: string): number {
  const v = header.get(name);
  if (v === undefined) throw new HorizonsParseError(`header has no constant ${name}`);
  return v;
}

/** Conversion of a header GM (au^3/day^2) to m^3/s^2: GM x au^3 / day^2 (constantes.md). */
export function gmHeaderToSi(gmAu3PerDay2: number): number {
  return (gmAu3PerDay2 * (AU_M * AU_M * AU_M)) / (DAY_S * DAY_S);
}

/**
 * GM in m^3/s^2 for a body source name of `R1_BODIES.gmSource`: direct header constants (GMS, GM1, ...,
 * MA0001), or the Earth / Moon split of the Earth-Moon barycentre GMB with EMRAT (constantes.md):
 * GM_Earth = GMB x EMRAT / (1 + EMRAT), GM_Moon = GMB / (1 + EMRAT).
 */
export function gmM3PerS2FromHeader(header: ReadonlyMap<string, number>, source: string): number {
  if (source === "EARTH" || source === "MOON") {
    const gmb = headerValue(header, "GMB");
    const emrat = headerValue(header, "EMRAT");
    return gmHeaderToSi(source === "EARTH" ? (gmb * emrat) / (1 + emrat) : gmb / (1 + emrat));
  }
  return gmHeaderToSi(headerValue(header, source));
}
