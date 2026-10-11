---
name: reference-ephemeris-sources
description: Verified facts (2026-10-11) on DE440/DE441 spans and constants, Horizons serving DE441, kernel sizes, perturber set, IAS15 refs
metadata:
  type: reference
---

Verified 2026-10-11:
- DE440 span per header.440 GROUP 1010: 1549-12-21 to 2650-01-25 (eph_export page said 1549-12-31; trust header).
  DE441 -13200 to +17191. DE441 planets agree with DE440 to < 1 m over DE440 span; Moon ~10 m at 100 yr.
- Headers: https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de440/header.440 (and de441/header.441). GROUP 1040 names,
  1041 values (au^3/day^2). GM, AU, CLIGHT, EMRAT, MA0001/2/4 are IDENTICAL in DE440 and DE441.
- Horizons API now reports "source: DE441" for Sun/planets/Moon; small bodies JPL#48 (Ceres), #74 (Pallas), #36 (Vesta).
  Horizons object-page GM (e.g. Sun 132712440041.93938) differs from DE440 header (…041.279419): use header GMs.
- Horizons observer QUANTITIES='30' gives TDB-UT (µs digits) — usable as UTC->TDB reference.
- NAIF kernel sizes: de440.bsp 114 MB, de440s.bsp 31 MB, de441 2 x 1.5 GB.
- DE440 model (Park et al. 2021, AJ 161:105): Sun, 8 planetary barycentres, Moon, Pluto barycentre, 343 asteroids,
  30 KBOs + ring; PPN beta=gamma=1; solar J2; Earth/Moon figure and tides. TDB, ICRF3-tied.
- IAS15: Rein & Spiegel 2015 (arXiv:1409.4779); PRS23 step criterion Pham, Rein & Spiegel 2024 (arXiv:2401.02849),
  REBOUND default since 2024-01, eps=1e-9, safety 0.25.
- Mercury 1PN 42.98"/cy: Will 2014 Living Rev. Relativ. 17:4 eq. 64-65; reproduced numerically to 4e-6.

See [[physics-reference-r1]] for the benchmark numbers and tooling notes.
