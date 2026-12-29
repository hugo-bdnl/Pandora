---
name: e22a-unbound-intrusion
description: 2026-12-29 Intrusion rule for a planet unbound from its star (lunes § 6.0), 3Q/d^4 threshold a_lim 1e-11, reproduced SN seed 1 dates, H1-H10
metadata:
  type: project
---

`lunes-et-aplatissement.md` § 6.0: HillExit unchanged everywhere (star tide radius stays true when the star leaves). Intrusion, free planet: old test AND `d^4 a_lim mu_S < 3Q max(mu_S, mu_j)` (or d < 10 r_max, or 1e10 m). No star: new test alone.

- Free criterion is a subset of the bound one, so crossing E = 0 never dissolves, and energy is only computed after an old hit: bound runs stay bit-identical.
- A plain RK5(4) in stdlib Python on `data/` states, Sun 15 Msun for 1 h then kick seed 1 (250.85 km/s), reproduces the four false intrusions exactly. Nearest real pass: Mars-Saturn 1.44 au.
- Corrected in passing: error at Jupiter's R_H is 1.5e-11 m/s2, ~50 m a month (doc said 4e-11, 0.1 m). Hamilton & Burns 1991 (abstract only): prograde ~0.5, retrograde nearly twice, not 0.7.
- Open: a still-bound planet on a very eccentric orbit keeps the old defect (bit-identity constraint).

**Why:** R_H grows without end when the star is kicked away; moon systems were dissolved, 120 yr cost 445 s.
**How to apply:** judge an intruder by model error, a moon by tide. See [[e22a-supernova-review]], [[e22a-hosts-pair-moons]].
