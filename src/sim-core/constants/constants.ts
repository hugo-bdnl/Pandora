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
