---
name: a1-sources-e11
description: 2026-10-20 lot A1 spec 003 — verified sky/Sun/test-particle data facts (Gaia counts, Hipparcos complement, R0, M_V, epoch policy K5 measurements, Blue Marble)
metadata:
  type: project
---

Lot A1 (spec 003, E1.1) written 2026-10-20 in docs/physics: constantes.md (Soleil dans la Galaxie, Magnitudes du Soleil),
catalogue-etoiles.md, masses-tests-donnees.md, TOL-38/39, dt_max in resume state (modele-dynamique.md, for ADR-0015).

Verified facts (queries 2026-10-20):
- Gaia DR3 G<=10: 482 106 stars (G<=9 177 426; G<=11 1 247 240); brightest G = 1.73. None of the 20 brightest
  (Hipparcos V) has a reliable gaiadr3.hipparcos2_best_neighbour match; 59 Gaia G<3 sources lack a match -> merge
  must be positional (duplicates otherwise). Gaia and Hipparcos 1997 both CC BY-NC 3.0 IGO (ESA pages).
- R0 = 8275 +-9 +-33 pc (GRAVITY 2021 A&A 647 A59 eq 38); z_sun 20.8 +-0.3 pc (Bennett & Bovy 2019); Sgr A* ICRS
  from Reid & Brunthaler 2004 Table 1 note. M_V,sun 4.81 (Willmer 2018 Table 3); M_G 4.67 (Casagrande & VandenBerg 2018, DR2 bands).
- CA-62(c) is NOT flawed (my 2026-10-20 claim was wrong, caught by adverse review): Sirius beats the Sun at 1e5 au only
  if angle < 37.8 deg, then Sun-Sirius separation >= 134.7 deg, never in one 60 deg field. Check field-of-view geometry
  before calling a criterion false. m_Sirius distance correction still needed for (b).
- Close encounters: propagation crossing Apophis 2029 flyby gives 794 km vs 0.44 km from a same-side epoch -> epoch
  policy needs encounter windows (cad.api < 0.05 au: 3737 enc / 1433 numbered asteroids 1976-2077) + build closure check
  (TOL-40 3 km/365 d, measured 0.71). Bennu excluded (only non-JPL# mission target). Disk-plane tilt is 0.098 deg, not 0.19.
- K5 experiment (REBOUND 14 bodies + 1PN vs Horizons, 31 objects): non-NG asteroids <= 0.213 km after 183 d (TOL-38 1 km), Yarkovsky NG <= 1.9 km;
  comets up to 1390 km (67P 1976 perihelion) at 183 d, <= 9 km at 16 d. Bennu Horizons source ORX_merged_DE424 -> 776 km in 2026.
- Blue Marble NG 21600x10800 (2 km/px) and 8 tiles 21600^2 (500 m) exist on assets.science.nasa.gov; NASA media not
  copyrighted in US, credit "NASA Earth Observatory" + Stockli et al. 2005.

**Why:** review lesson: samples must include close encounters for PHA lists. P2/R3 implement from these; owner decisions pending (epoch option B, comets, CA-62(c) camera placement).
**How to apply:** if Gaia/Hipparcos merge or TOL-38/39 revisited, rerun scratch scripts (not in repo; recreate in
tools/physics-lab/). Tooling: pymupdf/rebound installable with pip --target into scratchpad; REBOUND 5 uses sim.integrator.epsilon.
See [[physics-reference-r1]], [[reference-ephemeris-sources]].
