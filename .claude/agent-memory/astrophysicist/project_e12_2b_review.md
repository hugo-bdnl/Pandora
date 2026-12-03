---
name: project-e12-2b-review
description: 2026-12-03 lot 2b E1.2 review — Saturn ring shadow NORTH on 2026-07-01 (Horizons detic->centric), osculating error ∝ flattening, TOL-70(b) f32 sun diff, TOL-77 (d)(e), exact a/c, planetocentric texture lat
metadata:
  type: project
---

Lot 2b (Saturn flattened + Saturn<->rings shadows), docs commit 5ba7ed6 on feat/e1.2-2b.

- Horizons quantities 14/15 give PLANETODETIC sub-lat; convert tan φc = (c/a)² tan φd. 2026-07-01: Sun -7.7068 detic = -6.284 centric,
  observer -11.025 = -9.008. Sun south of ring plane since 2025-05 -> ring shadow on NORTHERN hemisphere (B/A at +3.3..+8.1 deg centric).
- Osculating-circle error (silhouette centre outside the solar disc) scales with silhouette flattening: Earth 2e-6 at R_o 3.6 (Moon in
  Earth penumbra IS in that domain once Earth is an ellipsoid, lot 2c: condition added). Script tools/physics-lab/e12_2b_osculating_domain.py
  (main checkout, untracked). My Saturn numbers 4-14x below render-dev's.
- TOL-70(b) 1.25e-4 = GPU-only f32 `sun.xyz - x` at 1.42e12 m (ulp 1.31e5 m). Threshold kept 1e-4, fix = sun dir + distance in ShadowSet.
- TOL-77 (d) GPU/CPU ring transmission 1e-4, (e) 48 rays vs quadrature 1e-3 off-band / 5e-2 in edge band; must be replayed with shipped strip.
- Render must draw exact pck00011 a,c (volume-equal 60 272 km rejected). Texture latitude: planetocentric (SSS texture convention NOT VERIFIED,
  no hexagon on map). β (reduced) was used: 2.95 deg off.

- Pass 2 (aaea58b, docs 2086edb): TOL-70(b) sweep 9.94e-5 = f32 unit-direction floor (2^-24/θ☉ × slope 0.692 = 8.4e-5 at Saturn);
  same floor 1.7e-4 Uranus, 2.7e-4 Neptune, 3.5e-4 Pluto -> (b) threshold to arbitrate before lots 2c/2e. TOL-77(e) off-band 2.5e-3
  (shipped strip 1.9e-3, 48 rays kept, 96 = 2x cost). (d) 5.0e-6 shipped strip.

**Why:** owner rule: sourced physics; tolerances file owned by astrophysicist.
**How to apply:** lot 2c (other flattened planets, Earth ellipsoid shadow) must add the Earth-Moon TOL-70(a) point; check fix of TOL-70(b)
sweep and TOL-77(e) with real strip. Related: [[project-r2-render-review]], [[project-e12-1f-review]].
