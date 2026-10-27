---
name: p7-fidelity-review
description: 2026-10-27 review of lot P7 (analytic/frozen regions, sim::kepler, galactic origin): TOL-41/42 written, kepler round-trip scales 1/(1-e), P5 rules (mu=GMp+GMi, barycentric drift)
metadata:
  type: project
---

Review 2026-10-27, branch feat/e1.1-systeme-solaire (uncommitted). Verdict: physically valid for commit, no blocker.

- sim::kepler round trip state->elements->state (scratch probe, 400 cases per (a,e)): |dr|/a ~1.3e-15 (e<=0.5),
  5.5e-15 (0.99), 6.2e-14 (0.999), 4.2e-13 (0.9999), 4.2e-11 (0.999999) -> scales a/(1-e) (a from energy cancellation).
  TOL-41 = 20 eps a (1 + 0.05/(1-e)), |dv|<=1e-9|v|. 1 m jump only for a(1+0.05/(1-e)) <= 2.2e14 m (189 m at 30 au, e=0.999999).
- Propagation vs mpmath 50 digits: drift 8 pi eps N (n=sqrt(mu/a^3) rounding): 2.1e-10 at 1e5 P. TOL-42. CA-51 test 1.29e-10 at 1e5 P vs start.
- Kepler solver: 0 failures, residual <= 6.7e-16 on 2e5 M at e up to 0.999999.
- Galactic origin recomputed: matches constantes.md to 7 digits, sign correct (Sun = -R0 u, u toward Sgr A*).
- Rules added for P5 (doc only): orbit mu must be GMp+GMi (Jupiter: ~9e9 m lag per orbit otherwise); primary MRU at region
  barycentre velocity (Sun reflex 12 m/s -> 0.26 au/century drift). Structural fix if 1 m must hold for all e: f,g universal variables from anchor.

**Why:** P5 will wire set-fidelity events; these rules gate putting massive orbiters in analytic.
**How to apply:** check AnalyticRegion mu per orbit and primary velocity when reviewing P5/E3. See [[p1-sim-port-review]].
