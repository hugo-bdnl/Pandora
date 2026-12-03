---
name: e12-1f-pass4-cover
description: 2026-12-02 lot 1f pass 4 m-A natural cover before cut — residual escape routes (unscreened step, 1 ms floor), pre-fix +20.319/+50.319 s reproduced, Earth 0.319 s = Δt0
metadata:
  type: project
---

Pass 4 of E1.2 lot 1f documented in docs/physics (commit 6ea452a, 2026-12-02).

- m-A (`advance_covering`, 447ffbb): subsystems step naturally up to pending contact t_c while `t + min(dt_next, limiter) <= ring end`; fixed point on t_c.
- Pre-fix reproduced by me on d21a085 (temp worktree + copied test): Titan dated exactly at Earth impact instant (+20.319 / +50.319 s), logged after it.
- Post-fix: Titan 1.19e-7 s = 1 ulp of t (true 1.05e-7 quantised by f64 subtraction); Earth +0.319 s = aim Δt0 = 1e-3 (R⊕ 6371.0084 km + 10 km)/20 km/s.
- Residual (my analysis, untested): uncovered step can hold a contact only if (a) unscreened at start (`r·w >= 0` or b_lin >= 2 R_cap; detection would rely on the endpoint clause, 2x screening) or (b) 1 ms floor within 1 ms of ring end. Code comment "ne peut pas contenir de contact" is too strong. Consequence: dated at cut instant if overlapping, else missed.
- Reload fix bfe1dc5: coverage needed when `has_pending_events()`; not a physics change.

**Why:** reviewer/architect may cite the stronger claim; keep the two escape routes in mind.
**How to apply:** if a future test shows a late internal contact near a massive contact, check these two routes first. Related: [[ca113-titan-oracle]], [[e12-1f-review]].
