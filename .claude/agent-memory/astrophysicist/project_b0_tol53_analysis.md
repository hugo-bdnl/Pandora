---
name: b0-tol53-analysis
description: 2026-11-24 B0 dev results analysis - TOL-53 replay FAIL is aliasing of moon quadrupole inside R_PB (my D110/lunes 5.1 bound was wrong), option B inner dt, dissolution dt_max, B0-1 oracle is flat SSB
metadata:
  type: project
---

B0 (lot 0d, worktree feat/e1.2-0d) dev runs analysed 2026-11-24. Owner chose option B = **D118**; docs written same day in commit 938ba23 on feat/e1.2-0d (lunes § 5.1 dt_in formula, ev. § 6.3 cases 3/4, tolerances TOL-53/63/70b, B0-1 block oracle 9 271, T_aer before lot 4). dt_in values: Jupiter (Io) 4/2/1 d, Saturn (Titan) 16 at R_PB, 8 at 0.65-0.3 au (unverified: check at replay), Uranus limited by Ariel.

- **TOL-53 replay FAIL confirmed = aliasing**: test masses inside `R_PB` see members with global D61 dt (8-32 d); IAS15 PRS23
  error estimate is relative to |a| (solar), never sees ~1e-12 m/s2 moon quadrupole -> no refinement. Quadrature error ~ a_q*dt per
  step, NOT bounded by forced amplitude A(d) (1.5 cm at 0.65 au): **my own claim in lunes § 5.1 and ev. § 6.3 D110 justification
  was wrong** (D61 pair term at real distance already says Callisto 16 d at 1 au, Io 2 d at 0.65 au).
- Toy (scratchpad b0_alias.py / b0_rule.py, fixed-step Radau collocation, Jupiter 0.5 R_PB, 20 yr): bary 32 d 4.1 m (toy floor);
  members 32 d 177 m, 16 d 174, 8 d 4.8, 4 d 0.5. Option B (dt_in(d) = floor2 min_m P_m/2.7 (xi0/xi_m(d))^(1/8.5), xi_m = mu_m/mu_S a^5/d^4):
  Jupiter 4 d at 1-1.31 au, 2 d at 0.3-0.65, 1 d <= 0.1 au -> 4.7 m (= floor), steps x1.9 for that mass.
- Dissolution case: dt_max 0.25-4 d is correct (D61 primary term on Callisto's new heliocentric orbit, e up to 0.99 when kicked
  retrograde); "4 d expected" only the Io pair (D = 4.24 d).
- B0-1 oracle numbers (7411, 2491, 9275) are FLAT REBOUND SSB sims (whole SS + one system), not subsystems; block oracle with
  Miranda = 9 271 (not 7 402). Oberon 5.84 km vs oracle 0.4: Horizons data identical (1e-6 km), cause open (tide-sensitive).
- Case 3 IS in spec (ev. § 6.3 "Rejeu", item 3); P-B vs always-members column must use converged dt.

**How to apply:** when replaying TOL-53 or writing the inner-step rule, start from these numbers. Related: [[dt-max-d61]], [[e12-physics-written]], [[e12-moons-options]].

**2026-11-24 after D118 implementation (probe scratch copy, PROBE4 in tol53.rs run_job):** rule(P-B) vs ref(P-B) 0.4/37/149/66.5 m
(témoin, Sun x1.5/x1.75/x2) = switching-grid noise; rule vs truth (always seen, 1 d) 27/622/515/807 m; ref P-B vs truth 27/604/664/809 m
= P-B MODEL error (barycentre beyond R_PB, a_lim 1e-13 too loose for 40 m/20 yr); always-mode numerics <= 1.73 m; truth converged <= 0.1 m.
Recommended: C2 blend outside R_PB (TOL-53 = step error on same model), model error presented to owner; candidate: barycentre + averaged quadrupole beyond R_PB (untested).
Docs commit c1d19e5 (2026-11-24): C2 quintic blend on [R_PB, 1.25 R_PB] per node; dt_in on d_min = d - |v-v_B| delta (loop, floor 0.1 R_H);
TOL-53 = step error on product model; piste (b) spec in lunes § 5.3 (tensor M, Q_m = 1/2 mu_red a^2, axis = orbit normal, R_far taper, 1e-15), pending measurement.
