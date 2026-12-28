---
name: e22a-system-report
description: 2026-12-28 EF-66 rules (star group tree, lone star, no star left) and real-body Bond albedo table with source traps
metadata:
  type: project
---

`creation-astres.md` § 3.1 (22 Bond albedos), `evenements-astres.md` § 4 rules, `TOL-96` (b) extended; script `tools/physics-lab/e22_system_report.py`.

- Star groups: merge by smallest osculating `a` between barycentres, not lowest `eps` (a heavy distant star would steal a member of a tight pair). Pairwise tests miss hierarchical triples.
- Albedo traps: Pluto 0.41 / 0.54 / 0.72 disagree (V whole disc / bolometric north of 30S / preliminary with Triton's q); Moon poorly fixed (0.11 NSSDC, CERES 0.136 is at 7 deg phase, not Bond); Uranian moons from Karkoschka 2001 Table VII read only through Detre 2020; EPSC2026-1104's 0.42 is Ganymede, not Europa (search summaries got it wrong).
- Class default "ice" 0.72 stays a convention even though real Pluto is now 0.41.

**Why:** the report needs before/after temperatures; the owner decision is a table in code, not in `data/` (save-file hash).
**How to apply:** when reviewing the code, check release rules for the heaviest body and for "no star left". Karkoschka and Lange 2026 publication status still to check. See [[e22a-events-model]].
