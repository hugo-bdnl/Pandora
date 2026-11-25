---
name: ca99-review-closure
description: 2026-11-25 CA-99 review closed (commit f70b3b6, branch feat/e1.2-0b-ca99): Callisto 2037 events, limb darkening PS77, Mercury/Venus J2, a_f frozen, contact sensitivity, tooling tricks
metadata:
  type: project
---

CA-99 review closure, 2026-11-25, commit `f70b3b6` on `feat/e1.2-0b-ca99` (from `feat/e1.2-cadrage` f417206), docs/physics only.

**Verified values (primary sources read):**
- Callisto: no shadow transit nor eclipse in 2036 (Sun 3.12->2.56 deg from Jupiter equator; best 1.31 / 1.25 R_eq). Season: first
  eclipse 2037-03-29 (grazing), first transit 2037-05-10 (b_flat 0.973, excluded); control = 2037-05-27 04:20-06:27 and
  2037-06-12 22:19 - 06-13 00:42 TDB (b 0.93, 0.89). 2036 events: Io b 0.35, Europa 0.47, Ganymede 0.91.
- Contact sensitivity S = b/sqrt(D^2-b^2); 2036-02-11 lunar eclipse U2/U3 S = 0.85 (from NASA mag 1.299 + durations), worst TOL-64 margin 1.04.
- Limb darkening: Pierce & Slaughter 1977 SoPh 51:25 doi:10.1007/BF00240442 Table III 5522 A: 0.29462/0.98032/-0.27494 (disc mean 0.81070).
  Old 0.30/0.93/-0.23 -> dF <= 1.6e-3. Neckel & Labs 1994 still unread (ADS scan behind WAF challenge).
- Mercury J2 5.029142693e-5, R_ref 2440.0 (HgM008, Genova 2019 GRL doi:10.1029/2018GL081135); Venus 4.404435325e-6, R_ref 6051.0
  (MGNP180U, Konopliv 1999 Icarus doi:10.1006/icar.1999.6086). Both normalized C20 in PDS files (flag=1), J2 = -sqrt5 C20.
  Sun-planet pair accel < a_lim -> not applied; if applied 59 m / 4.3 m per century.
- a_f (osculating, 2026-01-01): Thebe 0.527 r_min -> excluded; Jupiter dJ2 4.24e-9, Neptune 4.57e-6, Saturn 2.0752e-4.
- Displayed folded GM sums were wrong (Saturn 277.9856837, Neptune 3.1770155).

**Tooling:** PyMuPDF installs with `pip --target scratchpad/pylib` and renders JBIG2 ADS scans to PNG (Read tool then reads them);
`legacy.adsabs.harvard.edu/pdf/<bibcode>` serves some scans. Python heredoc: never put `\b` in replacement strings (became backspace).

**Open after this:** lot 2a must change limb coefficients in 4 places + 2 tests together; R_app C2 blend replaces switch (lot 1b);
TOL-79 to measure in lot 1c; T_aer calibration before lot 4d (sources unread).

**How to apply:** reuse these dates/values; re-check Callisto dates if T0 changes. Related: [[e12-physics-written]], [[b0-official-docs]].
