---
name: ca26-closure-arbitrage
description: 2026-11-04 CA-26 closure on full/ - SB441-N16 true list (no 324, has 7), 13 missing perturbers explain 97%, production max 64 km, TOL-39 ignores DT, massive drift, back-leg bias, A costs -36% throughput, owner decision pending
metadata:
  type: project
---

CA-26 arbitration written in docs/physics/arbitrage-ca26-fermeture.md (2026-11-04, commit 8e6481c). **Owner decision pending**: recommended R + E + D now, option A (27 bodies) decided at CA-80. tolerances.md untouched.

Verified facts:
- SB441-N16 = 1,2,3,4,7,10,15,16,31,52,65,87,88,107,511,704 (IOM 392R-21-005 Farnocchia 2021 + SPK ids read from sb441-n16.bsp; centre = Sun, not SSB). 324 Bamberga is NOT in it. GM from table 1 in au3/d2.
- 14 -> 27 bodies: 2863 -> 88 exceedances, belt max 151 -> 1.24 km. 5433 = 7 Iris 0.00284 au 2066-04-12.
- Cumulative: +16-d massive re-anchor -> 54 (8 objects); + TOL-39 with DT -> 12 (7 objects, Horizons back-leg round trip, reproduced 244P 8.80, 345P 5.29, 360P 3.37, 321P 1.87 km). Then TOL-40 2.42 km: 3 km threshold is valid against the full model.
- 7P: DT=+149.75 d; acceleration follows g(r(t-DT)); TOL-39 ignores it. 29 comets have DT != 0.
- Backward-only residual on NEOs = massive drift (Moon 13.5 km/yr) in long lever arm, not numerics (dt_max 2 d, eta 0.1 identical to 1e-6 km).
- Production, worst dt, no NG: median 0.017, p99 0.35, p99.9 1.53, max 64.1 km (2005, 2064-01-01, Horizons direct). 0.196 % over 1 km. Comets by outgassing up to ~14 000 km (205P-B), so section 3.5 "9 km" was sample-only.
- Cost 27 bodies, 10^4 TM, ref machine, physics only: k=6 2.15 -> 1.37 yr/s; steps and massive step count unchanged; ns/eval 250 -> 399. TOL-10..13 pass, determinism pass. Ceres 574 -> 47 km at +100 yr.
- 150 objects re-resolved since extraction (all 2026-10-28 batch); composition gap = 19 exclusions, conforming.
- Bulk check: sbdb_query.api fields orbit_id, soln_date; format "JPL 1063" vs index "JPL#1063". Horizons can lag SBDB.

**Why:** a test list written from memory hid the cause of 5433 (Iris missing): check the SPK, not a recollection.
**How to apply:** when CA-26 resumes, check which option was chosen before citing TOL-38/40. Causal replay beats distance correlation. See [[p4b-doc-review]], [[p2-data-review]], [[p3-testmass-review]].
