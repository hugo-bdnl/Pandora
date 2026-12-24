---
name: e22a-open-points
description: 2026-12-24 spec 006 PO-1/3/6/8 answered - neutron star T and V brightness, kick stored after fallback, visitor presets, visitor error rates, TOL-99
metadata:
  type: project
---

Answers in `evenements-astres.md` 1.4, 1.8, 3.1 and `exemples-astres.md` 1.5; script `tools/physics-lab/e22_open_points.py`.

- Neutron star: T 1.65-1.81 MK from L and R; existing `rho_v` extrapolation branch is enough (constant 14 % below pure blackbody). Real isolated neutron stars are 5-12x brighter in V (Kaplan 2011).
- Kick: stored value = applied value (after fallback), factor frozen at form validation, typed value never reduced.
- Visitor presets need the side angle theta (171.5 / 11.2 / 184.3 deg), otherwise the path is on the wrong side. No density was ever measured.
- Visitors beyond 10 yr: rates 2e5 / 2e4 / 3e4 km per year, order of magnitude without covariance.

**Why:** lots A4 and A5 build on these.
**How to apply:** check them in A4a/A5 reviews. Remnant above 2.5 Msun after a merge becomes a black hole (spec PO-10). See [[e22a-events-model]], [[e21-example-presets]].
