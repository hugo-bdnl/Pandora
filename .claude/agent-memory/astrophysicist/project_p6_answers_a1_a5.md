---
name: project-p6-answers-a1-a5
description: 2026-11-11 P6 physics answers A1-A5 (contact confirm slack = 8 ulp at 1e15 m, TOL-54; Roche R-1..R-4; survivor vs law target; impact mass gm/G*mass coupling; aim domain + forward check, TOL-24 measured)
metadata:
  type: project
---

Answers written 2026-11-11 in docs/physics (modele-dynamique § Confirmation + § Domaine du tir visé, impacts § Rôles et masse d'impact + § Règle sans état, tolerances TOL-24/TOL-54, validation § Lot P6).

- A1 confirmed: cut-vs-dense distance gap is pure coordinate rounding, <= 1.9 ulp(max|r|) (5.7e-5 m at 1 au, 0.125 m at 6000 au); integration part < 1.2e-7 m even for sun-grazers without limiter. 1 m = 8 ulp at |r| = 1e15 m. Plan's "order of TOL-37" justification was wrong. Bisection needs mid==lo stop (t ulp ~1e-6 s near 2176-2272).
- A2 modified: mu_rel = mu_P + mu_S,dyn (0 for test mass); contact predicted only if r.v<0 AND q<=R_P+R_S; entry also on GM/radius change events; test mass always S, eligible only if mu_S <= 0.1 mu_P.
- A3 modified: survivor precedence (primary, massive>test mass, mu, id) != law target (heavier body, gamma<=1); key impact-survivor-lighter.
- A5 modified: gm>0, else G*mass, else unknown — requires modify-body to couple mass<->gm on test masses (else user mass edit on Eros ignored).
- A4 modified: mutual v_lib, Gram-Schmidt fallback for e1, mandatory forward verification in sandbox (AimFailed), massive projectile domain mu_p <= 1e-4 mu_T; Moon needs v >= 1.5 v_lib (v_inf >= v_orb + v_esc,Earth(a) -> 1.44); clearance offset dt0 = 1e-3 R/(v sqrt(1-b^2)) <= 4.34 s for rho >= 500.

**Why:** probe was a scratch Rust crate depending on pandora-sim by path (not in repo) — fast (seconds), uses real production integrator; good pattern for future checks before code exists.
**How to apply:** when P6c1/P6d1/P6e1 land, rerun c1/e4/f1 against TOL-54/TOL-24; check iteration counts (unmeasured) and the forward-check cost (unmeasured). Related: [[project-p5b-code-review]], [[project-d21-implementation-review]].
