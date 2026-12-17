---
name: project-orientation-d136
description: 2026-12-15 body orientation model (lot 3g, TOL-80) - pck00011 full terms vs Horizons, Earth 0.0855 deg, Horizons not independent for IAU_* bodies, Vesta two longitude systems, all solid maps centred 0 E
metadata:
  type: project
---

D136 (owner, 2026-12-15): product published identity orientation; model written in docs/physics/orientation-corps.md, script
tools/physics-lab/orientation_vs_horizons.py, TOL-80.

- pck00011 text: IAU 2015 report has NO Earth/Moon elements; kernel keeps 2009 values. Pallas HAS elements (BODY2000002).
- Horizons q14/q32 for IAU_* bodies use the SAME elements: proves code/convention, not the elements. Independent: Earth ITRF93
  (W +0.0855 deg in 2026, TDB-UT1 drift; ERA(UTC) gives 0.002), Moon MOON_ME (0.003 deg), maps vs USGS gazetteer.
- Giants' constant longitude residue = W_rate * R/c (Horizons dates light from the surface, not the centre).
- Horizons Ceres/Vesta: other undocumented model, linear drift up to 1.4 / 4.4 deg in 2076. Not used as test cases.
- Uranus obliquity from IAU north pole is 82.23 (97.77 right-hand pole); same trap for Venus.
- Vesta: map, gazetteer and W0 285.39 all use Claudia = 146 E; the other system (Claudia 356 E, W0 75.39) is 150 deg off.
- Sub-planet longitudes are not 0: bias 1 to 3 deg is in the IAU system itself (Horizons agrees).

**Why:** CA-128 before E1.2 recette.
**How to apply:** one pole for render and zonal (IauPole); evaluate at geometric t, at t - tau only to compare with Horizons or photos.
Related: [[project-e12-2b-review]], [[project-e12-1b-j2-review]].
