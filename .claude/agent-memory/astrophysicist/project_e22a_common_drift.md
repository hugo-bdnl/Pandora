---
name: e22a-common-drift
description: 2026-12-28 TOL-97 (b) common barycentre drift proven = minus momentum of DE441 bodies missing from the engine (SB441-N373 vectors), year -24 bound 1.4
metadata:
  type: project
---

`measurements/e22a-avance/derive_commune.py`: D(t) = sum over missing bodies GM [r(t) - r(0) - v(0) t] / M, no fitted parameter.
Matches the measured vector to < 0.001 km/yr (1976, 2026) and 0.008 km/yr (year -24, 0.7 %, unexplained, already in the start state).

- Eris dominates (0.60 km/yr in 1976 at 97.6 au, 1.27 in year -24 at 49.2 au). Missing Ceres/Pallas/Vesta LOWERS the -24 drift.
- TOL-97 (b): 0.8 km/yr for product starts (1976, 2026), 1.4 for the -24 bench = 1.345 predicted + 0.032 KBO ring bound.
- Source: ssd.jpl.nasa.gov/ftp/eph/small_bodies/asteroids_de441/ sb441-n373.bsp (14 GB, HTTP Range reads work, years -7999..9000,
  Sun-centred, 343 asteroids + 30 KBOs); GMs in the IOM 392R-21-005 PDF there; ring masses MA8201..MA8236 in header.441.
- Horizons small bodies stop at 1599..2500: use this SPK for older or later asteroid/KBO states (it does have Ceres in year -24).

**Why:** the drift looked like a possible engine defect in the A1.6 acceptance.
**How to apply:** a new start date needs its own predicted bound. See [[e22-long-horizon]].
