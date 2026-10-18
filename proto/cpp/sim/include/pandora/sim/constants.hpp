// Constantes du coeur de simulation (module unique, ENF-12 : une source par constante). Autorite :
// docs/physics/constantes.md (consulte le 2026-10-11). SI, unite dans chaque nom. La dynamique
// utilise GM, jamais G x M. Valeurs identiques au TS de reference
// (src/sim-core/constants/constants.ts, branche feat/perf-prototype).
#pragma once

namespace pandora::sim {

// Vitesse de la lumiere dans le vide, m/s. Exacte. CODATA ; egale a CLIGHT de DE440 (299 792,458
// km/s).
inline constexpr double kSpeedOfLightMPerS = 299792458.0;

// Unite astronomique, m. Exacte. IAU 2012, resolution B2 ; egale a AU de DE440.
inline constexpr double kAuM = 149597870700.0;

// Jour, s. Exact. JPL SSD, Astrodynamic Parameters.
inline constexpr double kDayS = 86400.0;

// Annee julienne (365,25 j), s. Exacte. JPL SSD, Astrodynamic Parameters.
inline constexpr double kJulianYearS = 365.25 * kDayS;

// GM du Soleil, m^3/s^2 : 1,327 124 400 412 794 7e20 (double le plus proche de la conversion de
// l'en-tete DE440 portee par les scenes r1 et bench, egal a leur champ gmM3PerS2 ; le TS de
// reference ecrit 1,327 124 400 412 794 19e20, 3 ulp plus bas que cette valeur). Source : en-tete
// DE440 (GMS), Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414, converti par GM_SI =
// GM_en-tete x (AU_km x 1000)^3 / 86400^2 (constantes.md). Ce n'est PAS la valeur de l'en-tete
// Horizons de l'objet 10 (132 712 440 041,939 38 km^3/s^2).
inline constexpr double kGmSunM3PerS2 = 1.3271244004127947e20;

// Parametres PPN beta, gamma : relativite generale ; BETA, GAMMA de DE440 (constantes.md).
inline constexpr double kPpnBeta = 1.0;
inline constexpr double kPpnGamma = 1.0;

// Coefficients du terme 1PN de Schwarzschild (modele-dynamique.md, IERS TN36 eq. 10.12) derives de
// beta, gamma : da = mu / (c^2 r^3) [ (A mu / r - B v^2) r + C (r.v) v ] ; avec beta = gamma = 1 :
// A = 4, B = 1, C = 4.
inline constexpr double kPnCoeffMuOverR = 2.0 * (kPpnBeta + kPpnGamma);
inline constexpr double kPnCoeffV2 = kPpnGamma;
inline constexpr double kPnCoeffRdotV = 2.0 * (1.0 + kPpnGamma);

// Pi (valeur mathematique arrondie au double le plus proche), utilise par les tests et les periodes
// de Kepler.
inline constexpr double kPi = 3.14159265358979323846;

}  // namespace pandora::sim
