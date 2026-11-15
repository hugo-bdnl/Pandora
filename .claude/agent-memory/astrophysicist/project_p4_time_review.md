---
name: p4-time-review
description: 2026-11-03 P4 time review — Kaplan/ΔAT verified, dense 8.5 us vs Horizons, Horizons TLIST leap-boundary artefact, rewind/warp physics OK
metadata:
  type: project
---

P4 (UTC<->TDB, SimClock, snapshots/rewind) reviewed 2026-11-03: valid with reservations (docs only).

- Kaplan 2005 eq 2.6 coefficients verified (ar5iv astro-ph/0602086): "max error about 10 us from 1600 to 2200", T in TT centuries.
- ΔAT table = naif0012 DELTA_AT = IERS Leap_Second.dat (Bulletin C 72, expires 2027-06-28); DELTA_T_A = 32.184.
- CGPM 2022 Res 4 verified: "max UT1-UTC will be increased in, or before, 2035" (bipm.org/en/cgpm-2022/resolution-4).
- Dense check `tools/physics-lab/p4_kaplan_vs_horizons.py`: 3699 dates 1976-2076, worst 8.5 us (TOL-30 = 20 us); the 10-date fixture (4.1 us) understates it.
- **Horizons artefact**: at exact 00:00:00.000 of a leap day, TDB-UT depends on the TLIST context (old ΔAT if preceded by an instant of the previous day or duplicated; new ΔAT for single date or START/STOP). Not a convention. Horizons quantity 30 is TDB-UTC for >= 1962 (no UT1 confusion), ignores TDB-TT terms < 1 us.
- Rewind: chunking-independent advance (natural steps + dense output) makes warp irrelevant to accuracy and limiter; P6 contacts must use dense output, never presented frames.

- 2026-11-04 final pass (after I1-I5): accepted, 0 blockers. 104/104 world tests; dense script reproduced 8.50 us (2023-02-13). Rewind bit-identity proven by straight-run hash comparison (also 200 test masses mid-block); `check_snapshot` refuses differing step params (guards TOL-35). Range bounds are TDB: last accepted UTC 2076-12-30 23:58:50.816 (extrapolated), first 1975-12-31 23:59:13.816.

**How to apply:** when someone re-fetches Horizons TDB-UT fixtures, query boundary instants singly or via START/STOP. See [[reference-ephemeris-sources]], [[p3-testmass-review]].
