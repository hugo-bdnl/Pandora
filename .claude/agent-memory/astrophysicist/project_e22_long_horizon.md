---
name: e22-long-horizon
description: 2026-12-24 measured errors of the current kernel vs DE441 up to +10 000 yr (measurements/e22-entree), causes proven by ablation or fit, costs, Horizons date limits
metadata:
  type: project
---

`measurements/e22-entree/LECTURE.md` replaces the extrapolations of options-e2.2.md § 7.2. Control at +100 yr = 4b optA to all digits.

- Horizons limits (2026-12-24): planets/Sun/Moon end 9999-12-30, Ceres/Pallas/Vesta (and other small bodies) 1599-12-11..2500-12-31.
  Trick for +10 000 yr: start at year -24 (no asteroids available, degrades the inner planets).
- Moon geocentric 6 207 km (+1000), 33 622 (+3000), ~251 000 (+10 000). Mean longitude fit: c2 = 12.5-12.8 "/cy2 = missing tide
  (13 expected); linear ~200 "/cy NOT identified. True-longitude fits are polluted by e/varpi: fit the MEAN longitude.
- Barycentric errors of Sun + inner planets = common drift of the simulated bodies' barycentre (0.61 km/yr), invisible on screen;
  heliocentric error is 17-117 km at +1000. Cause proven 2026-12-28: missing TNOs, see [[e22a-common-drift]]. Shape of Earth's orbit: use the EMB.
- Ceres/Pallas error = 13 missing asteroids (10 900 -> 551 km at +500). Neptune/Pluto (129 000 km at +3000) unexplained.
- Integrator (eps 1e-9 vs 1e-10): 1.2 km Moon, 0.17 km planets at +10 000. Cost 8 s/kyr without moons, 362 s (1 thread) / 202 s
  (5 threads) with 12 moons; the global never reads the moons, so accuracy needs no moon run.

**Why:** E2.2a (D178) needs tolerances and displayed accuracy up to ~10 000 yr; tiers there are a proposal.
**How to apply:** propose future TOL as heliocentric errors plus a separate barycentre drift check. See [[e22-options]],
[[project-e12-4b-bench-review]].
