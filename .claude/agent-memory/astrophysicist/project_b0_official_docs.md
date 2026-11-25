---
name: b0-official-docs
description: 2026-11-25 docs aligned on official B0 campaign (commit 505303a); Puck hypothesis for Oberon, PRS23 frame explanation of B0-1, TOL-72 instantaneous margins, sats/elem verified a
metadata:
  type: project
---

Official B0 campaign 2026-11-25, commit 505303a, `measurements/b0/runs/official/`, all PASS; global verdict CA-97 = owner (D109).
Key numbers: B0-2 1.205 / 3.180 yr/s; B0-5 x1.078 (1 thr) / x1.123 (6 thr, paired spread 0.987-1.187: thin margin);
TOL-53 worst 5.080 m (Moon x30); B0-7 0.261 ms tight loop PASS, 0.552 ms host cadence (ADR-0028 base 0.55 already > 0.45) -> owner.

**Oberon (TOL-63 alert 2/15 exceeded, 5.84/59.09 km):** hypothesis = Pandora folds Puck GM (0.1275) into Uranus, the 2026-11-23
oracle did not. Fixed-IC GM offset -> along-track drift 2(dmu/mu) n t a: Miranda 9.3, Ariel 7.7, Umbriel 6.5, Titania 5.1,
Oberon 4.4 km/yr. Oracle Ariel 7.8, Umbriel 6.3 match; Oberon oracle 0.4 was an accidental cancellation. Test "Puck = 0" asked
for lot 1; proposed Oberon alert 18/180 after the test, threshold unchanged until then.

**B0-1 explanation:** PRS23 in flat frame includes solar accel S on the planet. S/moon-reflex: Jupiter 4.3 (+6.3 % pred/meas),
Uranus 2.8 (+3.2/+2.2), Neptune 0.58 (-10.0 at the T0 Sun-Triton-plane angle 30.0 deg / -10.4), Saturn 10.9, Pluto 0.018 (~0).
Accepted 2026-11-25. Script method described in tolerances.md (scratch scripts are volatile).

**TOL-72 instantaneous:** test b0_tol72.rs margin 1.12 (26 dirs; I reproduced 1.121 Saturn T0+3653 d); dense sphere 1.056,
phase scan 1.049 (Neptune). R_PB is set by 3Q/d^4 = a_lim so margin ~1.05 is by design; lot 1d protocol adds dense+phases.

JPL SSD sats/elem verified 2026-11-25 (URA182 mean a km): Miranda 129 846, Ariel 190 929, Umbriel 265 986, Titania 436 298,
Oberon 583 511, Puck 86 004; Io 421 800, Europa 671 100, Ganymede 1 070 400, Callisto 1 882 700, Titan 1 221 900,
Triton 354 800, Charon 19 600.

**Inconsistencies seen:** D116-D119 absent from docs/00-cadrage/decisions-owner.md (D119 only in ADR-0029 amendment 2);
TOL-53 protocol asks a "share of substeps under dt_in" column the report lacks; global Sigma GM changes by 1 ulp at dissolution
(summation order, outside TOL-69).

**How to apply:** future B0 reruns (lot 1 Puck test, E1.2 acceptance) update the same doc cells; never set Oberon alert before
the Puck test. Related: [[e12-physics-written]], [[d119-pb-model-error]].
