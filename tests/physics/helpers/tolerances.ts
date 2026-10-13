/**
 * Numeric thresholds of the physics gate. EVERY value cites its identifier in docs/physics/tolerances.md
 * (skill physics-validation: no hard-coded tolerance without a TOL reference). `tolerances-sync.test.ts`
 * parses that document and fails if a value here drifts from it.
 */

/** TOL-01..TOL-06, column "T0 + 1 an", km (Newton + 1PN, IAS15 eps = 1e-9). Status P (provisional). */
export const TOL_HORIZONS_PLUS_1Y_KM = {
  "TOL-01": 1, // Mercury, Venus, Earth, Mars (system)
  "TOL-02": 1, // Jupiter, Saturn, Uranus
  "TOL-03": 1, // Neptune, Pluto
  "TOL-04": 60, // Moon
  "TOL-05": 3, // Ceres, Pallas, Vesta
  "TOL-06": 1, // Sun
} as const;

/** Body id (fixtures/horizons) -> TOL id of its "+1 an" threshold. */
export const TOL_ID_OF_BODY: Readonly<Record<string, keyof typeof TOL_HORIZONS_PLUS_1Y_KM>> = {
  mercury: "TOL-01",
  venus: "TOL-01",
  earth: "TOL-01",
  "mars-system": "TOL-01",
  "jupiter-system": "TOL-02",
  "saturn-system": "TOL-02",
  "uranus-system": "TOL-02",
  "neptune-system": "TOL-03",
  "pluto-system": "TOL-03",
  moon: "TOL-04",
  ceres: "TOL-05",
  pallas: "TOL-05",
  vesta: "TOL-05",
  sun: "TOL-06",
};

/** TOL-10: Newton only, 14 bodies, 100 yr, max |dE/E0|. */
export const TOL_10_ENERGY_100Y = 1e-12;
/** TOL-11: idem, max |dL|/|L0|. */
export const TOL_11_ANGULAR_MOMENTUM_100Y = 1e-12;
/** TOL-12: idem, |dP| / sum |mu_i v_i|. */
export const TOL_12_LINEAR_MOMENTUM_100Y = 1e-14;
/** TOL-13: barycentre |R - R0 - V0 t|, metres. */
export const TOL_13_BARYCENTRE_M = 1;
/** TOL-14: Newton + 1PN, 100 yr, max |dE/E0| (bounded oscillation). */
export const TOL_14_ENERGY_1PN_100Y = 1e-8;
/** TOL-15: Newton only, 10 yr, max |dE/E0| and max |dL|/|L0| (CA-13). */
export const TOL_15_CONSERVATION_10Y = 1e-13;
/** TOL-16: Kepler e = 0, 1000 periods, |dr|/a (CA-10). */
export const TOL_16_KEPLER_CIRCULAR = 1e-10;
/** TOL-17: Kepler e = 0.9, 1000 periods or intermediate time, |dr|/a (CA-11). */
export const TOL_17_KEPLER_ECCENTRIC = 1e-8;
/** TOL-18: reversibility e = 0.9, 10 periods there and back, |dr|/a (CA-12). */
export const TOL_18_REVERSIBILITY = 1e-10;
/** TOL-35: D4, separate propagation (B/C) vs global IAS15 (A), no close encounter, position, metres, at +100 yr. */
export const TOL_35_D4_NO_ENCOUNTER_M = 1000;
/** TOL-35b: D4 with close encounter, 1 yr after periapsis: 1e-6 x periapsis distance + 1 km. */
export function tol35bM(periapsisDistanceM: number): number {
  return 1e-6 * periapsisDistanceM + 1000;
}

/** CA-16 alert band (spec 001 5.2, arbitration Q2: non-blocking), steps per Julian year. */
export const CA16_STEPS_PER_YEAR_BAND = { min: 229, max: 358 } as const;

/**
 * TOL-37: dense output of a test particle (decoupled scheme, D21) against analytic Kepler: Sun fixed,
 * a = 2.5 au, e = 0.2, eps = 1e-9, 100 yr; max |r_dense - r_kepler| over 4000 instants of the last orbit, metres (CA-18).
 */
export const TOL_37_DENSE_OUTPUT_M = 1;
