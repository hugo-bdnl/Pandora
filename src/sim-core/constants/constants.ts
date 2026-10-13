/**
 * Sourced constants of the simulation core (ENF-12: one source per constant).
 *
 * Single module for constants. Authority: docs/physics/constantes.md (consulted 2026-10-11).
 * Units are SI and are part of every name. Dynamics use GM, never G x M.
 * Only the constants needed so far are present; add the rest (body table) here, with sources.
 */

/** Speed of light in vacuum, m/s. Exact. CODATA; equals CLIGHT of DE440 (299 792.458 km/s). */
export const SPEED_OF_LIGHT_M_PER_S = 299_792_458;

/** Astronomical unit, m. Exact. IAU 2012 Resolution B2; equals AU of DE440. */
export const AU_M = 149_597_870_700;

/** Day, s. Exact. JPL SSD Astrodynamic Parameters. */
export const DAY_S = 86_400;

/** Julian year (365.25 d), s. Exact. JPL SSD Astrodynamic Parameters. */
export const JULIAN_YEAR_S = 365.25 * DAY_S;

/**
 * GM of the Sun, m^3/s^2: 1.327 124 400 412 794 19e20.
 * Source: DE440 header (GMS), Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414;
 * converted with GM_SI = GM_header x (AU_km x 1000)^3 / 86400^2 (constantes.md).
 * NOT the Horizons object-10 header value (132 712 440 041.939 38 km^3/s^2).
 */
export const GM_SUN_M3_PER_S2 = 1.32712440041279419e20;

/** PPN parameters beta, gamma. General relativity. BETA, GAMMA of DE440 (constantes.md). */
export const PPN_BETA = 1;
export const PPN_GAMMA = 1;

/**
 * Coefficients of the 1PN Schwarzschild term (modele-dynamique.md, IERS TN36 eq. 10.12), derived from
 * beta and gamma: da = mu/(c^2 r^3) [ (A mu/r - B v^2) r + C (r.v) v ].
 * With beta = gamma = 1: A = 2(beta+gamma) = 4, B = gamma = 1, C = 2(1+gamma) = 4.
 */
export const PN_COEFF_MU_OVER_R = 2 * (PPN_BETA + PPN_GAMMA);
export const PN_COEFF_V2 = PPN_GAMMA;
export const PN_COEFF_RDOTV = 2 * (1 + PPN_GAMMA);

/** Newtonian constant of gravitation, m^3 kg^-1 s^-2. CODATA 2022 (NIST), 6.674 30e-11, u = 0.000 15e-11. Used ONLY to turn a user-entered mass into GM (never in the dynamics). */
export const G_M3_PER_KG_S2 = 6.6743e-11;

/**
 * Obliquity of the ecliptic at J2000, IAU 1976 value, arcsec: 84381.448. It is the J2000 ecliptic that
 * Horizons uses for its "IAU76/J2000 heliocentric ecliptic" elements. Rotates ecliptic -> ICRF in
 * synthetic orbit generation (the ICRF/J2000 frame-bias of ~0.02 arcsec is ignored there).
 */
export const OBLIQUITY_J2000_ARCSEC = 84381.448;

/** Arcseconds to radians. */
export const ARCSEC_TO_RAD = Math.PI / (180 * 3600);

/** JD of the J2000 epoch (2000-01-01 12:00 TDB), days. Definition. */
export const J2000_JD_TDB = 2451545.0;

/**
 * The 14 bodies of scene R1 (EF-02): Horizons command, DE440 header names of the GM, mean radius.
 * Authority: docs/physics/constantes.md (consulted 2026-10-11). `gmReference` is the table value of
 * constantes.md (m^3/s^2) with its number of significant digits, used by the extraction script to check
 * the GM read from `header.440` (the header value, with all float64 digits, is what the scenes store).
 *
 * Radii: mean radii of [PHYS] (JPL SSD Planetary Physical Parameters, Archinal et al. 2018), [SATS]
 * (Moon), [SBDB] / [B3] (Sun: IAU 2015 B3 nominal solar radius) as listed in constantes.md; giant
 * planets at the 1 bar level; Pluto alone (not the system); Mars, Jupiter ... are system barycentres
 * for the state and GM (constantes.md, "Choix barycentre ou corps").
 */
export interface R1BodyDefinition {
  readonly id: string;
  readonly name: string;
  /** Horizons `COMMAND` value. */
  readonly horizonsCommand: string;
  /** Source of the GM in `header.440` (names of GROUP 1040/1041), see `src/sim-core/ephemeris/horizons.ts`. */
  readonly gmSource: "GMS" | "GM1" | "GM2" | "EARTH" | "MOON" | "GM4" | "GM5" | "GM6" | "GM7" | "GM8" | "GM9" | "MA0001" | "MA0002" | "MA0004";
  /** constantes.md table value, m^3/s^2. */
  readonly gmReferenceM3PerS2: number;
  /** Significant digits given in the table (precision of the reference). */
  readonly gmReferenceDigits: number;
  /** Mean radius, m. */
  readonly radiusM: number;
  /** Source of the radius (constantes.md reference tags). */
  readonly radiusSource: string;
}

