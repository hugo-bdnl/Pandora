---
name: e12-1b-j2-review
description: 2026-11-28 lot 1b (J2/J4) physics review — Horizons Earth-J2 evidence (EOBL header), Giorgini 2008 Table 8, Apophis direct/indirect J2 split, ulp floor, TOL-48 changed
metadata:
  type: project
---

Lot 1b d'E1.2 review (branch feat/e1.2-1b, b373896), read-only, 2026-11-28.

**Verified OK:** forces_zonal formula/signs (grad of U=-(mu/r)ΣJn(R/r)^n Pn), reaction -(gm_i/gm_P_integrated) a_i (correct for Σgm v; doc writes μ_P, ambiguous), mu = gm - folded (planet alone, right GM for J_n at R_ref), ΔJ members only, R_app/a_lim/quintic. All 8 poles in subsystems.json == pck00011 (Mars: angles 11-26 re-indexed from 0, triples with MAX_PHASE_DEGREE=2). Mercury/Venus J2 = sqrt5*|C20| checked. R_app: Earth 0.0320 au, Mars 0.0155, Mercury 0.0045, Venus 0.0075, Jupiter 0.869, Saturn 0.606, Uranus 0.168, Neptune 0.173.

**Horizons small-body model and Earth J2:** Apophis header (API, 2026-11-27, JPL#220): "Non-default Earth gravity model: EOBL_LIM= 1.000 au, EOBL_MOD = 2x0 (J2 only)". Other objects show no line: default model NOT VERIFIED from documentation (manual has no EOBL text), but empirically includes J2 near Earth: 308635 TOL-48 day 16.9 m -> <0.05 m with J2; 153814 +10 yr 265 -> 42 km; Apophis 2029-04-13->14 580 m -> 0.044 m (dev replay, measurements/e12-1b/tol48-fenetres-*.csv; my 2-body+J2 estimate of the J2 shift that day: 584 m). My first report said '<244 m': that was only the bound from the worst ratio (252P) — read per-object CSV before quoting.
Giorgini et al. 2008, Icarus 193:1-19, doi:10.1016/j.icarus.2007.09.012, Table 8: J2-only vs point mass, Apophis 2036-04-13: 18 887 km (PDF read).

**Apophis +10 yr (2026-07-02 -> 2036-07-02) J2 effect 5 423 km explained:** restricted Sun+Earth+Moon+Apophis model (scratch apo_indirect.py): direct J2 on Apophis 19 317 km, indirect (Earth moved 0.645 km by J2 on Moon by 2029-04-10, keyhole amplification ~5.7e-5 m/s per m of r_p) 24 690 km, net 5 379 km (0.8 % from Pandora). Apophis post-2029 = chaotic-sensitive, not a precision metric.

**Docs updated 2026-11-28 (no commit, orchestrator commits):** tolerances.md TOL-48 Mesuré + version line; lunes § 3.3 reaction on mu_P', § 3.7 pole rate (Earth 2.7e-7, Neptune 2.2e-7 rad/d), § 5.2 Horizons J2 status.

**Lessons:** "+1 yr median 3.052e-5 m" = 2^-15 m = 1 ulp at 1-2 au (numerical floor). "98 closer / 98 farther" is noise when J2 effect << other model errors; stratify by effect/error. CA-114(b) TOL-38/40/40b identical is expected (windows exclude <0.05 au) but TOL-48 changed: report it. The CA-114(b) log lived only in scratchpad (closure-j2.log).

Related: [[p4b-doc-review]], [[e12-physics-written]], [[ephemeris-sources]].
