/**
 * Deterministic synthetic content for the performance scenes (spec 001 section 4): seeded generator,
 * Kepler elements -> Cartesian state, and the assembly of the `r1` and `bench` scenes from the Horizons
 * T0 state. Used by `tools/perf-scene/generate.ts`; tested in `synthetic-orbits.test.ts`.
 *
 * Determinism: the pseudo-random stream is `mulberry32` (32-bit integer arithmetic: identical on every
 * engine). The orbit conversion uses `Math.sin/cos/sqrt/pow`, whose last bit is engine-dependent
 * (ECMA-262), so the generated files are committed as the single source of truth; regenerating on the
 * same engine reproduces them bit for bit.
 *
 * Distribution choices that the spec does not fix are marked "[choice]" and recorded in the scene
 * provenance: they only shape a stress test (cost of N bodies and 10^4 particles), not physical truth.
 */
import { SCENE_FORMAT_VERSION } from "../../contracts/index.ts";
import type { SceneBody, SceneDescription, Vec3 } from "../../contracts/index.ts";
import { ARCSEC_TO_RAD, AU_M, G_M3_PER_KG_S2, GM_SUN_M3_PER_S2, OBLIQUITY_J2000_ARCSEC } from "../constants/constants.ts";

/** Pseudo-random generator mulberry32 (Tommy Ettinger, public domain): uniform in [0, 1), 32-bit state. */
export function mulberry32(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

export interface KeplerElements {
  /** Semi-major axis, m. */
  readonly aM: number;
  readonly eccentricity: number;
  readonly inclinationRad: number;
  /** Longitude of the ascending node, rad. */
  readonly nodeRad: number;
  /** Argument of perihelion, rad. */
  readonly argPeriRad: number;
  readonly meanAnomalyRad: number;
}

/** Solves Kepler's equation E - e sin E = M by Newton's method (|dE| < 1e-14, at most 60 iterations). */
export function solveKepler(meanAnomalyRad: number, e: number): number {
  let E = meanAnomalyRad + e * Math.sin(meanAnomalyRad);
  for (let i = 0; i < 60; i++) {
    const dE = (E - e * Math.sin(E) - meanAnomalyRad) / (1 - e * Math.cos(E));
    E -= dE;
    if (Math.abs(dE) < 1e-14) break;
  }
  return E;
}

const OBLIQUITY_RAD = OBLIQUITY_J2000_ARCSEC * ARCSEC_TO_RAD;

/**
 * Heliocentric state (m, m/s) of a body with ecliptic-J2000 `elements` around a mass `muM3PerS2`,
 * rotated to the ICRF axes with the J2000 obliquity (constants.ts).
 */
export function keplerElementsToIcrfState(el: KeplerElements, muM3PerS2: number): { positionM: Vec3; velocityMPerS: Vec3 } {
  const e = el.eccentricity;
  const E = solveKepler(el.meanAnomalyRad, e);
  const cosE = Math.cos(E);
  const sinE = Math.sin(E);
  const sqrt1me2 = Math.sqrt(1 - e * e);
  const r = el.aM * (1 - e * cosE);
  const speedFactor = Math.sqrt(muM3PerS2 * el.aM) / r;
  const xp = el.aM * (cosE - e);
  const yp = el.aM * sqrt1me2 * sinE;
  const vxp = -speedFactor * sinE;
  const vyp = speedFactor * sqrt1me2 * cosE;
  const cO = Math.cos(el.nodeRad);
  const sO = Math.sin(el.nodeRad);
  const cw = Math.cos(el.argPeriRad);
  const sw = Math.sin(el.argPeriRad);
  const ci = Math.cos(el.inclinationRad);
  const si = Math.sin(el.inclinationRad);
  const m11 = cO * cw - sO * sw * ci;
  const m12 = -cO * sw - sO * cw * ci;
  const m21 = sO * cw + cO * sw * ci;
  const m22 = -sO * sw + cO * cw * ci;
  const m31 = sw * si;
  const m32 = cw * si;
  const toIcrf = (x: number, y: number, z: number): Vec3 => {
    const ce = Math.cos(OBLIQUITY_RAD);
    const se = Math.sin(OBLIQUITY_RAD);
    return [x, y * ce - z * se, y * se + z * ce];
  };
  return {
    positionM: toIcrf(m11 * xp + m12 * yp, m21 * xp + m22 * yp, m31 * xp + m32 * yp),
    velocityMPerS: toIcrf(m11 * vxp + m12 * vyp, m21 * vxp + m22 * vyp, m31 * vxp + m32 * vyp),
  };
}

// ------------------------------------------------------------------ scene assembly

/** Subset of `public/data/perf/horizons-t0.json` read by the generator (written by tools/ephemeris). */
export interface HorizonsT0File {
  readonly epochTdbS: number;
  readonly epochJdTdb: number;
  readonly source: unknown;
  readonly bodies: readonly {
    readonly id: string;
    readonly name: string;
    readonly gmM3PerS2: number;
    readonly radiusM: number;
    readonly positionM: Vec3;
    readonly velocityMPerS: Vec3;
  }[];
}

/** Ranges of a synthetic orbit population. */
export interface OrbitPopulation {
  readonly semiMajorAxisAu: readonly [number, number];
  readonly eccentricityMax: number;
  readonly inclinationMaxDeg: number;
}

/** Spec 001 section 4 (bench synthetic bodies, also used for the main-belt particles [choice]). */
export const MAIN_BELT: OrbitPopulation = { semiMajorAxisAu: [2.1, 3.3], eccentricityMax: 0.2, inclinationMaxDeg: 15 };
/** Spec 001 section 4 gives only a = 30..50 au for the Kuiper particles; e and i limits as the belt [choice]. */
export const KUIPER_BELT: OrbitPopulation = { semiMajorAxisAu: [30, 50], eccentricityMax: 0.2, inclinationMaxDeg: 15 };

export const PERF_SCENE_SEED = 1346456132;
export const PARTICLE_COUNT_MAIN_BELT = 8000;
export const PARTICLE_COUNT_KUIPER = 2000;
export const SYNTHETIC_BODY_COUNT = 286;
/** Synthetic body mass range, kg (spec 001 section 4). Log-uniform [choice]. */
export const SYNTHETIC_MASS_RANGE_KG: readonly [number, number] = [1e17, 1e20];
/** Bulk density turning a synthetic mass into a collision radius, kg/m^3 [choice: typical asteroid, not sourced]. */
export const SYNTHETIC_DENSITY_KG_PER_M3 = 2000;
/** Mass of every test particle, kg: only used by impacts, absent from this prototype's dynamics [choice]. */
export const PARTICLE_MASS_KG = 1e12;

/** Offset of the seed for the synthetic massive bodies, so that the particles are the same in both scenes. */
const SYNTHETIC_BODY_SEED_OFFSET = 0x9e3779b9;

function drawElements(rng: () => number, pop: OrbitPopulation): KeplerElements {
  const aAu = pop.semiMajorAxisAu[0] + (pop.semiMajorAxisAu[1] - pop.semiMajorAxisAu[0]) * rng();
  const e = pop.eccentricityMax * rng();
  const inc = ((pop.inclinationMaxDeg * Math.PI) / 180) * rng();
  const node = 2 * Math.PI * rng();
  const argPeri = 2 * Math.PI * rng();
  const meanAnomaly = 2 * Math.PI * rng();
  return { aM: aAu * AU_M, eccentricity: e, inclinationRad: inc, nodeRad: node, argPeriRad: argPeri, meanAnomalyRad: meanAnomaly };
}

function add3(a: Vec3, b: Vec3): Vec3 {
  return [a[0] + b[0], a[1] + b[1], a[2] + b[2]];
}

export interface GeneratedPerfScene {
  readonly scene: SceneDescription;
  /** Generator description stored next to the scene in the JSON file (ignored by the simulation). */
  readonly provenance: Readonly<Record<string, unknown>>;
}

/**
 * Builds scene `r1` (14 Horizons bodies + 10^4 particles) or `bench` (+ 286 synthetic massive bodies).
 * Heliocentric states are added to the barycentric state of the Sun (`bodies[0]`, id "sun").
 */
export function generatePerfScene(t0: HorizonsT0File, kind: "r1" | "bench", seed: number = PERF_SCENE_SEED): GeneratedPerfScene {
  const sun = t0.bodies.find((b) => b.id === "sun");
  if (sun === undefined || t0.bodies[0] !== sun) throw new RangeError('the Sun must be bodies[0] of the T0 file (id "sun")');
  const bodies: SceneBody[] = t0.bodies.map((b) => ({
    id: b.id,
    name: b.name,
    gmM3PerS2: b.gmM3PerS2,
    radiusM: b.radiusM,
    positionM: b.positionM,
    velocityMPerS: b.velocityMPerS,
  }));

  if (kind === "bench") {
    const rng = mulberry32((seed ^ SYNTHETIC_BODY_SEED_OFFSET) >>> 0);
    const [mMin, mMax] = SYNTHETIC_MASS_RANGE_KG;
    for (let i = 0; i < SYNTHETIC_BODY_COUNT; i++) {
      const el = drawElements(rng, MAIN_BELT);
      const massKg = mMin * Math.pow(mMax / mMin, rng());
      const helio = keplerElementsToIcrfState(el, GM_SUN_M3_PER_S2);
      bodies.push({
        id: `synthetic-${String(i).padStart(4, "0")}`,
        name: `Synthetic ${i}`,
        gmM3PerS2: G_M3_PER_KG_S2 * massKg,
        radiusM: Math.cbrt((3 * massKg) / (4 * Math.PI * SYNTHETIC_DENSITY_KG_PER_M3)),
        positionM: add3(sun.positionM, helio.positionM),
        velocityMPerS: add3(sun.velocityMPerS, helio.velocityMPerS),
      });
    }
  }

  const rng = mulberry32(seed);
  const total = PARTICLE_COUNT_MAIN_BELT + PARTICLE_COUNT_KUIPER;
  const positionM: number[] = new Array<number>(3 * total);
  const velocityMPerS: number[] = new Array<number>(3 * total);
  const gmM3PerS2: number[] = new Array<number>(total).fill(G_M3_PER_KG_S2 * PARTICLE_MASS_KG);
  for (let k = 0; k < total; k++) {
    const pop = k < PARTICLE_COUNT_MAIN_BELT ? MAIN_BELT : KUIPER_BELT;
    const helio = keplerElementsToIcrfState(drawElements(rng, pop), GM_SUN_M3_PER_S2);
    const p = add3(sun.positionM, helio.positionM);
    const v = add3(sun.velocityMPerS, helio.velocityMPerS);
    for (let c = 0; c < 3; c++) {
      positionM[3 * k + c] = p[c]!;
      velocityMPerS[3 * k + c] = v[c]!;
    }
  }

  const scene: SceneDescription = {
    formatVersion: SCENE_FORMAT_VERSION,
    name: kind,
    epochTdbS: t0.epochTdbS,
    seed,
    primaryIndex: 0,
    bodies,
    particles: { count: total, positionM, velocityMPerS, gmM3PerS2 },
  };
  const provenance = {
    generator: "tools/perf-scene/generate.ts (src/sim-core/ephemeris/synthetic-orbits.ts)",
    prng: "mulberry32; particles use `seed`, synthetic massive bodies use `seed ^ 0x9e3779b9`",
    seed,
    t0JdTdb: t0.epochJdTdb,
    t0Source: t0.source,
    massiveBodies: { fromHorizons: t0.bodies.length, synthetic: kind === "bench" ? SYNTHETIC_BODY_COUNT : 0 },
    particles: {
      mainBelt: { count: PARTICLE_COUNT_MAIN_BELT, ...MAIN_BELT },
      kuiper: { count: PARTICLE_COUNT_KUIPER, ...KUIPER_BELT },
      massKg: PARTICLE_MASS_KG,
    },
    syntheticBodies: kind === "bench" ? { population: MAIN_BELT, massRangeKg: SYNTHETIC_MASS_RANGE_KG, massDistribution: "log-uniform", densityKgPerM3: SYNTHETIC_DENSITY_KG_PER_M3 } : null,
    elementDistribution: "a, e, i, node, argument of perihelion, mean anomaly independent and uniform in their ranges (not a realistic population) [choice]",
    frame: `Elements in the J2000 ecliptic (obliquity ${OBLIQUITY_J2000_ARCSEC} arcsec, IAU 1976), heliocentric around GM_sun (DE440), added to the barycentric ICRF state of the Sun; GM = G m with G = ${G_M3_PER_KG_S2} (CODATA 2022) for the masses given in kg`,
    note: "Synthetic bodies are added without recentring the barycentre (their total mass, ~1e-9 solar masses, is negligible).",
  };
  return { scene, provenance };
}
