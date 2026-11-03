---
name: p3-testmass-review
description: 2026-10-29 review of lot P3 (native decoupled test masses): rules valid, reproduced TOL numbers, TOL-35b start-state gap, TOL-39 blocked by missing NG params in index.json, ADR-0009 rule 6 wording
metadata:
  type: project
---

P3 review (2026-10-29, branch feat/e1.1-systeme-solaire, uncommitted). Verdict: physically valid for commit; CA-26 proof has 2 reserves.

- Reproduced (release): TOL-16 1.69e-11, TOL-17 2.61e-10, TOL-18 1.09e-13, TOL-37 0.088 m, TOL-35 1.10 m @100 yr (40 TM),
  1.01 m @20 yr with non-aligned hard sync, TOL-35b <= 0.027 m (7 encounters), TOL-40 0.80 km (3122 backward 365 d),
  13.16 substeps/yr/TM, 27.7 evals/substep. p3 sim tests ~9 s, world p3 ~1 s in release.
- Reserve 1: TOL-35b particles start 0.05 au from target with trial step -> never at natural step >= 16 d (doc § 7);
  aliasing case untested. Fix: generate start by backward propagation >= 96 d on test-mass path, add E5 Vesta 0.001 au.
- Reserve 2: TOL-39 not testable: index.json has only bool `nongravitational`; need A1-A3, AMRAT, ALN/NK/NM/R0 stored.
  Offline: 2P (K273/24) A1=1.03e-10, A2=3.24e-12 au/d^2 (SBDB 2026-10-29); 2P perihelion 32-d bounds 77-258 km vs 66.3 km measured.
  1P JPL#75 A1=4.887e-10 A2=1.555e-10; Apophis JPL#220 A1=5e-13 A2=-2.90e-14 ALN=1 NM=2 R0=1.
- ADR-0009 rule 6 says all TMs cut at any event; physics § 3 (no cut for TM events) is what P3 implements -> ADR wording to fix.
- Surface rule: limiter excludes primary, Sun entry undetected until P6.
- Docs written: pas-decouples § 8.1, tolerances Mesuré columns, donnees "Propagation à T0" (TOL-39 data requirement).

**Why:** P5/P6 will build on this; TOL-39 and TOL-35b reserves gate "CA-26 proven".
**How to apply:** when reviewing P5/P6 or data recipe changes, check these reserves were lifted. See [[p2-data-review]], [[d21-implementation-review]].
