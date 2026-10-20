---
name: native-ports-review
description: 2026-10-16 review of Rust/C++ IAS15+1PN native ports (spec 002); TOL-19 method floor ~1e-5, sensitivity, measured numbers
metadata:
  type: project
---

Review 2026-10-16, branch feat/proto-departage (rs da1ca24, cpp f31a3e9). Both physically valid; 1PN kernels identical
to modele-dynamique.md (IERS 10.12, heliocentric r,v, reaction on massive bodies). No blocking defect.

- TOL-19 both: 42.9812"/cy vs 42.9809, rel 6.475e-6 (identical). Plain LSQ on LRL angle has a **method floor ~1e-5**
  from periodic leakage, depends on mu used in LRL: independent DOP853 gave +8.4e-6 (mu_sun) / -2.1e-6 (mu_sun+mu_merc);
  fit with harmonics of true anomaly -> ~2e-6. So never tighten TOL-19 below ~1e-4.
- Sensitivity: any unit error on 1PN coefficients (A=4,B=1,C=4) changes rate by >=17 %; TOL-19 1e-3 is ample.
  Gap: test does not detect barycentric-vs-heliocentric velocity mix-up (suggest a Galilean boost variant).
- C++ Kepler tests start at t=0 (Rust at T0=820497600 as in validation.md paired config): C++ TOL-16 1.87e-11,
  TOL-17 4.67e-9 (margin 2.1x) vs Rust 1.135e-11 / 4.0e-9. C++ conservation samples dense output, Rust exact states.
- Code constant GM_sun = 132712440041.279419 km3/s2 differs from exact header conversion (scene) by 3.8e-16 rel.
- Scripts: /tmp/astro-tol19/ (not in repo; recreate in tools/physics-lab/ if needed).

**Why:** orchestrator picks the native variant; physics parity is a gate. **How to apply:** if validation.md TOL-19 is
amended, check mu convention and method floor are stated. See [[physics-reference-r1]], [[ias15-kepler-review]].
