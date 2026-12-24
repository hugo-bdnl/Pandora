---
name: d165-companion-star-dt
description: 2026-12-24 D165 close created star - ignoring eccentric pairs + 4 d cap FAILS (km-scale at 5/10 au), replaced by per-substep local pair cap from the ring; TOL-53b normalised criterion; proven numbers and probe traps
metadata:
  type: project
---

D165 (owner): relax D61 `dt_max` near a created star. Written in evenements-corps-massifs.md § 6.4 / § 10.2 (T19), TOL-53b; code not applied (physics-dev).

- Owner's simple track (skip pairs e > 0.95, cap 4 d) fails: regular orbits off by 660 m (10 au), 890 m normalised (5 au), 150 km at 32 d. Giant planet deflected by the star = kink invisible to PRS23.
- Rule kept: companion = non-primary body with GM >= 0.08 Msun; F(e) = 1 at the event; local cap = D61 term of a CIRCULAR orbit at the current separation, min over the ring polynomials in the substep's grid cell; 4 d cap if companion q <= 5.5 au is COST only (each impact replays a block).
- Without the companion gate nothing changes; E1.2 / E2.1 reference / tight bit-identical over 2 yr with 1e4 masses (planet 1 margin 3.9 %).
- Star at 2-5 au: raw 40 m at 20 yr impossible (1/8 d vs 1/16 d already differ > 40 m for 21 % / 7 %). TOL-53b divides by amplification relative to the no-star scene. 10 and 30 au satisfy raw TOL-53.
- At 2 au planets fall on the star within ~1-2 yr: no contact-free phase exists, merge in the probe.

**Why:** the osculating pair at t_e is often not isolated (Earth-star a = 10 au) or its pericentre is under the stellar surface.
**How to apply:** probe trap: `propagate_exact_to` over several blocks breaks a per-block table (404 m artefact), advance block by block first. Not measured: moons/zonal/R_PB blend, dissolved systems near the star, star masses other than 1 Msun. See [[dt-max-d61]], [[b0-tol53-analysis]].
