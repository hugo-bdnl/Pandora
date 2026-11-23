---
name: e12-moons-options
description: 2026-11-23 E1.2 scoping (moons, J2, eclipses): REBOUND step counts/costs, J2 effects per moon, Horizons DE441/DE442 trap, IC and GM rules
metadata:
  type: project
---

E1.2 options study for the owner interview (2026-11-23, scratch scripts only, nothing in repo).

**Measured (REBOUND 5.2.2 IAS15 eps 1e-9 PRS23, Horizons T0 2026-01-01, planetocentric errors at +1 yr):**
- Steps/yr: R1 290; +Galileans/Titan/Triton/Charon 7402 (Io); +Phobos/Deimos 41092; +Saturn medium 13848 (Mimas); +Uranus 5 9271 (Miranda; without Miranda 7402). Flat cost vs R1 (unloaded): x36, x213, x103, x63, all x426. Hierarchical sub-systems (Sun + planet + moons): base x10-15 total, Mars x40, Saturn-7 x29, Uranus-5 x12. eps 1e-7: steps x0.52.
- Flat vs barycentre point mass (Newton): Jupiter barycentre 0.042 km @1 yr, 3.6 km @10 yr; Saturn 0.55 km @10 yr. DE440 itself integrates system barycentres (Park 2021 sec. 3.1, verified in PDF).
- No J2: Io 594 000 km/yr. J2+J4 needed for Jupiter/Saturn (Io 140, Europa 24, Ganymede 0.9, Callisto 11; Mimas 952, Titan 117 full system); J6 no gain. Triton 6.8 (J2), Charon 2.3 (no J2), Uranus 0.4-14 with URA182 J2 3.509e-3.
- Earth J2 on the Moon: 13.6->3.9 km @1 yr, 175->39 @10 yr, 1537->398 km @100 yr (T0 1976). Cheap, big win.
- Titan alone: 483 km/yr; with interior-moon effective dJ2 = sum (mu_i/mu)(a_i/R)^2/2 = 2.08e-4: 161.

**Traps found (verify before reuse):**
- Horizons SSB vectors of 799/899 (ura184/nep098, fitted on DE442) differ from DE441 barycentres 7/8 by 1141-2346 km / 336-540 km. Use CENTER=500@b relative vectors + DE441 barycentre.
- URA184 .cmt lists J702 = 4.036e-3 but Horizons ura184 states fit J2 = 3.509e-3 (URA182); unresolved.
- Mars IAU 2015 pole needs long-period terms (0.419 deg RA, 1.591 deg Dec): truncated pole is 1.5 deg off. Phobos still ~3000 km/yr off with J2 (cause open).
- IC rule: planet_eff = planet + interior omitted moons (GM and state); exterior omitted moons dropped; pair barycentre = DE441 barycentre in pos AND vel (Neptune without Proteus reflex: 94 km/yr drift; Pluto wrong construction 195 vs 2.3 km).
- D61 pair term gives dt_max 4 d with Io -> needs revision for moons.

**How to apply:** start any E1.2 physics work from these numbers; re-measure on Pandora (they are oracle values). Related: [[dt-max-d61]], [[ephemeris-sources]].
