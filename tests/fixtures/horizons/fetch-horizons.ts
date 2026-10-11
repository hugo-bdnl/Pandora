/**
 * Extracts the Horizons reference fixtures of spec 001 (CA-14). Run: `node tests/fixtures/horizons/fetch-horizons.ts`.
 * Query parameters are those of docs/physics/validation.md "Extraction Horizons". The output is NEVER
 * regenerated from the simulator (skill physics-validation). Re-running refreshes `fetchedAt`; values
 * must stay identical (Horizons is deterministic for a given ephemeris version).
 *
 * Epochs: T0 = 2026-01-01 00:00 TDB (JD 2461041.5) and T0 + 365.25 d (JD 2461406.75, 2027-01-01 06:00 TDB).
 */
import { writeFileSync } from "node:fs";

const API_URL = "https://ssd.jpl.nasa.gov/api/horizons.api";

/** R1 bodies in scene order (docs/physics/constantes.md, "Choix barycentre ou corps"). */
export const R1_BODIES = [
  { id: "sun", command: "10" },
  { id: "mercury", command: "199" },
  { id: "venus", command: "299" },
  { id: "earth", command: "399" },
  { id: "moon", command: "301" },
  { id: "mars-system", command: "4" },
  { id: "jupiter-system", command: "5" },
  { id: "saturn-system", command: "6" },
  { id: "uranus-system", command: "7" },
  { id: "neptune-system", command: "8" },
  { id: "pluto-system", command: "9" },
  { id: "ceres", command: "1;" },
  { id: "pallas", command: "2;" },
  { id: "vesta", command: "4;" },
] as const;

const EPOCHS = [
  { label: "t0", jdTdb: "2461041.5", calendarTdb: "2026-01-01T00:00:00 TDB", file: "t0-2026-01-01.json" },
  { label: "t0-plus-1-julian-year", jdTdb: "2461406.75", calendarTdb: "2027-01-01T06:00:00 TDB", file: "t0-plus-365.25d.json" },
] as const;

const QUERY_PARAMS = {
  format: "json",
  EPHEM_TYPE: "VECTORS",
  CENTER: "500@0",
  REF_SYSTEM: "ICRF",
  REF_PLANE: "FRAME",
  VEC_TABLE: "2",
  VEC_CORR: "NONE",
  OUT_UNITS: "KM-S",
  TIME_TYPE: "TDB",
  CSV_FORMAT: "YES",
  OBJ_DATA: "NO",
} as const;

function quote(v: string): string {
  return `'${v}'`;
}

async function fetchBody(command: string): Promise<string> {
  const params = new URLSearchParams();
  for (const [k, v] of Object.entries(QUERY_PARAMS)) params.set(k, k === "format" ? v : quote(v));
  params.set("COMMAND", quote(command));
  params.set("TLIST", quote(EPOCHS.map((e) => e.jdTdb).join(" ")));
  const url = `${API_URL}?${params.toString()}`;
  const res = await fetch(url);
  if (!res.ok) throw new Error(`Horizons HTTP ${res.status} for ${command}`);
  const json = (await res.json()) as { result?: string };
  if (typeof json.result !== "string") throw new Error(`Horizons: no result for ${command}`);
  return json.result;
}

function parse(command: string, text: string): { source: string; targetName: string; rows: Map<string, number[]> } {
  const target = /Target body name:\s*(.+?)\s*\{source:\s*([^}]+)\}/.exec(text);
  if (target === null) throw new Error(`cannot find target/source for ${command}`);
  const soe = text.indexOf("$$SOE");
  const eoe = text.indexOf("$$EOE");
  if (soe < 0 || eoe < 0) throw new Error(`no data block for ${command}: ${text.slice(0, 400)}`);
  const rows = new Map<string, number[]>();
  for (const line of text.slice(soe + 5, eoe).split("\n").map((l) => l.trim()).filter((l) => l.length > 0)) {
    const cols = line.split(",").map((c) => c.trim());
    // JDTDB, calendar, X, Y, Z, VX, VY, VZ
    rows.set(Number(cols[0]).toString(), cols.slice(2, 8).map(Number));
  }
  return { source: target[2]!.trim(), targetName: target[1]!.trim(), rows };
}

const fetchedAt = new Date().toISOString();
const perBody = [];
for (const b of R1_BODIES) {
  const parsed = parse(b.command, await fetchBody(b.command));
  perBody.push({ ...b, ...parsed });
}

for (const epoch of EPOCHS) {
  const bodies = perBody.map((b) => {
    const row = b.rows.get(Number(epoch.jdTdb).toString());
    if (row === undefined || row.length !== 6 || row.some((x) => !Number.isFinite(x))) {
      throw new Error(`missing/invalid row for ${b.id} at JD ${epoch.jdTdb}`);
    }
    return {
      id: b.id,
      horizonsCommand: b.command,
      horizonsTargetName: b.targetName,
      horizonsSource: b.source,
      positionKm: row.slice(0, 3),
      velocityKmPerS: row.slice(3, 6),
    };
  });
  const doc = {
    header: {
      description: "JPL Horizons geometric state vectors, reference data for spec 001 (CA-14). Never regenerate from the simulator.",
      apiUrl: API_URL,
      queryParameters: { ...QUERY_PARAMS, COMMAND: "<per body, see bodies[].horizonsCommand>", TLIST: EPOCHS.map((e) => e.jdTdb).join(" ") },
      target: "14 R1 bodies (docs/physics/constantes.md): Mars..Pluto as system barycentres (IDs 4-9)",
      centre: "500@0 (solar system barycentre)",
      frame: "ICRF axes (REF_SYSTEM=ICRF, REF_PLANE=FRAME)",
      timeScale: "TDB",
      epochLabel: epoch.label,
      epochJdTdb: Number(epoch.jdTdb),
      epochCalendarTdb: epoch.calendarTdb,
      tdbSecondsSinceJ2000: (Number(epoch.jdTdb) - 2451545.0) * 86400,
      step: "discrete time list (TLIST)",
      units: "position km, velocity km/s (as published; convert to m, m/s with one multiplication by 1000)",
      aberration: "none (VEC_CORR=NONE)",
      fetchedAt,
    },
    bodies,
  };
  writeFileSync(new URL(epoch.file, import.meta.url), `${JSON.stringify(doc, null, 2)}\n`);
  console.log(`wrote ${epoch.file}`);
}
