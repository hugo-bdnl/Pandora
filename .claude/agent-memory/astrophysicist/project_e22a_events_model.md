---
name: e22a-events-model
description: 2026-12-24 evenements-astres.md written (supernova, tidal clusters, visitors, report, long advance), TOL-89..98, traps found while building the cases
metadata:
  type: project
---

`docs/physics/evenements-astres.md` + `TOL-89`..`TOL-98`; scripts `tools/physics-lab/e22_{stellar_end,event_cases,visitors,resonant_asteroids}.py`.

- Remnant: Fryer "rapid", not "delayed": Hurley at Z=0.02 never exceeds M_CO 8.34, so "delayed" (needs 11) gives no collapse without explosion. **Why:** EF-56 (5) would have no case.
- JPL `DT` sign: the force follows the distance DT days EARLIER (`|r(t - DT)|`); reversed = 1e6 km at +10 yr. SBDB `tp`/`q` are osculating (3I off by ~1 h).
- Two debris clusters placed at their true centroids stay bound to each other: spread by kappa R; only for d/R >= 10; escape speed right to a factor 2-3 only.
- Asteroids put back on the departure ellipse lose Trojan/Hilda resonance; shift by p/q of Jupiter's longitude change keeps it. Count Jupiter's turns with the JPL mean rate 3034.90371757 deg/cy: osculating mean motion is off 1.5 turns at 10 000 yr.
- Earth pole: Vondrak 2011 via ERFA (paper not read), constant offset at T1 keeps 1976-2076 bits. Effect on the Moon not measured.

**How to apply:** when reviewing E2.2a code, check these five first. Still open: 3I solution 55 is temporary, massive branch of the Hurley port has no tight external check. See [[e22-long-horizon]], [[e22-options]].
