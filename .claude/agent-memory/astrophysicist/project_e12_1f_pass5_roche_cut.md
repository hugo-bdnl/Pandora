---
name: e12-1f-pass5-roche-cut
description: 2026-12-03 lot 1f pass 5 docs (50f6264) — Roche entry dated on cut polynomial accepted (6.9 us = 0.07 m, v_r 10.4 km/s), R-2 b members, massive limiter equatorial, TOL-78(a) 3.49e-10 pole
metadata:
  type: project
---

Pass 5 of E1.2 lot 1f documented in docs/physics (commit 50f6264, 2026-12-03).

- Cut step at pending contact is NOT redone: resolution re-cuts at t_c; Roche entries harvested on the cut polynomial (283e312). Contacts still natural-step only.
- Measured (e12_1f_roche_cover): cover offsets 400-3200 s -> 0 diff; cut offsets 2-340 s -> worst 6.9 us. Titan v_r at a_fluide ~10.4 km/s (two-body calc) -> 0.07 m on d = order of root stop band (-0.075 m), TOL-37 1 m = 96 us. Accepted.
- Test tolerance TOL_S = 1 s in that test is 1e4 looser than TOL-37 implies, not a TOL id (flagged to orchestrator).
- R-2 b members (fb852f4): Io GM x8 a_fluide 10 977 577 -> 21 955 154 m (my recompute 1.098e7 OK). Barycentre of live system never a global body for entries. Same-instant member removal after virtual arm: unhandled.
- Massive limiter equatorial (8db41cc): e12_1f_massive_ellipsoid |F-1| pole 1.55e-11 -> 3.49e-10, equator 4.05e-10 -> 1.88e-10; SURFACE bound ~8.6e-10 pole. Not the 1 mm meteor 3.25e-10.

**Why:** reviewer/architect confuse massive-asteroid vs 1 mm meteor TOL-78 numbers.
**How to apply:** cite test file name with each TOL-78(a) figure. Related: [[e12-1f-pass4-cover]], [[e12-1f-review]].
