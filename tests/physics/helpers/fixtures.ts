/** Loaders for the Horizons reference fixtures and the body parameter table (tests/fixtures). */
import { existsSync, readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import type { SceneBody, SceneDescription } from "../../../src/contracts/index.ts";

const FIXTURES_DIR = fileURLToPath(new URL("../../fixtures/", import.meta.url));
const PUBLIC_PERF_DIR = fileURLToPath(new URL("../../../public/data/perf/", import.meta.url));

export const KM_TO_M = 1000;

export interface HorizonsFixtureBody {
  readonly id: string;
  readonly horizonsCommand: string;
  readonly horizonsSource: string;
  readonly positionKm: readonly [number, number, number];
  readonly velocityKmPerS: readonly [number, number, number];
}

export interface HorizonsFixture {
  readonly header: {
    readonly epochJdTdb: number;
    readonly tdbSecondsSinceJ2000: number;
    readonly epochCalendarTdb: string;
    readonly fetchedAt: string;
    readonly centre: string;
    readonly frame: string;
    readonly queryParameters: Readonly<Record<string, string>>;
  };
  readonly bodies: readonly HorizonsFixtureBody[];
}

export function loadHorizonsFixture(file: "t0-2026-01-01.json" | "t0-plus-365.25d.json"): HorizonsFixture {
  return JSON.parse(readFileSync(`${FIXTURES_DIR}horizons/${file}`, "utf8")) as HorizonsFixture;
}

interface BodyParameter {
  readonly id: string;
  readonly name: string;
  readonly gmM3PerS2: number;
  readonly radiusM: number;
}

export function loadBodyParameters(): readonly BodyParameter[] {
  const doc = JSON.parse(readFileSync(`${FIXTURES_DIR}body-parameters.json`, "utf8")) as { bodies: BodyParameter[] };
  return doc.bodies;
}

/** The 14 R1 bodies at the fixture epoch (Horizons km, km/s -> SI by one multiplication by 1000). */
export function r1BodiesFromFixture(fixture: HorizonsFixture): SceneBody[] {
  const params = new Map(loadBodyParameters().map((p) => [p.id, p]));
  return fixture.bodies.map((b) => {
    const p = params.get(b.id);
    if (p === undefined) throw new Error(`no body parameters for ${b.id}`);
    return {
      id: b.id,
      name: p.name,
      gmM3PerS2: p.gmM3PerS2,
      radiusM: p.radiusM,
      positionM: [b.positionKm[0] * KM_TO_M, b.positionKm[1] * KM_TO_M, b.positionKm[2] * KM_TO_M],
      velocityMPerS: [b.velocityKmPerS[0] * KM_TO_M, b.velocityKmPerS[1] * KM_TO_M, b.velocityKmPerS[2] * KM_TO_M],
    };
  });
}

/** The scene file produced by physics-dev (tools/perf-scene), or null while it does not exist. */
export function loadOfficialScene(name: "r1" | "bench"): SceneDescription | null {
  const path = `${PUBLIC_PERF_DIR}scene-${name}.json`;
  if (!existsSync(path)) return null;
  return JSON.parse(readFileSync(path, "utf8")) as SceneDescription;
}
