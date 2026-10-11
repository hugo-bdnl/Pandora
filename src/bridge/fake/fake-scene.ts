/**
 * Scenes of the FAKE Worker: the 14 bodies of EF-02 on Keplerian orbits around a fixed Sun, 10^4
 * particles (8 000 main belt, 2 000 Kuiper belt), and for the `bench` scene 286 synthetic massive
 * bodies (spec 001 section 4).
 *
 * STAND-IN DATA, NOT PHYSICS OF RECORD. Planet elements: JPL "Keplerian elements for approximate
 * positions", Table 1 (Standish), J2000 ecliptic, valid 1800-2050, frozen at T0
 * (https://ssd.jpl.nasa.gov/planets/approx_pos.html, retrieved 2026-10-11). Small-body elements:
 * JPL SBDB osculating elements rounded to 3 significant digits (API, retrieved 2026-10-11). Radii:
 * JPL planetary physical parameters mean radii (phys_par.html), NSSDC fact sheet for the Moon, Pluto
 * and the asteroids; the Sun is the IAU 2015 B3 nominal radius. GM values are indicative (mass x G).
 * The real Worker brings DE440 GM and radii; the renderer only reads them from `ready`.
 */
import type { BodyDescriptor } from "../../contracts/index.ts";
import { FLOATS_PER_MASSIVE_BODY, FLOATS_PER_PARTICLE } from "../../contracts/index.ts";
import { AU_M, keplerState, orbitFromEclipticElements, type KeplerOrbit } from "./kepler.ts";

/** Fixed seed of the synthetic content, recorded as required for generated scenes. */
export const FAKE_SCENE_SEED = 20_261_001;

/** T0 of spec 001: 2026-01-01 00:00 TDB = JD 2461041.5 -> s since J2000 (JD 2451545.0). */
export const T0_TDB_S = (2_461_041.5 - 2_451_545.0) * 86_400;

export const SECONDS_PER_JULIAN_YEAR = 365.25 * 86_400;

/** Gravitational constant (CODATA 2018), m^3 kg^-1 s^-2. */
const G_SI = 6.6743e-11;

/** Heliocentric GM used for the stand-in mean motions, m^3/s^2 (IAU 2015 B3 nominal GM_sun). */
export const GM_SUN_M3_PER_S2 = 1.3271244e20;

const DEG = Math.PI / 180;
const DAY_S = 86_400;
const JD_J2000 = 2_451_545.0;

interface StandishRow {
  readonly a: readonly [number, number];
  readonly e: readonly [number, number];
  readonly i: readonly [number, number];
  readonly L: readonly [number, number];
  readonly peri: readonly [number, number];
  readonly node: readonly [number, number];
}

// [value at J2000, rate per Julian century]; a in au, angles in degrees. Standish Table 1.
const STANDISH: Readonly<Record<string, StandishRow>> = {
  mercury: { a: [0.38709927, 0.00000037], e: [0.20563593, 0.00001906], i: [7.00497902, -0.00594749], L: [252.2503235, 149472.67411175], peri: [77.45779628, 0.16047689], node: [48.33076593, -0.12534081] },
  venus: { a: [0.72333566, 0.0000039], e: [0.00677672, -0.00004107], i: [3.39467605, -0.0007889], L: [181.9790995, 58517.81538729], peri: [131.60246718, 0.00268329], node: [76.67984255, -0.27769418] },
  earth: { a: [1.00000261, 0.00000562], e: [0.01671123, -0.00004392], i: [-0.00001531, -0.01294668], L: [100.46457166, 35999.37244981], peri: [102.93768193, 0.32327364], node: [0, 0] },
  mars: { a: [1.52371034, 0.00001847], e: [0.0933941, 0.00007882], i: [1.84969142, -0.00813131], L: [-4.55343205, 19140.30268499], peri: [-23.94362959, 0.44441088], node: [49.55953891, -0.29257343] },
  jupiter: { a: [5.202887, -0.00011607], e: [0.04838624, -0.00013253], i: [1.30439695, -0.00183714], L: [34.39644051, 3034.74612775], peri: [14.72847983, 0.21252668], node: [100.47390909, 0.20469106] },
  saturn: { a: [9.53667594, -0.0012506], e: [0.05386179, -0.00050991], i: [2.48599187, 0.00193609], L: [49.95424423, 1222.49362201], peri: [92.59887831, -0.41897216], node: [113.66242448, -0.28867794] },
  uranus: { a: [19.18916464, -0.00196176], e: [0.04725744, -0.00004397], i: [0.77263783, -0.00242939], L: [313.23810451, 428.48202785], peri: [170.9542763, 0.40805281], node: [74.01692503, 0.04240589] },
  neptune: { a: [30.06992276, 0.00026291], e: [0.00859048, 0.00005105], i: [1.77004347, 0.00035372], L: [-55.12002969, 218.45945325], peri: [44.96476227, -0.32241464], node: [131.78422574, -0.00508664] },
};

