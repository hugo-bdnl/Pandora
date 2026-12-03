---
name: e12-1f-review
description: 2026-12-02 lot 1f review — Eberly ellipsoid distance OK, TOL-78(b) tightened 1 m -> 1e-6 m, SURFACE stop eps 4e-10 margin 1.17 (Saturn), CA-107 dt = Δt0 exactly, Io 1-yr condition, CA-113 internal contact open
metadata:
  type: project
---
Lot 1f E1.2 review, docs commit a0e087d on feat/e1.2-1f.

- Eberly point-ellipse (crates/sim/src/ellipsoid.rs) checked line by line; test reference (decimal, Lagrange t) recut by
  brute-force angle minimisation: 1.5e-8 m. Reference's Lagrange bisection would be WRONG inside the evolute on the equator
  (root t < -c²) — not in the 40 points, so harmless; Rust branch is correct.
- TOL-78(b) 1 m was inconsistent with (a): (a) at pole needs depth <= 1e-9 c/2 = 2.7 cm (Saturn). Tightened to 1e-6 m;
  test constant TOL_78_B_M must follow (asked physics-dev).
- CrossingTolerance::SURFACE: depth <= max(eps(R+Rp), v ulp(t)), |F-1| <= 2 depth/c; eps <= 1e-9 c/(2(R+Rp)) = 4.67e-10
  Saturn (worst) -> 4e-10 margin 1.17 by construction. ulp(t) fails past t > 2^31 s at v > 57 km/s (1.05e-9).
- CA-107: replayed the LCG -> worst Δt0 0.851 (Titan) / 0.315 s (Io) vs measured 0.853 / 0.316. CA-113 0.906 = 1e-3 c/v.
- Open: Io 1-yr series (#[ignore], once), CA-113 last clause (moon on oblate planet = internal contact) not delivered,
  massive-on-oblate aim refused (provisional), Earth/Mars still spheres (14.26 / 13.30 km at pole).
- Caller forbade writing outside docs/physics: brute-force script kept in session scratchpad only.

**Why:** these are the merge conditions for lot 1f.
**How to apply:** on re-review check TOL_78_B_M = 1e-6, the Io 1-yr numbers in modele-dynamique, CA-113 status in STATUS.
Related: [[e12-1e-review]], [[e12-1b-j2-review]].
