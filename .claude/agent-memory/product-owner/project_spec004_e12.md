---
name: project-spec004-e12
description: Spec 004 (E1.2 moons/shadows) drafted 2026-11-23 — CA-90..166 by theme, provisional TOL-60..73, PO arbitrations (CA-01 cold build, Titan aimed shots, neutral hue), open QO-1..5
metadata:
  type: project
---

Spec `docs/specs/004-e1.2-lunes-ombres-eclipses.md` written 2026-11-23, status "proposée" (orchestrator validates).
66 CA: 90 B0/entry (10), 100 moon physics (10), 110 oblateness (4), 120 shadows (8), 130 UI (10), 140 files/demo (7),
150 perf (10), 160 quality/non-regression (7). Sub-lots 0a-0d, 1a-1g (physics-dev), 2a-2e (render-dev), 3a-3f (ui-dev),
4a-4f; ≈ 48 j-agent NON VÉRIFIÉ. Provisional TOL-60..73 (to reconcile with astrophysicist; 74-79 left free).

PO arbitrations (revisable): CA-01 split warm ≤ 5 min / cold ≤ 15 min (fixes E7); aimed shots on Titan, ≥ 10/20
confirmed, Io consigned; unmapped texels R=G=B = mean of mapped zone; label in panel + anchored label ≥ 2 % of disk;
min altitude from ellipsoid = 0.1 equatorial radius; pause at end of ephemeris range; shadow test reads GPU output;
verdict vocabulary incl. "Écart accepté (Dxx)" for C7. Strict reading: rendering also waits for B0 verdict (QO-4).

**Why:** next steps (lot 0, validation report) will cite these numbers and choices.
**How to apply:** when the validation of E1.2 or a spec revision comes, start from this spec; check tolerances.md for
the final TOL numbering before quoting TOL-60..73. See [[project-e12-cadrage]], [[project-spec003-e11]].
