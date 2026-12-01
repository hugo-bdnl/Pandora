---
name: e12-1d-mars-tol01
description: 2026-12-01 lot 1d CA-102 Mars 3.28 km at +1 yr = Phobos/Deimos reflex velocity of 499 injected into a moonless body; fix Mars = B; TOL-01 kept; D61 dissolution 4/16/8/8/32 j verified
metadata:
  type: project
---

Lot 1d (feat/e1.2-1d), CA-102: Mars 3.28 km at +1 yr vs TOL-01 1 km. Cause: `crates/data/src/initial.rs` builds Mars as `B + w_499`
(subsystems.json Mars `folded: []`, `representation: offset_from_centre`), so the 499 reflex velocity from Phobos/Deimos
(|w_dot| 3.3-3.8e-5 m/s, |w| 0.1-0.2 m in data/ephemeris-subsystems/2026.json) becomes a frozen velocity error on a moonless body
with GM4. Two-body probe (scratchpad mars_w.py): vel-only 3.19 km at +364 d, pos-only 0.001 km. Grows ~linearly (~30 km at 10 yr),
T0-dependent (Phobos phase). Contradicts lunes § 2 (Phobos/Deimos folded) + § 4.1 step 1 (w_P' = 0 => state = B exactly).
Fix: Mars state = DE441 barycentre 4 (TOL-31 bits as E1.1); TOL-01 unchanged; drop 3.5 km bound; suivi 88 unrelated.
J2 Mars: no effect (nothing within R_app). D61 after dissolution (osculating at 2026 days 0/120/240): Io 4.25 -> 4 j, Titan 16.9 -> 16,
Ariel 11.1 -> 8, Triton 13.1 -> 8, Charon 38 -> 32 (cap): matches § 6.3 / D110.

**Lesson:** "reflet < 1 m" in position is not enough: always check the reflex VELOCITY (v_reflex * t * ~3 along-track) when a
body is initialised at its own centre while its satellites are not simulated. Related: [[e12-physics-written]], [[dt-max-d61]].
