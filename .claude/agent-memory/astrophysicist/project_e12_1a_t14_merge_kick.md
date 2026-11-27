---
name: e12-1a-t14-merge-kick
description: 2026-11-27 t14 "Lune dans le Soleil" 1.27e-12 = sub-ulp IAS15 micro-steps (t_hi frozen) kick fused states; option (c), not a threshold
metadata:
  type: project
---

Verdict (c) on E1.2 lot 1a t14 (branch feat/e1.2-1a, 7015651). Probe in scratch copy (eprintln in merge_changes):
- Start overlap with near-coincident centres (|dr| = 3e-7 m, dense read vs exact cut, 5 ulp in x only).
  The scan integrates IAS15 micro-steps of ~1e-20 s: t_lo grows, t_hi (= time_tdb_s) stays t_e, so
  `rewind_massive_to` sees time <= t_e and restores nothing; ctx states at "t_e" are post-kick.
- Fused states: Sun v_x -212 704 m/s (true 12.31), Moon v_x 5.76e12 m/s; Earth-on-Moon: Earth +69 km/s, Moon -5.7e6 m/s.
  Pure mutual impulse (mu_t dv_t = -mu_p dv_p to 1e-5), so merge P/barycentre survive; 1.27e-12 = rounding of
  |mu_p dv_p| = 2.8e25 vs mu|v| = 1.6e21. Report (impact-speed, Q_diss, dL, regime) is garbage.
- Trigger: step < ulp(t)/2 ~ 6e-8 s at t ~ 8.2e8 s: r < ~80 m (Sun), ~1 m (Earth). Not 26-body specific.

**Why:** TOL-21 nearly passes under the defect (merge is invariant to internal impulse); Earth/Moon case passes at 1.8e-16
while kicked. Lesson: a conservation check on a momentum-weighted merge cannot detect corrupted pair states;
check relative velocity too.
**How to apply:** for overlap/merge tests, also assert impact-speed vs expected; keep TOL-21 unchanged.
Orchestrator validated (c) + domain extension; written as TOL-21b (tolerances.md, worktree agent-a7e9131e9963e8548, 2026-11-27).
Related: [[p6-answers-a1-a5]], [[p5b-code-review]].
