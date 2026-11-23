---
name: project-spec004-e12
description: Spec 004 (E1.2 moons/shadows) accepted 2026-11-23 (D99-D114) — 68 CA-90..166, TOL-60..79 final, D112 Miranda 12th moon, D113 Earth J2 on test masses (CA-114), D114 render during B0
metadata:
  type: project
---

Spec `docs/specs/004-e1.2-lunes-ombres-eclipses.md` accepted by orchestrator 2026-11-23 (D99 to D114). 68 CA:
90 B0/entry (10), 100 moon physics (10), 110 oblateness/J2/conservation (6, incl. CA-114 D113, CA-115 TOL-79),
120 shadows (8), 130 UI (10), 140 files/demo (7), 150 perf (10), 160 quality (7). ≈ 48,5 j-agent NON VÉRIFIÉ.
TOL-60..79 kept with same objects by astrophysicist (tolerances.md § E1.2). Control events: ombres-eclipses.md § 5;
capture instants: § 4 (not § 5).

Owner decisions after first draft: D112 Miranda = 12th moon (26 massive bodies), D113 Earth J2 on test masses
(TOL-38..40b, TOL-48 replayed, NEO gaps shown to owner), D114 rendering of Earth–Moon and Saturn–rings shadows starts
during B0 (lots 2a, 2b); all moon code waits B0. QO-2: light time in the publication view (physics-dev 1e).
All my PO-marked CAs validated; only CA-160 cold-build 15 min stays `[proposition PO]`. PO choices: Titan for aimed
shots, Charon at 0.99 v_esc for EF-45 "just below", capture (e) = astrophysicist's 1988 instant if cross-checked.
Cadrage docs updated the same day (exigences, perimetre, vision, risques R32 R33, SUIVIS Miranda line).

**Why:** next steps (lot 0, validation report) cite these numbers and choices.
**How to apply:** for E1.2 validation or spec revision start from this spec; next risk ID R34. See
[[project-e12-cadrage]], [[project-spec003-e11]].
