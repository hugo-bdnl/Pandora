---
name: p4b-doc-review
description: 2026-11-04 P4b physics docs - intra-day forward domain TOL-48 (1 km + NG term), Apophis day pairs, 2P K273/24 vs K273/26 grid, closure scope for CA-26
metadata:
  type: project
---

P4b doc pass (2026-11-04, branch feat/e1.1-systeme-solaire). Applied in masses-tests-donnees.md, modele-dynamique.md, validation.md.

- Intra-day forward domain: TOL-48 (accepted 2026-11-04 by orchestrator), 1 km + TOL-39 NG term, status P, in tolerances.md.
- Reproduced (propagate_test_masses at 615bbc8, 31 day pairs): Apophis 04-13->14 fwd 580.1 m bk 4437 m; 04-14->15 fwd 396.6 bk 25.7; other asteroids <= 0.65 m; 2P 2013-11-17..20: 73-80 m both ways (outgassing, bound ~80 m).
- Asymmetry is coast time after perigee (21.8 h vs 2.2 h): apparent dv 5.7-7.2 cm/s. J2 hypothesis unverified.
- 3.4 point 3 limited to forward sense; perigee pair kept. Backward never used in product within a window.
- 2P: stored K273/24 vs Horizons K273/26 (soln_date 2026-11-03): "199 km" = 2026-06-03, "21 732 km" = 2076-12-21, NOT extrema; 1153-node grid 22 km to 71 678 km, median 2986 km.
- Out-of-tree probe method: `git archive HEAD` to scratchpad + example in crates/world, avoids touching a tree being edited.

**Why:** gates CA-26 (full closure mandatory on all objects/pairs) and the provenance label (epoch E not in QuantityRef).
**How to apply:** when reviewing full/ closure or P6, check TOL-48 held on the 10 000 objects. See [[p3-testmass-review]], [[p2-data-review]].

CA-26 final docs (2026-11-04, D59/D60): remeasured in measurements/p4b/ca26-d60-closure-full-travail-f6f77f6.log. +1 yr from derived mid-pair T0 is sampled 1 midpoint in 10, forward only: its max 85.7 km is NOT comparable to 151.2 km. TOL-39 (b) flagged: neither product nor reference has NG force, so subtracting B is nearly inert; raw gap already meets the TOL-38 scale (p99 0.0661, p99.9 0.2572, max 16.08 km). "2.77 km, 3/517 826" has no versioned journal.
