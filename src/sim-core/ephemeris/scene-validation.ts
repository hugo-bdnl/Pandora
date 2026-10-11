/**
 * Validation of a `SceneDescription` at the trust boundary (ADR-0004: "le JSON est valide par schema au
 * chargement"; spec 001 section 4). A scene file is external data: nothing in it is trusted.
 *
 * Unknown fields (for example the `provenance` block written by the generators) are ignored and not
 * returned: the result is a clean copy with only the fields of `SceneDescription`.
 */
import { SCENE_FORMAT_VERSION } from "../../contracts/index.ts";
import type { SceneBody, SceneDescription, SceneParticles, Vec3 } from "../../contracts/index.ts";

/** Thrown when a scene fails validation; `message` names the offending field. */
export class SceneInvalidError extends Error {
  constructor(detail: string) {
    super(`Invalid scene: ${detail}`);
    this.name = "SceneInvalidError";
  }
}

type Rec = Readonly<Record<string, unknown>>;

const isRecord = (v: unknown): v is Rec => typeof v === "object" && v !== null && !Array.isArray(v);
const isFiniteNumber = (v: unknown): v is number => typeof v === "number" && Number.isFinite(v);

function finiteVec3(v: unknown, path: string): Vec3 {
  if (!Array.isArray(v) || v.length !== 3 || !v.every(isFiniteNumber)) throw new SceneInvalidError(`${path} must be an array of 3 finite numbers`);
  return [v[0] as number, v[1] as number, v[2] as number];
}

function finiteArray(v: unknown, length: number, path: string): number[] {
  if (!Array.isArray(v) || v.length !== length) throw new SceneInvalidError(`${path} must be an array of ${length} numbers`);
  for (let i = 0; i < length; i++) {
    if (!isFiniteNumber(v[i])) throw new SceneInvalidError(`${path}[${i}] must be a finite number`);
  }
  return v as number[];
}

function validateBody(v: unknown, index: number): SceneBody {
  const path = `bodies[${index}]`;
  if (!isRecord(v)) throw new SceneInvalidError(`${path} must be an object`);
  if (typeof v["id"] !== "string" || v["id"].length === 0) throw new SceneInvalidError(`${path}.id must be a non-empty string`);
  if (typeof v["name"] !== "string") throw new SceneInvalidError(`${path}.name must be a string`);
  const gm = v["gmM3PerS2"];
  if (!isFiniteNumber(gm) || !(gm > 0)) throw new SceneInvalidError(`${path}.gmM3PerS2 must be finite and > 0`);
  const radius = v["radiusM"];
  if (!isFiniteNumber(radius) || !(radius > 0)) throw new SceneInvalidError(`${path}.radiusM must be finite and > 0`);
  return {
    id: v["id"],
    name: v["name"],
    gmM3PerS2: gm,
    radiusM: radius,
    positionM: finiteVec3(v["positionM"], `${path}.positionM`),
    velocityMPerS: finiteVec3(v["velocityMPerS"], `${path}.velocityMPerS`),
  };
}

function validateParticles(v: unknown): SceneParticles {
  if (!isRecord(v)) throw new SceneInvalidError("particles must be an object");
  const count = v["count"];
  if (typeof count !== "number" || !Number.isInteger(count) || count < 0) throw new SceneInvalidError("particles.count must be an integer >= 0");
  const gm = finiteArray(v["gmM3PerS2"], count, "particles.gmM3PerS2");
  for (let i = 0; i < count; i++) if (gm[i]! < 0) throw new SceneInvalidError(`particles.gmM3PerS2[${i}] must be >= 0`);
  return {
    count,
    positionM: finiteArray(v["positionM"], 3 * count, "particles.positionM"),
    velocityMPerS: finiteArray(v["velocityMPerS"], 3 * count, "particles.velocityMPerS"),
    gmM3PerS2: gm,
  };
}

/** Validates an untrusted value as a scene and returns a clean copy; throws `SceneInvalidError`. */
export function validateSceneDescription(value: unknown): SceneDescription {
  if (!isRecord(value)) throw new SceneInvalidError("scene must be an object");
  if (value["formatVersion"] !== SCENE_FORMAT_VERSION) {
    throw new SceneInvalidError(`formatVersion must be ${SCENE_FORMAT_VERSION}, got ${String(value["formatVersion"])}`);
  }
  if (typeof value["name"] !== "string") throw new SceneInvalidError("name must be a string");
  const epoch = value["epochTdbS"];
  if (!isFiniteNumber(epoch)) throw new SceneInvalidError("epochTdbS must be a finite number");
  const seed = value["seed"];
  if (!isFiniteNumber(seed)) throw new SceneInvalidError("seed must be a finite number");
  const bodiesRaw = value["bodies"];
  if (!Array.isArray(bodiesRaw)) throw new SceneInvalidError("bodies must be an array");
  const bodies = bodiesRaw.map(validateBody);
  const ids = new Set<string>();
  for (const b of bodies) {
    if (ids.has(b.id)) throw new SceneInvalidError(`duplicate body id "${b.id}"`);
    ids.add(b.id);
  }
  const primary = value["primaryIndex"];
  if (typeof primary !== "number" || !Number.isInteger(primary) || primary < -1 || primary >= bodies.length) {
    throw new SceneInvalidError("primaryIndex must be -1 or a valid body index");
  }
  return {
    formatVersion: SCENE_FORMAT_VERSION,
    name: value["name"],
    epochTdbS: epoch,
    seed,
    primaryIndex: primary,
    bodies,
    particles: validateParticles(value["particles"]),
  };
}
