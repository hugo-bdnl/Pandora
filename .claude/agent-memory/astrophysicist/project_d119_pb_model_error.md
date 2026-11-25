---
name: d119-pb-model-error
description: D119 (2026-11-24) raccord C² seul retenu, P-B model error published (27 m to 806 m / 20 y), track (b) measured but fails D111 cost; TOL-72 B0 check is period-averaged only
metadata:
  type: project
---

D119 (owner, 2026-11-24): test masses see members under R_PB, barycentre beyond 1.25 R_PB (quintic C² blend); model error
published as information in precision-annoncee § 3/§ 8, not a test threshold. TOL-53 stays the step-error test (unchanged).

Dev numbers (b0-5-tol53.md, worst test mass +20 y, product vs members-always-seen): witness 27.3 m, Sun x1.5/1.75/2
367/794/806 m; case 3 Jupiter 0.5/1.5 R_PB 160.8/42.4 m, Saturn 198.1/104.5 m. Track (b) (far/ reports): 8.2/16.2/12.7/31.5 m,
case 3 2.6/2.0/4.1/9.2 m, but B0-5 time ratio x1.19-1.28 vs D111 x1.2 (raccord only x1.09-1.12) -> not retained.

**Why:** precision met by (b) but cost failed; owner chose publishing the error.
**How to apply:** TOL-72 "measured" in b0-far-accel.md (0.42-0.58 a_lim at R_PB) is the period-AVERAGED secular term
(farcheck.rs); the instantaneous TOL-72 quantity was measured on 2026-11-25 (b0_tol72.rs, margin 1.12; see [[b0-official-docs]]). Official B0 numbers equal the dev ones. § 5.3 heading renamed; old anchor kept via
`<a id>`. No informative TOL number created for the model error (open). Related: [[p5b-massive-events]], [[e12-physics-written]].
