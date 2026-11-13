---
name: obliquity-e13
description: 2026-11-13 E13 review, eps0 = 84381.406" IAU 2006 verified on IERS 2010 ch.5; Horizons ecliptic uses 84381.448"; ECLIPTIC_NORTH_ICRF sign OK, sin literal 1 ulp off nearest
metadata:
  type: project
---

E13 (lot U1) verified 2026-11-13: eps0 = 84381.406" (IAU 2006, P03, Capitaine Wallace Chapront 2003 A&A 412(2):567-586,
doi:10.1051/0004-6361:20031539) read in IERS Conventions 2010 ch.5 PDF (iers-conventions.obspm.fr/content/chapter5/icc5.pdf;
extract with `pdftotext -layout`, WebFetch cannot read the compressed streams). aanda.org returns 403.

- Horizons ecliptic frame uses IAU76 84381.448" (Horizons manual). Diff 0.042" = 2.0e-7 rad. Any conversion of Horizons
  ecliptic vectors must use .448, not .406.
- ICRS vs mean J2000 equator frame bias: xi0 = -16.617 mas, eta0 = -6.819 mas (IERS eq 5.33 / 5.17); ~1e-7 rad, display-irrelevant.
- `ECLIPTIC_NORTH_ICRF` = (0, -sin e, cos e) correct (RA 270 deg, Dec 90-e). cos literal is the nearest f64; sin literal
  0.39777696911260596 is 1 ulp below nearest (0.397776969112606), harmless (3e-17).

**How to apply:** reuse this when any ecliptic/equatorial rotation enters the physics path (then the .448 vs .406 choice matters).
