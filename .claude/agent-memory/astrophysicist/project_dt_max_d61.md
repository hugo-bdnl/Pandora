---
name: dt-max-d61
description: 2026-11-10 dt_max rule D61 written in evenements-corps-massifs.md § 6.3 - pericentre factor + bound-pair quadrupole term, xi0 = 10 m calibration window, phase-sweep numbers, T16 exact table
metadata:
  type: project
---

D61 rule (owner 2026-11-05) written 2026-11-10 in docs/physics/evenements-corps-massifs.md § 6.3, T16 values in § 10.1. Awaiting physics-dev implementation in crates/sim/src/testmass/dt_max.rs.

- Primary term unchanged + F(e) = min(1, (max(0,1-e)/(1-0.2056))^1.5). e_M = 0.20563593 VERIFIED (JPL approx_pos Table 1, Standish & Williams 1992).
- Pair term (i<k, neither primary, bound): xi = mu_i mu_k/mu^2 * a * (a/au)^4, D = P/2.7 * F(e) * (xi0/xi)^(1/8.5), no cap, no threshold; also applies without primary.
- xi0 = 10 m. Admissible window 3.9-43 m (Earth-Moon nominal must stay 32 j: D = 35.7-36.3 j; Moon x81 must stay 4 j: 8 j gives 109 m).
- Worst in domain: 5.1 m (Moon x30, 16 j). Sun cases <= 0.69 m. Moon x1000 (e 0.92) gets 1/8 j though 1 j suffices (5.3 m): F over-conservative for pairs at e > 0.9.
- When rule < 1 j, TOL-53 reference must be <= rule/4 (tolerances.md wording changed, threshold unchanged) - flagged as open question.
- Sun x10 with new rule: 1/4 j, 37 m on 2 phases (marginal, kept out of domain).
- Probe: 022169e4 scratch copy of 2aee654 (crates identical to HEAD at the time), zz9 kept in session 211ac61a scratchpad; ~1.5 min per 8-phase dt sweep, Moon x1000 at 1/32 j ~10 min.

**Why:** last physics blocker of the P5b commit; physics-dev implements it verbatim.
**How to apply:** when reviewing the dt_max implementation, check against § 10.1 tables; any new heavy-pair or eccentric scenario must be swept over the driver's phase (Mercury 11 j steps, Moon 3.415 j). See [[p5b-code-review]], [[p5b-massive-events]].
