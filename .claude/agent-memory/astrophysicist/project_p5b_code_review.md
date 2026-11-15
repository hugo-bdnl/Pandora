---
name: p5b-code-review
description: 2026-11-05 P5b code review - dt_max rule fails TOL-53 off the single t_e, 696 m REBOUND gap explained by frame rounding, REBOUND 5.2.2 epsilon API verified, Apophis cut sensitivity
metadata:
  type: project
---

Review of uncommitted P5b (branch feat/e1.1-systeme-solaire, base 3acfbbf). All announced numbers reproduced; code path OK.

- **dt_max rule of § 6.3 is wrong**: Mercury's post-event state depends on t_e phase, T16 tests one t_e. Sun x1.5 99.5 m, x1.75 734.6 m, x2 44.4 m at +20 yr (TOL-53 = 40 m). Pericentre factor `min(1, ((1-e)/(1-0.2056))^1.5)` fixes it: worst 0.69 m on 48 cases (f 0.75-2, 8 phases 11 d apart).
- Rule also blind to heavy pairs not involving the primary (Moon x81/x1000: 32 j, 127 / 90 m). Forcing is quadrupolar, scaling mu_red a^2.
- **696 m explained**: rounding at |r| = 9.3e13 m (ulp 1.6 cm) on the Earth-Moon vector. In a rest frame Pandora/REBOUND agree to 0.024-0.24 m. Ensemble of 25 k-ulp starts: 44 / 453 / 1915 m (min/med/max), 2 of 25 above 1 km. So T9 rmsun +100 yr is a lottery, and § 3 "gain nul" is false for bound pairs (recentring still refused: EF-20).
- Pandora noisier than REBOUND in that regime (~600-800 m vs 70-125 m against same reference): cause not established.
- REBOUND 5.2.2 API VERIFIED: `sim.integrator.epsilon`, `.adaptive_mode` ('PRS23'), `.min_dt`; class IntegratorConfiguration. Default 1e-9; explicit set gives identical bits, 1e-10 differs. Install: pip wheel in a scratch venv works (`--only-binary=:all:`).
- Apophis real sample: neutral cut 58-160 m at +10 yr, 1 ulp x 36-52 m, eps 1e-11 0.6-0.9 m, nominal 32 j vs 1 j 62.9 m. Cut IS measurable for it (x100 above eps floor). TOL-50/TOL-53 need an explicit no-encounter domain.
- Tool gotchas: probes run fast (10 yr, 54 objects ~1 s); tar `--exclude=./x` did not exclude; shell function named `run` swallowed output; heredocs with apostrophes fail, use Write.

**Why:** a tolerance measured at a single event time hides phase dependence; same trap as integer-period comparison.
**How to apply:** any rule evaluated on an instantaneous osculating state must be swept over the orbital phase of the driver. See [[p5b-massive-events]].
