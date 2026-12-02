---
name: e12-1e-review
description: 2026-12-02 lot 1e review — light-time tau0+2 applications reproduced on Horizons (Mercury from URANUS), Galilean shifts phase-dependent, Moon ~37 km, intrusion t_e gap, zonal mu_P frozen after planet GM edit
metadata:
  type: project
---
Lot 1e E1.2 review (commit e0af9ca on feat/e1.2-1e, docs only).

- Light time (TOL-71): tau0 = |x-r(t)|/c is the starting guess, then 2 applications; error <= (v/c)^3 tau. Reproduced with Horizons
  (TLIST JD 2461071.5 TDB = T0+30 d, uniform motion over tau): worst pair Mercury seen from **Uranus** (not Neptune as the
  code comment says) 2.281e-4 s (1 app) / 3.497e-8 s (2 apps) = exact match with the product's numbers.
- Negative control = |v_bary| tau, phase dependent: Io 9.74, Europa 61.4, Ganymede 75.3, Callisto 92.3 km (Horizons) vs
  product 9.8/61/75/92. At shadow transit the moon is near the LOW bound (Europa ~2 km, can go < 1 km). Moon seen from Earth
  ~37 km (old doc said 1.3 km: forgot Earth's orbital speed = annual aberration).
- Hierarchy at t_e: code checks only edited systems; ADR-0029 §4 says all systems after any massive event. Intrusion by a
  created body is found one subsystem step late (Io impactor at 1e4 km: impact speed 10.00 vs 10.26 km/s). Fix requested.
- Member edit physics OK, but subsystem/P-B keep def mu_planet_alone after a planet GM edit while the global ZonalBody uses
  gm - folded: zonal jumps by delta/mu at dissolution. Fix requested. Rounding claim 1/2 ulp is really ~1 ulp.

**Why:** these are the open items physics-dev must close before lot 1e merges.
**How to apply:** on re-review, check nbody_massive.rs check call covers all live systems and model mu_alone = gm[0]-folded.
Related: [[e12-1d-mars-tol01]], [[p6-answers-a1-a5]].
