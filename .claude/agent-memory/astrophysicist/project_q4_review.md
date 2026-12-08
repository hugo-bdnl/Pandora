---
name: q4-review
description: 2026-11-13 Q4 long-bench review (CA-21/22/24) - 1PN Moon 5 m not a formula diff (proportionality test), TOL-10 ulp quantum, CA-21 cells amendment proposed
metadata:
  type: project
---

Review of measurements/q4 (commit df5de2d). Verdicts: CA-24 TENU, CA-22 TENU, CA-21 PARTIEL strict / TENU if amendment
(cells required iff T0 + h <= 2076-12-31, product range D42) accepted by owner. Amendment written in validation.md
§ "Cellules exigées", marked proposed.

- **Proportionality test for oracle formula mismatch** (reusable): effect = |Pandora_1PN - Pandora_Newton|; a formula
  mismatch scales with the effect. Earth-Moon vector 1PN effect 89.8 m (1 yr) -> 9.73 km (100 yr), x108; Moon
  Pandora-REBOUND diff 1.47 mm -> 5.01 m, x3400 (Newton x924) => roundoff, not formula. Planets diff/effect <= 1.2e-7.
- TOL-10 quantum = ulp(E0)/|E0| = 1.62449e-16 (|E0/G| = 1.32194e25 GM-SI); 4q/5q observed; floor, not a defect.
- Prelim 2026-10-11 table "max over 2 T0": the +100 yr column values exceed Pandora's 1976 values, so they come from
  T0 2026 (deduced; per-T0 detail never archived).
- Missing cells could be covered by 5 TLIST epochs (JD 2479669.5, 2482955.5, 2482956.5, 2497566.5, 2515828.5), ~10 kB.
- GPL: make_p5b_fixture.py imports rebound (no GPL code), repo licence then LicenseRef-Pandora (now MIT OR Apache-2.0, D132); literal breach of my rule;
  FSF FAQ fetch got HTTP 429 (position NOT VERIFIED). Escalated as owner decision.

**Why:** CA-24 closure depended on this review. **How to apply:** for any future oracle comparison with an added force,
run the proportionality test before suspecting the formula; see [[p5b-code-review]] for Moon frame-rounding lottery.
