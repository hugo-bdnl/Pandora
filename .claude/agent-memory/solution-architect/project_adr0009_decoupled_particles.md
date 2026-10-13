---
name: project-adr0009-decoupled-particles
description: ADR-0009 accepted 2026-10-12 (owner D21) - test particles on dyadic blocks decoupled from massive steps; ring of polynomials, block validation, generations; mode A dropped; bench is massive-bound
metadata:
  type: project
---

ADR-0009 (Accepté 2026-10-12 via owner decision D21) replaces the "Règles B/C" paragraph of ADR-0008.
Measured cause (physics-dev, commit aee03e9): r1 mode B 0.10 yr/s, C k=5 0.43 yr/s; 99 % time in particles aligned on
~1.6 d massive steps vs natural 30-55 d. Massive alone: r1 14.9 yr/s, bench 0.445 yr/s.

Key rules: massive integrator runs ahead, never cut by blocks/frames; ring of polynomials (~2 blocks); particles step
H/2^l on grid anchored at T0/date jump/last event; block validated after all k reports + earliest contact resolved;
frames only if t_k <= t_V; events = sync points (re-anchor), immediate t_e = first unsent frame, window invalidated
(generation+1), latency <= 2H compute (budget proposal <= 0.5 s); snapshots only at validated sync points with massive
restart state; total order (t_c, massive bodyId, particle bodyId).

Decisions taken in the ADR: mode A = test reference only (not perf candidate); optimization ladder stops when CA-23
passes on r1 (D21 "pas de trop"); bench NOT a target (massive-bound -> D19 go conditionnel expected).

**Why:** owner wants objective reached with margin, no over-optimization.
**How to apply:** spec 001 changes (CA-20..23, CA-15, I1 stats, I2 advanceTo semantics, §7) were handed to orchestrator,
not applied by me; check whether done. Physics numbers (H, levels) live in docs/physics/ (astrophysicist).
Related: [[project-architecture-views]], [[project-adr-cadrage]].
