---
name: ias15-kepler-review
description: 2026-10-12 review of IAS15 refreshB fix + dtMaxS; paired REBOUND vs Pandora Kepler numbers (CA-10/11), orientation spread, unit sensitivity
metadata:
  type: project
---

Review 2026-10-12 (branch feat/perf-prototype): `refreshB` (b = C g after each corrector pass) accepted; dtMaxS = 1 Julian yr accepted.

Paired measurements, same ICs (a = 1 au, Sun GM DE440, probe GM 1, plane Rz(0.7)Rx(0.3)Rz(0.4), 1000 P, exact state at t_int):
- e=0: Pandora 1.15e-11 (no refresh 1.2e-10); REBOUND 5.2.2 SI 6.8e-12, G=1 units 5.5e-11. Over 5 orientations:
  Pandora 1.2e-12..1.25e-11, no-refresh 2.5e-11..1.1e-10, REBOUND SI 1.7e-11..6.4e-11 -> refresh is systematic, not luck.
- e=0.9 periapsis start: Pandora 0.86e-9..5.2e-9, REBOUND SI 1.6e-9..6.3e-9 (5 orientations). Apoapsis ~8e-10 both.
- Step counts identical to REBOUND (35895; 97160 vs 97161) -> PRS23 implementation matches.
- The docs' "REBOUND 3.4e-12 / 2.6e-10" came from an unrecorded config; circular result varies x8 with units alone.

**Why:** TOL-16/17 margins must be judged against paired oracle runs, never against single unrecorded numbers.
**How to apply:** always record oracle config (units, plane, start anomaly) beside a measured value; TOL-17 margin is only ~2x.
Scripts were in the session scratchpad (reb.py, run.ts); intended home tools/rebound-oracle/ (spec 001 C1).
