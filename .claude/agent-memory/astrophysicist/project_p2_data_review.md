---
name: p2-data-review
description: 2026-10-28 P2 data review — GM/radii verified, Horizons small-body path dependence (solution epoch -> first requested date), Apophis 50 000 km grid error, AMRAT not in SBQ, CAP docs
metadata:
  type: project
---

P2 data review (2026-10-28, branch feat/e1.1-systeme-solaire):
- bodies.json GMs = header.440 x AU^3/86400^2 within 1-2 ulp (float64 op order, accepted rule); radii match phys_par
  (Mercury 2439.4 ... Neptune 24622, Pluto 1188.3, Ceres 469.7) and SBDB (Pallas 513 km, Vesta 522.77 km Park 2025).
- Ephemeris grid: independent query ('@ssb', AU-D, non-CSV) matched stored states to 4e-16 (Mars bary, Vesta, 3 dates).
- **Horizons small-body mechanism (manual, verified)**: integrator starts at solution EPOCH, goes to FIRST requested
  date, then marches forward; TLIST is re-sorted ascending; START>STOP refused. A request starting before E_sol adds a
  round trip. Any request whose first date >= E_sol is bit-identical to the direct query.
  Measured vs direct: Vesta 121 m (2029) / 295 m (2076), Eunomia 192 m, Didymos 90-218 m, 2P 1.95 km (2076), 1P 0 (E_sol 1968).
  **Apophis grid from 1976: 0.52 km (2028) -> 222 km (2029-07) -> 2972 km (2030) -> 50 046 km (2076)**; window days (TLIST from 1990) 40-60 m.
- Fix written in masses-tests-donnees.md § 3.6: forward leg from E_sol, backward leg split into encounter-free segments;
  NG flag from Horizons header (AMRAT, A1-A3). SBQ rejects field AMRAT. CAP<YEAR is documented (manual).
- Storage advice: f64 required (position <= 10 m, velocity <= 6e-7 m/s for 1% of TOL-38 over 183 d -> >= 40-bit mantissa).

**Why:** encounter amplification turns an innocuous ~100 m integration round trip into 1e4-1e5 km for PHAs.
**How to apply:** any Horizons small-body extraction or bench reference: check first requested date vs E_sol.
See [[a1-sources-e11]], [[reference-ephemeris-sources]].