interface SmallBodyElements {
  readonly aAu: number;
  readonly e: number;
  readonly iDeg: number;
  readonly nodeDeg: number;
  readonly argPeriDeg: number;
  readonly meanAnomalyDeg: number;
  readonly epochJd: number;
}

// JPL SBDB osculating elements, 3 significant digits.
const SMALL_BODIES: Readonly<Record<string, SmallBodyElements>> = {
  ceres: { aAu: 2.77, e: 0.0797, iDeg: 10.6, nodeDeg: 80.2, argPeriDeg: 73.3, meanAnomalyDeg: 274, epochJd: 2_461_200.5 },
  vesta: { aAu: 2.36, e: 0.0902, iDeg: 7.14, nodeDeg: 104, argPeriDeg: 151, meanAnomalyDeg: 81.2, epochJd: 2_461_200.5 },
  pallas: { aAu: 2.77, e: 0.231, iDeg: 34.9, nodeDeg: 173, argPeriDeg: 311, meanAnomalyDeg: 254, epochJd: 2_461_200.5 },
  pluto: { aAu: 39.6, e: 0.252, iDeg: 17.1, nodeDeg: 110, argPeriDeg: 114, meanAnomalyDeg: 38.7, epochJd: 2_457_588.5 },
};

interface BodySpec {
  readonly id: string;
  readonly name: string;
  readonly gmM3PerS2: number;
  readonly radiusM: number;
}

/** EF-02 bodies in StateFrame order. Mars, giants and Pluto are system barycentres in R1 (EF-02). */
const BODY_SPECS: readonly BodySpec[] = [
  { id: "sun", name: "Sun", gmM3PerS2: GM_SUN_M3_PER_S2, radiusM: 695_700e3 },
  { id: "mercury", name: "Mercury", gmM3PerS2: 2.2032e13, radiusM: 2439.4e3 },
  { id: "venus", name: "Venus", gmM3PerS2: 3.24859e14, radiusM: 6051.8e3 },
  { id: "earth", name: "Earth", gmM3PerS2: 3.986e14, radiusM: 6371.0084e3 },
  { id: "moon", name: "Moon", gmM3PerS2: 4.9028e12, radiusM: 1737.4e3 },
  { id: "mars", name: "Mars", gmM3PerS2: 4.28284e13, radiusM: 3389.5e3 },
  { id: "jupiter", name: "Jupiter", gmM3PerS2: 1.266865e17, radiusM: 69_911e3 },
  { id: "saturn", name: "Saturn", gmM3PerS2: 3.793122e16, radiusM: 58_232e3 },
  { id: "uranus", name: "Uranus", gmM3PerS2: 5.793949e15, radiusM: 25_362e3 },
  { id: "neptune", name: "Neptune", gmM3PerS2: 6.835091e15, radiusM: 24_622e3 },
  { id: "pluto", name: "Pluto", gmM3PerS2: 8.696e11, radiusM: 1188.3e3 },
  { id: "ceres", name: "Ceres", gmM3PerS2: 6.263e10, radiusM: 469.7e3 },
  { id: "vesta", name: "Vesta", gmM3PerS2: 1.728e10, radiusM: 262.7e3 },
  { id: "pallas", name: "Pallas", gmM3PerS2: 1.37e10, radiusM: 256e3 },
];

