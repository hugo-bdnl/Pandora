---
name: p6-sun-moon-contact-q2-iterations
description: 2026-11-11 P6c1 - Sun x1.75/x2 Earth-Moon contact real (t_c values), T16(c) phase-replacement rule, TOL-54 iteration count far from origin (rule unchanged)
metadata:
  type: project
---

Written in evenements-corps-massifs.md § 5.5 + § 10.1 (c), tolerances.md TOL-53/TOL-54, modele-dynamique.md § Confirmation.

- Sun x f at t_e (Earth at new aphelion): Moon bound at x1.25 (8/8), lost at x1.5 (8/8), contact Earth-Moon (3,4):
  x2 k=0 t_c-t_e = 6 386 351.70 s, k=7 6 218 456.42 s; x1.75 k=6 7 433 474.63 s (k step 11 d, 0..9). Same to 1e-6 d at eps 1e-9..1e-11; detector agrees 1e-4 s.
  Pre-P6, Moon centre passed 1 500 km from Earth centre undetected (x2). Witness, Moon x81, x300: no contact.
- T16(c) rule: contact phases replaced by next k until 8 contact-free (x2: 1-6,8,9; x1.75: 0-5,7,8), assert contact |dt| <= 1 s. Worst gaps unchanged 0.354 / 0.407 m.
- Hill estimate via Domingos+2006 coefficients: NOT VERIFIED on primary (secondary citations only).
- Q2: resolve_contact at 6 000-6 684 au: 1-3 iterations, shift <= 1.13 ulp/|v_r|, |delta| <= 0.336 m (2.7 ulp, margin 3.0 on 1 m). 8th iteration always confirms (no error path). Rule kept; ulp-dependent threshold rejected (late confirmation of other pairs).
- Probes: q1lab (main + bin t16) and q2lab in session 211ac61a scratchpad; t16 replica ~3 s/phase.

**Why:** P6c1 regressions in t16_c_sweep_sun_2/1_75 and c10 iteration count.
**How to apply:** any new heavy-Sun or eccentric scenario sweep must check massive contacts first; TOL-54 margin is now 3.0, not 4.2. See [[dt-max-d61]], [[p6-answers-a1-a5]].
