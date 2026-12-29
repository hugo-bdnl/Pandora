---
name: e22a-visitors-review
description: 2026-12-29 A5a visitors physics review - no blocker; 1I passage in doc was 2 s off (two-body extrapolation without a_NG), TOL-94 sensitivity, analytic-level hyperbola errors
metadata:
  type: project
---

- 1I passage: JD TDB 2458005.99458486, 38 304 585.909 km (Horizons, r.v = 0 within 60 s). My lab script `e22_visitors.py` extrapolated 2 500 s from an hourly state with two bodies only: +2.0 s, -0.27 km. **Lesson:** never extrapolate a passage without a_NG; near 0.26 au it is 9e-5 m/s2.
- TOL-94 bites: A1 off by 1e-4 fails for 1I; A2 or A3 sign flipped gives > 9e4 km at +10 yr; no 1PN fails for 1I and 3I, NOT for 2I (19 / 170 km).
- SBDB and Horizons still served solutions 16, 54, 55 on 2026-12-29; data file bit-equal.
- Hyperbola around the Sun (analytic level, no a_NG) vs Horizons: ~1e5 km at 1 yr, 4-5e6 km at 10 yr far from the passage (Sun reflex); 3I from 2026-01-01 1.8e6 / 1.9e7 km (Jupiter, March 2026); worst 7e7 km (1I crossing perihelion). Read-back jump: law `eps r (r/b + v^2/vinf^2)`, worst x2.41 over 181 869 draws; 3I near 1976 reaches 1.53 m (0.67 m was only the 330-state sample).

**Why:** A5a acceptance; analytic level planned for visitors.
**How to apply:** the displayed `delta = s*t` is smaller than the analytic error: do not show it at that level. Written 2026-12-29: open orbits in `modele-dynamique.md`, TOL-106 (10 x the law; 5 m for the three visitors), moons and system barycentres still refused; e22_visitors.py fixed. See [[e22a-events-model]], [[e22a-open-points]].