/** Orbit of a body about its parent (index in the body list) or about the fixed origin (-1). */
interface BodyOrbit {
  readonly parentIndex: number;
  readonly orbit: KeplerOrbit | null;
}

export interface FakeScene {
  readonly name: string;
  readonly t0TdbS: number;
  readonly bodies: readonly BodyDescriptor[];
  readonly bodyOrbits: readonly BodyOrbit[];
  readonly particleOrbits: readonly KeplerOrbit[];
}

/** Deterministic PRNG (mulberry32), uniform in [0, 1). */
export function createRng(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4_294_967_296;
  };
}

function planetOrbit(row: StandishRow, t0TdbS: number): KeplerOrbit {
  const T = (t0TdbS / DAY_S) / 36_525;
  const at = (p: readonly [number, number]) => p[0] + p[1] * T;
  const L = at(row.L) * DEG;
  const peri = at(row.peri) * DEG;
  const node = at(row.node) * DEG;
  return orbitFromEclipticElements({
    aM: at(row.a) * AU_M,
    e: at(row.e),
    inclinationRad: at(row.i) * DEG,
    ascendingNodeRad: node,
    argPeriapsisRad: peri - node,
    meanAnomalyAtEpochRad: L - peri,
    tEpochTdbS: t0TdbS,
    meanMotionRadPerS: (row.L[1] * DEG) / (36_525 * DAY_S),
  });
}

function heliocentricOrbit(el: SmallBodyElements): KeplerOrbit {
  const aM = el.aAu * AU_M;
  return orbitFromEclipticElements({
    aM,
    e: el.e,
    inclinationRad: el.iDeg * DEG,
    ascendingNodeRad: el.nodeDeg * DEG,
    argPeriapsisRad: el.argPeriDeg * DEG,
    meanAnomalyAtEpochRad: el.meanAnomalyDeg * DEG,
    tEpochTdbS: (el.epochJd - JD_J2000) * DAY_S,
    meanMotionRadPerS: Math.sqrt(GM_SUN_M3_PER_S2 / aM ** 3),
  });
}

/** Moon about Earth: a = 384 400 km, e = 0.0549, i = 5.145 deg, sidereal period 27.3217 d (NSSDC). Phase arbitrary. */
function moonOrbit(t0TdbS: number): KeplerOrbit {
  return orbitFromEclipticElements({
    aM: 384_400e3,
    e: 0.0549,
    inclinationRad: 5.145 * DEG,
    ascendingNodeRad: 125 * DEG,
    argPeriapsisRad: 318 * DEG,
    meanAnomalyAtEpochRad: 40 * DEG,
    tEpochTdbS: t0TdbS,
    meanMotionRadPerS: (2 * Math.PI) / (27.3217 * DAY_S),
  });
}

interface BeltSpec {
  readonly count: number;
  readonly aMinAu: number;
  readonly aMaxAu: number;
  readonly eMax: number;
  readonly iMaxDeg: number;
}

function randomHeliocentricOrbit(rng: () => number, spec: BeltSpec, t0TdbS: number): KeplerOrbit {
  const aM = (spec.aMinAu + rng() * (spec.aMaxAu - spec.aMinAu)) * AU_M;
  return orbitFromEclipticElements({
    aM,
    e: rng() * spec.eMax,
    inclinationRad: rng() * spec.iMaxDeg * DEG,
    ascendingNodeRad: rng() * 2 * Math.PI,
    argPeriapsisRad: rng() * 2 * Math.PI,
    meanAnomalyAtEpochRad: rng() * 2 * Math.PI,
    tEpochTdbS: t0TdbS,
    meanMotionRadPerS: Math.sqrt(GM_SUN_M3_PER_S2 / aM ** 3),
  });
}

