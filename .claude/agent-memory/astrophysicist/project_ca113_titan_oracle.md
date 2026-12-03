---
name: ca113-titan-oracle
description: 2026-12-02 independent oracle of Titan falling on Saturn (CA-113 TOL-24): t_ref, model, ΔJ_n out-of-domain 1.43 s, Miranda Roche eligibility
metadata:
  type: project
---
CA-113 lune oracle (lot 1f passes 2-3, commits c6fa1c7 test, c67ac9f tools, cd8913d docs on feat/e1.2-1f).

- Scenario: t_e = T0+5 d = 820929600 s TDB, Titan given 3 km/s toward Saturn (radial, no tangential v). World t_c - t_e =
  162963.16823029518 s; oracle (tools/physics-lab/e12_1f_ca113_oracle.py, RK4 h=8/4/2/1 s, ~2.5 min/step set) t_ref - t_e =
  162963.16823019 ± 1e-8 s (spread 9e-9; roundoff dominates, Richardson meaningless). |Δ| = 1.05e-7 s < ulp(t) 1.19e-7.
  Trajectories agree to 0.8 mm; v_imp 34.18 km/s, latitude 0.38°.
- State extraction: crates/world/tests/e12_1f_ca113_oracle_extract.rs (#[ignore], prints f64 bits) -> e12_1f_ca113_state.txt.
  Titan state after event is bit-identical to intended payload (serde roundtrip OK); Saturn shifts by ulps (B recentring).
- Term effects on t_c (with minus without): tide -0.058 s, planet 1PN +0.0002, J4+ΔJ4 -1.44, ΔJ2+ΔJ4 -1.50 s.
- FINDING: folded-moon ΔJ_n (Saturn ΔJ4 = -1.02e-2 > J4) are exterior expansions (r > a_f) but applied to members at any r;
  a moon plunging inside Rhea's orbit gets a spurious force: contact 1.43 s early vs physical rings (elliptic-integral ring
  potential). Documented in lunes § 3.5, not fixed (option: cut ΔJ_n for r < 2 a_f), under TOL-24.
- Roche R-1 lune–lune: Galilean pairs ineligible (0.32-0.83), but Miranda vs Ariel/Umbriel/Titania/Oberon ELIGIBLE (0.018-0.049)
  — orchestrator wording "lune-lune inéligible" was wrong; path unmeasured.
- REBOUND is not installed (tools/oracle uses it, but import fails) -> stdlib-only oracles.
- python -I drops the script dir from sys.path: insert it explicitly to import sibling scripts.

**Why:** TOL-24 of CA-113 previously only measured the root search on the world's own dense output.
**How to apply:** if the subsystem force model changes (ΔJ_n cut, tide, pole), re-extract state and rerun the oracle; t_ref
must move by the ablation amounts above. Related: [[e12-1f-review]], [[e12-1b-j2-review]].
