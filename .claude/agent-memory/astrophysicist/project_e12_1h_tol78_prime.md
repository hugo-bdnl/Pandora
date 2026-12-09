---
name: e12-1h-tol78-prime
description: 2026-12-09 lot 1h (Earth/Mars/Mercury ellipsoid): TOL-78 (a′) ≤ 3 cm added; floor = absolute epoch rounding + test next_down, not SURFACE
metadata:
  type: project
---

Decision 2026-12-09 (lot 1h d'E1.2, `6cec40c`): TOL-78 (a) `|F−1| ≤ 1e-9` kept for giants; new **(a′) ≤ 3 cm** signed distance (state one ulp before t_c) for Mercury, Earth, Mars. Domain v ≤ 60 km/s, t_c < 2^31 s (2068). SURFACE (ε = 4e-10) unchanged.

**Why:** bisection runs on t_rel (ulp ~1e-10 s), merge state depth ≤ max(ε(R+R_p), v·1e-8 s) → |F−1| ≤ 8.0e-10 on all three (ε constraint 4.99/4.98/5.00e-10 holds; physics-dev's "SURFACE fails" was a factor-2 mix-up, they compared 2ε(R+R_p) to c/2·1e-9). The floor is t_c = fl(origin + t_rel) absolute (±ulp/2) plus the test reading at t_c.next_down (+1 ulp outward): gap ∈ [v ulp/2 − εR, 1.5 v ulp] = ≤ 10.7 mm at 60 km/s before 2^30 s, 21.5 mm before 2^31. Measured 3.9–8.9 mm, TOL-24 ≤ 0.106 s. Giants with this corrected bound: Saturn 7.25e-10, Jupiter 7.30e-10 (<2^30), Saturn 7.9e-10 (<2^31), 1.58e-9 beyond (replaces 1.05e-9).
Rejected: per-target SURFACE (floor is not ε), lower speed (passes at v_esc but hides worst case).

**How to apply:** any new small oblate target → TOL-78 (a′), not (a). Script `tools/physics-lab/e12_1h_tol78_floor.py`. Requested test change: cite TOL-78 (a′) 0.03 m. Related [[e12-1f-review]], [[e12-1f-pass5-roche-cut]].
