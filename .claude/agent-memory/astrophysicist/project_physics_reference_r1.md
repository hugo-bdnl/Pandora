---
name: physics-reference-r1
description: R1 physics reference written 2026-10-11 in docs/physics; benchmark results, verified literature, open points P1-P6, tooling gotchas
metadata:
  type: project
---

docs/physics/ (README, constantes, modele-dynamique, impacts, etoiles, validation, tolerances) written 2026-10-11.
Tolerance IDs TOL-xx live in tolerances.md (cited by skill physics-validation).

**Why:** physics-dev and qa-engineer implement/test strictly against it; values marked P are provisional until the
first TypeScript bench.

**How to apply:** when revisiting, re-run the bench before changing a TOL; keep the open points list in README in sync.

Key validated facts (REBOUND 5.2.2 oracle, 14 R1 bodies, Newton+1PN Sun-only with reaction on Sun):
- Errors vs Horizons, max over T0 1976 and 2026: terrestrial planets 0.23 / 2.6 / 42 km at +1/+10/+100 yr;
  Moon 19 / 173 / 1640 km (no Earth J2/tides); Neptune/Pluto ~900 km and Ceres 2000 km at 100 yr (missing perturbers).
- Integrator error ~1 m/100 yr for eps 1e-7..1e-11 -> model error dominates; ~286 steps/yr at eps 1e-9 (Moon-driven).
- Subset barycentre drifts ~53 km/century vs SSB; not recentred (EF-01 identity).
- Verified primary texts: Collins 2005 eq 21/22/27/46 (ADS PDF; impact.ese.ic.ac.uk link is 404), Table 6 reproduced
  to 0.4%; L&S 2012 full eqs, Table 1 alpha reproduced exactly; Eker 2018 Tables 4-5; IERS TN36 eq 10.12;
  USNO Circ 179 eq 2.6; IAU 2015 B3 values; Roche 2.456/1.442 via Hesselbrock & Minton 2019 (M&D 1999 not read).
- Open points escalated: P1 Pluto barycentre vs Charon, P2 atmospheric entry, P3 anchored stellar relations,
  P4 test particles sharing IAS15 step, P5 T0 grid size (~25 MB binary), P6 Roche warning before every impact.

Tooling gotchas (Windows): reboundx pip build fails; REBOUND 5 API uses sim.integrator.epsilon (no ri_ias15);
pdftoppm missing -> render PDF pages with pymupdf; console needs PYTHONIOENCODING=utf-8. Scripts were kept in the
session scratchpad because the task restricted writes to docs/physics; tools/physics-lab/ is the intended home.
