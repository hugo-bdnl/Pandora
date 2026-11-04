---
name: p5b-massive-events
description: 2026-11-04 P5b model for changing/removing a massive body - no recentring, fresh rebuild path, TOL-49..53, dt_max rule with amplitude, code gaps E1-E5, predictor has no accuracy role
metadata:
  type: project
---

P5b physics written 2026-11-04 in docs/physics/evenements-corps-massifs.md (branch feat/e1.1-systeme-solaire, f98a7a7, uncommitted). Awaiting physics-dev.

- One path for all massive changes: advance_to(t_e), hard_sync(t_e,true), edited state, massive reset, TM rebuild with ParticleState::new -> EF-20 is a bit-equality with a region built at t_e.
- No recentring (Galilean, EF-20). Sun removed: |R'| 6.5e11 m, |V'| 8.9 km/s.
- Predictor reset has NO accuracy role (corrector converges): 1.9e-12 vs 1.8e-12 on 12 conic cases. Needed for structural reasons and EF-20.
- Neutral cut ~ 1 ulp effect: 10.9 m Moon +100 yr; TOL-50.
- dt_max rule revised: P_j/2.7 * min(1,(10 km/A_j)^(1/8.5)), cap 32 j; old P/2.75 gave 31.98 j at nominal Mercury. Error proportional to amplitude confirmed (0.29/28.6/203 m at x1/x100/x1000).
- Code gaps listed in doc § 8: hard_sync path dependency (step_toward halves when 2dt>remaining), limiter off without primary, restore lacks GM/primary/forces/ring size, hash_into lacks GM/radii, distance_to_sun without primary.
- Comparing conics: never at integer periods (late-event sensitivity cancels at apoapsis). REBOUND Sun x1.5 chaotic past ~20 yr.
- Tool gotchas: bash heredocs with apostrophes/backticks can fail, use Write for scripts; REBOUND 5.2.2 API for epsilon not found (defaults assumed, NOT VERIFIED); probe massive runs must target t_end in step_toward or natural steps overshoot.

**Why:** gates CA-41/CA-42 and EF-15 on massive events; owner decisions O-1 to O-5 pending.
**How to apply:** review P5b code against § 8 gaps and tests T1-T18. See [[p3-testmass-review]], [[p1-sim-port-review]], [[p7-fidelity-review]].
