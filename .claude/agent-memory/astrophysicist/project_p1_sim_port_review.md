---
name: p1-sim-port-review
description: 2026-10-23 physics review of lot P1 (crates/sim port): accepted; primary-index-0 rules, TOL-16/17 ulp-sensitivity experiment, reproduced gate numbers
metadata:
  type: project
---

Review 2026-10-23, branch feat/e1.1-systeme-solaire (uncommitted). Physics accepted for commit, no blocking defect.

- Port is bit-identical to TS reference (r1 100 yr, bench 10 yr: 0 m, 101/101 D7 hashes) -> inherits all prototype validation.
- Reproduced: TOL-10 6.5e-16, 11 1.6e-16, 12 1.7e-16, 13 4.27e-6 m, 14 1.56e-9, 16 3.4e-12, 17 4.89e-9 (peri) / 7.9e-10 (apo),
  18 7.8e-13, 19 6.475e-6 (+ Galilean boost test 1.8e-8 now exists), Horizons +1 yr Moon 13.4 km, Ceres 0.20, others <= 0.19.
- All 14 scene GMs = DE440 header.440 conversion to <= 1 ulp (checked against downloaded header 2026-10-23). IAS15 coefficients
  re-derived independently (exact rationals, 130-digit Radau roots): all doubles identical.
- **Kepler 1000 P is roundoff-lottery**: GM_sun +-1/3 ulp x 6 orientations (30 runs): e=0 2.5e-13..3.2e-11, e=0.9 peri
  3.8e-10..6.2e-9 (TOL-17 margin 1.6 worst), apo stable 6.6-8.2e-10. Old 1.135e-11 / 4.0e-9 reproduced at -3 ulp.
  Written into validation.md (note TOL-16/17) with a decision rule. Script was a scratch cargo bin (not kept).
- Primary rule (index 0 in sim, world keeps star at 0, EF-20 deletion -> solar_1pn=false since GM guard can't detect it,
  test masses never in massive state because reaction sums mu_i/mu_0 over all bodies) written in modele-dynamique.md.

**Why:** later lots (P3 test masses, P6 merges, P7 world) must honour these rules. **How to apply:** check them when reviewing
P3/P6/P7; never treat a TOL-17 shift < 2e-8 after a reorder as a regression without the ulp experiment. See [[native-ports-review]].