/** Main belt a in [2.1, 3.3] au, e <= 0.2, i <= 15 deg (spec 001 4); Kuiper 30-50 au (e, i chosen here). */
const MAIN_BELT: BeltSpec = { count: 8000, aMinAu: 2.1, aMaxAu: 3.3, eMax: 0.2, iMaxDeg: 15 };
const KUIPER_BELT: BeltSpec = { count: 2000, aMinAu: 30, aMaxAu: 50, eMax: 0.1, iMaxDeg: 15 };
const SYNTHETIC_BODY_COUNT = 286;
/** Bulk density assumed for synthetic bodies, kg/m^3 (assumption, bench only). */
const SYNTHETIC_DENSITY_KG_PER_M3 = 2000;

export function createFakeScene(name: "r1" | "bench"): FakeScene {
  const t0 = T0_TDB_S;
  const rng = createRng(FAKE_SCENE_SEED);
  const bodies: BodyDescriptor[] = BODY_SPECS.map(({ id, name: n, gmM3PerS2, radiusM }) => ({ id, name: n, gmM3PerS2, radiusM }));
  const bodyOrbits: BodyOrbit[] = BODY_SPECS.map((spec): BodyOrbit => {
    if (spec.id === "sun") return { parentIndex: -1, orbit: null };
    if (spec.id === "moon") return { parentIndex: BODY_SPECS.findIndex((s) => s.id === "earth"), orbit: moonOrbit(t0) };
    const row = STANDISH[spec.id];
    if (row !== undefined) return { parentIndex: -1, orbit: planetOrbit(row, t0) };
    const small = SMALL_BODIES[spec.id];
    if (small === undefined) throw new Error(`fake scene: no orbit for ${spec.id}`);
    return { parentIndex: -1, orbit: heliocentricOrbit(small) };
  });

  if (name === "bench") {
    const belt: BeltSpec = { ...MAIN_BELT, count: SYNTHETIC_BODY_COUNT };
    for (let k = 0; k < SYNTHETIC_BODY_COUNT; k++) {
      const massKg = 10 ** (17 + 3 * rng());
      const radiusM = Math.cbrt((3 * massKg) / (4 * Math.PI * SYNTHETIC_DENSITY_KG_PER_M3));
      bodies.push({ id: `synthetic-${String(k).padStart(4, "0")}`, name: `Synthetic ${k}`, gmM3PerS2: G_SI * massKg, radiusM });
      bodyOrbits.push({ parentIndex: -1, orbit: randomHeliocentricOrbit(rng, belt, t0) });
    }
  }

  const particleOrbits: KeplerOrbit[] = [];
  for (const belt of [MAIN_BELT, KUIPER_BELT]) {
    for (let k = 0; k < belt.count; k++) particleOrbits.push(randomHeliocentricOrbit(rng, belt, t0));
  }
  return { name, t0TdbS: t0, bodies, bodyOrbits, particleOrbits };
}

/** Fills `out` (StateFrame layout, I1) with the scene state at `tTdbS`. Allocation free. */
export function sampleFakeScene(scene: FakeScene, tTdbS: number, out: Float64Array): void {
  const bodyCount = scene.bodies.length;
  for (let i = 0; i < bodyCount; i++) {
    const o = FLOATS_PER_MASSIVE_BODY * i;
    const { parentIndex, orbit } = scene.bodyOrbits[i];
    if (orbit === null) {
      out.fill(0, o, o + FLOATS_PER_MASSIVE_BODY);
      continue;
    }
    keplerState(orbit, tTdbS, out, o, o + 3);
    if (parentIndex >= 0) {
      const po = FLOATS_PER_MASSIVE_BODY * parentIndex;
      for (let c = 0; c < FLOATS_PER_MASSIVE_BODY; c++) out[o + c] += out[po + c];
    }
  }
  const base = FLOATS_PER_MASSIVE_BODY * bodyCount;
  const n = scene.particleOrbits.length;
  for (let k = 0; k < n; k++) keplerState(scene.particleOrbits[k], tTdbS, out, base + FLOATS_PER_PARTICLE * k, -1);
}
