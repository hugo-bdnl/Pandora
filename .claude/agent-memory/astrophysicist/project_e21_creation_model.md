---
name: e21-creation-model
description: 2026-12-23 E2.1 physics (creation-astres.md, TOL-81..88) - radius assembly, NSSDC 254.0 K solved, tight orbit at 1e15 m, isolated d_min, blackbody V error, unread sources
metadata:
  type: project
---
`docs/physics/creation-astres.md` written 2026-12-23 (not committed by me). Non-obvious points:

- NSSDC Earth 254.0 K = stale value computed with Bond 0.306 (albedo changed to 0.294 on 2024-01, T not). Pluto page has the same defect.
- Planet radius = my own assembly of Fortney 2007 (eq. 7/8, Table 4) + Lopez & Fortney 2014 eq. 3; +-15 % on 10 solar-system bodies. Müller 2024 gives no lower bound.
- Star L must use the normalised form (R/R_N)^2 (T/T_N)^4, otherwise TOL-28 fails by 2.4e-6.
- Tight orbit 0.05 au at 1e15 m: 1.2 km (1 yr), 40 km (10 yr), random, 600x below neglected 1PN. No distance reduction needed.
- Isolated system: only the tide matters, Pluto 24.8 km/100 yr per Msun at 5e4 au; d_min = 5e4 (M/12)^(1/3).
- Created-star V brightness: Pecaut & Mamajek BC_V nodes are the rule since D160 (owner), scaled blackbody outside 2800-44900 K; pure blackbody was 1.8x-2.4x too bright below 0.3 Msun. Table page has no licence.
- Obliquity sign: k = cos(eps) h + sin(eps) (h x n) reproduces Earth.
- Domingos 2006 and Gladman 1993 never read directly (formulas via Cuntz 2013 and Barnes & Greenberg 2006).

**Why:** the E2.1 spec and code depend on it.
**How to apply:** `pandora-sim run --pn off` on small JSON scenes is a fast way to check stability or drift claims without building anything. See [[orientation-d136]], [[p7-fidelity-review]].
