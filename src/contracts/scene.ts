/**
 * Scene description (interface I1/I4): initial state of a simulation, as stored in
 * `public/data/perf/scene-*.json` and consumed by `Simulation.create` (I2).
 *
 * SI units, ICRF barycentric frame, epoch in TDB seconds since J2000 TDB (ADR-0003).
 * Unit suffixes are part of every field name. No executable code besides constants.
 */

/** Current scene file format version. Bump on any incompatible change. */
export const SCENE_FORMAT_VERSION = 1;

/** Cartesian triple [x, y, z]; unit given by the name of the field that holds it. */
export type Vec3 = readonly [number, number, number];

/** A massive body (integrated by the global IAS15, exerts gravity). */
export interface SceneBody {
  /** Stable identifier, unique in the scene (e.g. "sun", "earth", "synthetic-0042"). */
  readonly id: string;
  /** Display name (not translated; i18n keys are a UI concern). */
  readonly name: string;
  /** GM, m^3/s^2 (DE440 value, never G x M). Must be finite and > 0. */
  readonly gmM3PerS2: number;
  /** Collision radius, m. Must be finite and > 0. */
  readonly radiusM: number;
  /** Position at `epochTdbS`, m, ICRF barycentric. */
  readonly positionM: Vec3;
  /** Velocity at `epochTdbS`, m/s, ICRF barycentric. */
  readonly velocityMPerS: Vec3;
}

/**
 * Test particles in columnar form (flat arrays, length 3 x count for vectors) to keep JSON small and
 * parsing fast. They feel the massive bodies and the solar 1PN term, never act on them
 * (modele-dynamique.md, masses-tests).
 */
export interface SceneParticles {
  readonly count: number;
  /** Interleaved [x0,y0,z0,x1,...], m. Length 3 x count. */
  readonly positionM: readonly number[];
  /** Interleaved [vx0,vy0,vz0,...], m/s. Length 3 x count. */
  readonly velocityMPerS: readonly number[];
  /** Mass-as-GM per particle, m^3/s^2. Length count. Used only for impacts. */
  readonly gmM3PerS2: readonly number[];
}

/** Full scene. */
export interface SceneDescription {
  readonly formatVersion: typeof SCENE_FORMAT_VERSION;
  /** Scene name, e.g. "r1" or "bench" (spec 001 section 4). */
  readonly name: string;
  /** Epoch of all states, s TDB since J2000 TDB (T0 of spec 001 = JD 2461041.5 TDB). */
  readonly epochTdbS: number;
  /** Seed of the generator that produced synthetic content (fixed seed, recorded). */
  readonly seed: number;
  /**
   * Index in `bodies` of the primary (Sun) carrying the 1PN term, or -1 for none.
   * Body order here defines the body order of every StateFrame.
   */
  readonly primaryIndex: number;
  readonly bodies: readonly SceneBody[];
  readonly particles: SceneParticles;
}
