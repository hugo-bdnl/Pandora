---
name: e12-1c-tol79
description: 2026-11-28 lot 1c E1.2 - TOL-79 measured and tightened to 1e-13/1e-13/1e-2 m; TOL-63 production numbers, Io pole hypothesis, Miranda degraded
metadata:
  type: project
---

TOL-79 (CA-115) measured at lot 1c (commit f18492f): isolated 100 yr worst |dE/E0| 1.44e-14 (Jupiter, 787 752 steps, matches sqrt(N)
prediction 2e-14), |dLk|/|L0| worst 5.71e-15 (Pluto); forced 10 yr |sum mu rho|/mu_S worst 5.76e-4 m (Jupiter, ~5 sqrt(N) ulp, partly
systematic; others ~1-1.5 sqrt(N)). Tightened by me (orchestrator delegated) to 1e-13, 1e-13, 1e-2 m.
**Why:** isolated test independent of global/events; forced invariant is member rounding, independent of forcing amplitude; 1e-13 =
the N-worst bound, so a failure means a systematic defect.
**How to apply:** lot 1d must log Jupiter max at 1/3/10 yr (sqrt(t) vs t); forced threshold holds between rebuilds only
(rebuild restarts at TOL-60(b)). Test asserts in crates/sim/tests/e12_1c_scene.rs need the new values.

TOL-63 production: Io 1.43/12.75 (B0 6.70/13.46), Europe 0.68/11.29; hypothesis Jupiter pole nut-prec terms (~3" -> ~5 km at 1 yr
via nodal precession about wrong axis), not ablated. Miranda degraded 0.90/12.07 -> 1.42/17.07, unexplained (Uranus pole has no
periodic term; Uranus 1PN ~0.5 km/10 yr). Oberon 5.83/59.09 identical to B0: not scheme/pole, Puck test still pending. See [[b0-official-docs]].
