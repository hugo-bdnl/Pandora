---
name: e21-creator-code-review
description: 2026-12-23 E2.1 lot 1b-1 review - S-3 false alerts fixed by Petrovich 2015 guard, inner-star silence, apsis rule, sub-Earth envelope, axis azimuth kept, radius step 4
metadata:
  type: project
---
Review of `crates/content/src/creator/` (corrections described to physics-dev; check they landed before relying on them).

- S-3 (Barnes & Greenberg eq. 2) fails to p/a = 1 - e2^2 when m1 << m2: flagged Mars-Jupiter and 1 Mearth at 2.5 au. Hill criterion proves stability only, never instability. Guard: Petrovich 2015 (arXiv:1506.05464, read).
- 1 Msun put on a circular orbit inside Earth's orbit (0.05 to 0.8 au): Earth, keeping its velocity, is lost in 32/32 phases. S-7 must use elements about the PAIR barycentre (often unbound), never about the old host.
- Holman & Wiegert 1999 covers initially circular planets only: apsis rule -> "non évaluée".
- Lopez & Fortney m^-0.21 diverges below 1 Mearth: constant-density envelope (convention). 17-20 Mearth with x_g > 0.2 is extrapolated.
- Obliquity change keeps the current axis azimuth (osculating node is arbitrary for orbits placed at i = 0).
- Throughput exponent (1-e)^-0.4: matches the PRS23 step integral within 1.15x up to e = 0.9, 1.4x at 0.99, 2.6x at 0.999 (too slow estimate).

**Why:** these rules feed recorded games through create-body / modify-body.
**How to apply:** new criterion -> test it on the real planet pairs first (data/ephemeris/1980.json) and on m1 << m2. Scripts: tools/physics-lab/e21_*.py. See [[e21-creation-model]].
