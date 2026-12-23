---
name: e21-retrograde-stability
description: 2026-12-23 S-3..S-7 outside prograde (CRA section 6, TOL-87 cases F-I) - zones 39.2/150 deg, Quarles 2020/2021, Georgakarakos 2024, what is unpublished, traps
metadata:
  type: project
---
Rule written in creation-astres.md section 6 on 2026-12-23 (code proposed, not applied by me: check stability.rs).

- Zones: prograde cos i > sqrt(3/5); retrograde i >= 150 deg (stability still lowered up to ~150: Grishin 2017, Bhaskar & Perets 2024); Kozai between.
- S-5: Domingos 2006 = UPPER critical orbit (one phase), Quarles 2021 0.6684(1-1.236 e_p) = lower. Reproduced: 8/8 at 0.65 R_H, 6/8 at 0.75, 0/8 at 1.0. Domingos e_s term gives false alarms at e_s >= 0.6.
- S-6 retrograde: Quarles 2020 Table 4 (180 deg). Factor 1.5 for "surely unstable" is a convention. Its reprint of Holman-Wiegert has a typo (0.650 e^2 instead of 0.150).
- S-7: Georgakarakos 2024 eq. 10-12, all inclinations and e_p <= 0.8, 10 % margin. Too low for coplanar prograde circular (2.02 vs 2.39 a_b): keep Holman-Wiegert there.
- S-3 retrograde or inclined: no published formula for two massive planets -> "non évaluée".
- Grishin 2017 inclination fit unusable: Table 1 / eq. 16 differ by 3^(1/3), collisions with the planet ignored.
- Uranus moons are at ~98 deg: always "non évaluée" when Uranus is modified.

**Why:** the creator form shows TX-07 / TX-08 from these rules.
**How to apply:** checks in tools/physics-lab/e21_retrograde_stability.py [section]; the full set takes over an hour in pure Python, run one section. See [[e21-creator-code-review]].
