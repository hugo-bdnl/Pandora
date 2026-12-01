---
name: e12-1d-m3-mars
description: 2026-12-01 lot 1d E1.2 - m3 TOL-68(b) cause (R_app cutoff + IAS15 eps1e-9 truncation, not a defect), values 0.01/0.1/1/10 m; Mars = DE441 barycentre 4 verified
metadata:
  type: project
---

m3 (commit 6bf173f, test e12_1d_tol68 vs BlockIntegrator): NOT a defect. Same-state force-law diff <= 6e-20 m/s2 under R_app
(same mu, J2+dJ2, J4+dJ4, pole bit-equal). Two contributions: (1) global zonal cut beyond 1.25 R_app (Jupiter R_app 1.300e11 m,
~2.5 Hill radii) while B0-3 block applies zonal everywhere: unbound Io (24.7 km/s) predicted 1.422 m at +365 d by double integral,
measured 1.426 (match at 1 %); (2) IAS15 eps 1e-9 truncation with different step sequences: bound case Io 2.81 m, Europa 0.61 m
at +1 yr (vs eps 1e-10 run: region 1.90, block 0.90 m), ~t^2. TOL-50 (0.1 m) was measured without short-period moons: never
apply it to Galileans. Test comment "8e-12 m/s2" is wrong (~3e-15). BlockIntegrator lacks the global zonal field (Moon 1.4e-9 m/s2).
Decision (b): TOL-68(b) 0.01/0.1/1/10 m at +1/30/100/365 d, P; domain: member leaves fast (>=10 km/s) or stays under R_app.
**Why:** owner-facing tolerances must reflect integrator truncation for moons, not the planet-only TOL-50.
**How to apply:** any cut/rebuild/reference test involving Galileans in the global expects ~m/yr at eps 1e-9.
Mars: 499 = DE441 state of 4 (w_P'=0), gap to 499@0 0.10-0.21 m / 3.3-3.9e-5 m/s; CA-102 Mars 0.0864 km, Earth 0.0500 km.
Scratch crate method: path deps to crates + copy of tests/e12_1d_common, cargo +1.99.0 --offline with copied Cargo.lock.
