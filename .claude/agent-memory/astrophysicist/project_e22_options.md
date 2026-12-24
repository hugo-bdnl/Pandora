---
name: e22-options
description: 2026-12-24 options-e2.2.md written (stellar evolution, SN, tides, interstellar, long time) - verified licences, traps, sources not read
metadata:
  type: project
---

`docs/physics/options-e2.2.md` prepares the owner interview for E2.2; nothing decided at that date.

- Licences checked at source: MIST site and BaSTI = no data licence (the "CCA 3.0" text is the HTML template), PARSEC = all rights
  reserved, POSYDON v2 (Zenodo 22943301, 0.1-300 Msun) = CC BY 4.0, COSMIC/COMPAS = MIT.
- Traps: Earth survives the giant Sun without tides (limit 0.80 au) but Schroder & Smith 2008 say engulfed (1.15 au);
  RSG 1500 Rsun > 1e12 m radius bound; 1I without A1-A3 is wrong by 3.5e6 km after 1 yr; no published planet-destruction
  threshold for a supernova; Hobbs 2005 kicks superseded by Disberg & Mandel 2025 (missing Jacobian).
- Long time: 1976-2076 is a data/clock/proof bound, not physics (DE441 -13200..+17191). Errors beyond 100 yr:
  measured since, see [[e22-long-horizon]]. Published costs: WHFast512 1 Gyr in 8.4 h, secular degree 6 100 Myr in 7.5 s.
- Not read: Holsapple & Michel 2006/2008, Laskar & Gastineau 2009, Micheli 2018.

**Why:** the owner wants to go beyond 2076 and maybe "integrate chaos"; same seed = same future must hold (ENF-08).
**How to apply:** measure against DE441 and compare SSE with POSYDON before proposing any TOL for E2.2. See
[[reference-ephemeris-sources]].

Tooling: `python -I` ignores PYTHONIOENCODING (use sys.stdout.reconfigure); ar5iv HTML via curl gives readable paper text.