export const R1_BODIES: readonly R1BodyDefinition[] = [
  { id: "sun", name: "Sun", horizonsCommand: "10", gmSource: "GMS", gmReferenceM3PerS2: 1.32712440041279419e20, gmReferenceDigits: 18, radiusM: 695_700_000, radiusSource: "IAU 2015 B3 nominal solar radius [B3]" },
  { id: "mercury", name: "Mercury", horizonsCommand: "199", gmSource: "GM1", gmReferenceM3PerS2: 2.2031868551e13, gmReferenceDigits: 11, radiusM: 2_439_400, radiusSource: "[PHYS] Archinal et al. 2018" },
  { id: "venus", name: "Venus", horizonsCommand: "299", gmSource: "GM2", gmReferenceM3PerS2: 3.24858592e14, gmReferenceDigits: 9, radiusM: 6_051_800, radiusSource: "[PHYS] Archinal et al. 2018" },
  { id: "earth", name: "Earth", horizonsCommand: "399", gmSource: "EARTH", gmReferenceM3PerS2: 3.98600435507e14, gmReferenceDigits: 12, radiusM: 6_371_008.4, radiusSource: "[PHYS] Archinal et al. 2018" },
  { id: "moon", name: "Moon", horizonsCommand: "301", gmSource: "MOON", gmReferenceM3PerS2: 4.902800118e12, gmReferenceDigits: 10, radiusM: 1_737_400, radiusSource: "[SATS] JPL SSD planetary satellite physical parameters" },
  { id: "mars", name: "Mars (system barycentre)", horizonsCommand: "4", gmSource: "GM4", gmReferenceM3PerS2: 4.28283758160e13, gmReferenceDigits: 11, radiusM: 3_389_500, radiusSource: "[PHYS] Archinal et al. 2018" },
  { id: "jupiter", name: "Jupiter (system barycentre)", horizonsCommand: "5", gmSource: "GM5", gmReferenceM3PerS2: 1.267127641e17, gmReferenceDigits: 10, radiusM: 69_911_000, radiusSource: "[PHYS] 1 bar level" },
  { id: "saturn", name: "Saturn (system barycentre)", horizonsCommand: "6", gmSource: "GM6", gmReferenceM3PerS2: 3.79405848418e16, gmReferenceDigits: 12, radiusM: 58_232_000, radiusSource: "[PHYS] 1 bar level" },
  { id: "uranus", name: "Uranus (system barycentre)", horizonsCommand: "7", gmSource: "GM7", gmReferenceM3PerS2: 5.7945564e15, gmReferenceDigits: 8, radiusM: 25_362_000, radiusSource: "[PHYS] 1 bar level" },
  { id: "neptune", name: "Neptune (system barycentre)", horizonsCommand: "8", gmSource: "GM8", gmReferenceM3PerS2: 6.83652710058e15, gmReferenceDigits: 12, radiusM: 24_622_000, radiusSource: "[PHYS] 1 bar level" },
  { id: "pluto", name: "Pluto (system barycentre)", horizonsCommand: "9", gmSource: "GM9", gmReferenceM3PerS2: 9.755e11, gmReferenceDigits: 4, radiusM: 1_188_300, radiusSource: "[PHYS] Pluto alone" },
  { id: "ceres", name: "Ceres", horizonsCommand: "1;", gmSource: "MA0001", gmReferenceM3PerS2: 6.26288886444e10, gmReferenceDigits: 12, radiusM: 469_700, radiusSource: "[PHYS] Park et al. 2016" },
  { id: "pallas", name: "Pallas", horizonsCommand: "2;", gmSource: "MA0002", gmReferenceM3PerS2: 1.36658781460e10, gmReferenceDigits: 12, radiusM: 256_500, radiusSource: "[SBDB] diameter 513 km (Marsset et al. 2020)" },
  { id: "vesta", name: "Vesta", horizonsCommand: "4;", gmSource: "MA0004", gmReferenceM3PerS2: 1.72882328792e10, gmReferenceDigits: 12, radiusM: 261_385, radiusSource: "[SBDB] diameter 522.77 km (Park et al. 2025)" },
];

// ---------------------------------------------------------------------------------------------
// Test-particle block scheme (D21, ADR-0009). Authority: docs/physics/masses-tests-pas-decouples.md.
// These are numerical-scheme parameters measured by the astrophysicist, not physical constants.
// ---------------------------------------------------------------------------------------------

/**
 * `dt_max` = length H of a block (window) = step of level 0, s: 32 d = 2 764 800 s = 675 x 2^12 s, so every
 * k dt_max / 2^l is exact in float64 (schema 2.3). Imposed by the forcing of Mercury (period 88 d, ratio 2.75;
 * schema 2.4, measured 5.3 m at +100 yr against the 1 km of TOL-35).
 */
export const PARTICLE_DT_MAX_S = 32 * DAY_S;

/** Deepest dyadic level: dt_31 = dt_max / 2^31 = 1.29 ms >= dt_min = 1 ms of EF-24 (schema 2.3). */
export const PARTICLE_LEVEL_MAX = 31;

/** A step shorter than this is skipped to the next grid point, s (schema 2.3: 1 microsecond). */
export const PARTICLE_MIN_STEP_S = 1e-6;

/** Safety factor eta of the encounter limiter dt <= eta (|d| - R) / |v_rel| (schema 2.5). */
export const ENCOUNTER_ETA = 0.5;

/** Hill-radius multiple of the candidate shell margin m_j = 3 R_H,j + 0.01 au (schema 2.5; Hill formula: classical, source not re-read). */
export const ENCOUNTER_HILL_MULTIPLE = 3;

/** Additive part of the candidate shell margin, m: 0.01 au (schema 2.5). */
export const ENCOUNTER_MARGIN_M = 0.01 * AU_M;
