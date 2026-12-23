---
name: project-e12-4b-bench-review
description: 2026-12-18 review of E1.2 lot 4b long bench: Sun TOL-06 FAIL explained by Saturn GM_B short 122.48 km3/s2 (Iapetus dropped), NASA contacts = ellipsoid vs sphere, TOL-63 binding T0
metadata:
  type: project
---

Lot 4b review (measurements/4b/verdicts.md, tools/event_bench), 2026-12-18.

- **Sun TOL-06 FAIL (3.037 km, 1976 +10 yr; E1.1 0.389)**: global Saturn GM_B in data/ephemeris-subsystems
  (system_gm 37 940 462.36 km3/s2) is 122.48 km3/s2 below r1/DE440 (37 940 584.84): Iapetus (+Hyperion, Phoebe) not
  folded nor simulated. Predicted common-mode shift of Sun + inner planets = (dGM/M)(r6(t) - r6(0) - v6(0) t):
  2.74 / 2.72 / 2.75 km at +10 yr (1976-01, 1976-07, 2026), 28.8 / 28.7 km at +100 yr; measured 3.04/2.80/1.99 and
  28.9/27.2 (E1.1 baseline 0.39/0.31/0.73, 10.4/11.3). Earth J2 cannot reach the Sun (~1e-20 m/s2). Other systems' dGM
  negligible (<0.07 km). **Confirmed by ablation** (physics-dev 2026-12-18: GM6 DE440 -> Sun 0.356 km). Option A
  retained (orchestrator): global B carries DE440 GM_k, subsystem keeps mu_S, residual delta_B (Saturn +122.48, Uranus
  -4.29, Neptune -4.54, Jupiter +2.26, Pluto +0.073), test masses see delta_B as point at r_B inside R_PB, dropped at
  dissolution. Written in lunes § 4.2, TOL-60 (c), TOL-69 on 2026-12-18. ADR-0029 invariant wording reinterpreted.
- **NASA contacts 2026-03-03 U1-U3 15-17 s early**: elliptical (pck00011 x (1+1/85)) shadow vs NASA circular 1.01 a.
  Re-run with sphere 1.01 a: contacts -3.0/-4.5/+0.6/-0.8 s, radii 0.6984/1.2360 (NASA 0.6983/1.2361). Not ΔT, not Danjon.
  Script: scratchpad only (monkeypatch geometry.ellipsoid_support).
- CA-104 (a) cross-check: Δt ≈ TOL-63 along-track error / orbital speed for each Galilean and the Moon (38.85 km / 0.885).
- TOL-63 alerts = oracle x3 at T0 2026 only; my ruling: alert binding at 2026, requirement (D103) binding at all T0,
  1976 alert exceedances information. Oberon +1 yr rate epoch-dependent (2.77/5.83/2.22 km), so pure Puck GM term
  (constant 4.4 km/yr) cannot be the whole story; "Puck = 0" test still pending.

- **2026-12-19 option A review (bdfc2fb)**: Sun +10 yr 0.390/0.314/0.731 km. Decisive check: outside Earth/Moon the optA
  global reproduces E1.1 Q4 (measurements/4a/q4-ignored-sim.log) on 180 lines to <= 0.27 m; all "degradations" (Mars +100,
  Mercury, Uranus/Jupiter bary, Pallas) = E1.1 values (old common-mode error was partly cancelling). Lesson: compare to the
  E1.1 log line by line before suspecting a code defect.
- 5 world tests after optA, my verdicts: e12_1f_remove x2 = dense-vs-cut truncation (Io 1.56e-3 m, 3.3e-8 m/s measured by
  probe), test margin not TOL-69 -> 1e-2 m / 3e-7 m/s; e12_1h Mercury equator = test bug, secondary bound omits R_p (gap is
  centre distance; fix |gap - R_p|; 9.73 mm vs 10.73); ca108 Ariel = real defect (vanished contact twice, ulp-rounding
  hypothesis NOT VERIFIED); u4 j10 scene 2 = real defect: tidal-warning journaled at 569b6f3, lost after fix only when a
  modify-body precedes the spawn at same t_e. tolerances.md TOL-78 note "[1,0 ; 10,7] mm" is wrong (should be R_p + ...).
- **2026-12-19 rule 8 extended** (after 7a89b88/37db97f): (a) test refs, (b) testmass_start, (c) aim sandbox. delta_B on
  planet => one-block centroid drifts delta_B|v_P|/GM_k (Saturn 138 m/yr, Pluto 57 km/yr) and moons feel it (Titan dn/n =
  2 dB/mu_S from fixed state). Sandbox target system: dipole at r_P, variational 1 yr <= 4.2 km Saturn (1.06 s), Neptune 0.10 s;
  Pluto-Charon chaotic, NOT covered, recommended a true delta_B point at the mu_S centroid. Script
  tools/physics-lab/e12_4b_deltab_dipole.py (slow, ~6 min). TOL-24 worst case Titan 1.598 s (Δt0 1.491). TOL-78 (a') erratum done.

**Why:** these numbers settle the TOL-06 diagnosis and the contact question; reuse if the 4b report is reworked.
**How to apply:** when TOL-06 / Saturn GM / Iapetus resurfaces, check whether the ablation confirmed it; see
[[project-e12-physics-written]] and [[project-b0-official-docs]] for TOL-63 / Oberon history.
