---
name: e12-physics-written
description: 2026-11-23 E1.2 physics written (lunes-et-aplatissement.md, ombres-eclipses.md, TOL-60..79); key oracle findings (moon figure + planet 1PN, URA182 J2, Miranda), decisions, open items
metadata:
  type: project
---

E1.2 physics docs written 2026-11-23 (no commit): new `docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`;
edits to constantes, tolerances (TOL-60..79, 60-73 numbered as spec 004 § 8.0), validation (E1.2 section), § 6.3 of
evenements-corps-massifs.md (D110 text + TOL-53 replay), precision-annoncee § 8, README, modele-dynamique pointer.

**Oracle findings (REBOUND, T0 2026, planetocentric, +1/+10 yr):**
- Galileans need moon own-figure radial term `3 mu_P R_s^2 (J2_s/2 + 3 C22_s)/r^4` (JUP365 S#RADEQ/J2/C22) + Jupiter 1PN:
  Io 140/1275 -> 6.7/9.4 km; Europa 2.4/18.9, Ganymede 1.8/14.1, Callisto 9.3/93.9. Same term for the Moon makes it worse (libration).
- URA184 J2 4.036e-3 belongs to the inner-moon "rocks" fit; major moons use URA182.21 J2 3.509e-3. Miranda then 13.8 km/yr:
  D99 "unexplained" Miranda error was the wrong J2. Without Miranda Ariel 447/2296 km; folding Miranda as dJ2 makes it worse (570/3524)
  -> fold dJn only if a_f <= 0.5 r_min. Owner decided D112 (2026-11-23): Miranda is the 12th moon (Uranus 9 275 steps/yr, then the most steps of any subsystem); D113: Earth J2 on test masses, R_app 4.79e6 km, TOL-38..40b/48 replayed.
- Titan residual 161/1558 km unexplained (not Iapetus: 178; not SAT441 pole).
- Planet GM must be the satellite-ephemeris GM (DE440 GM5 minus moons: Io ~100-200 km/10 yr). Global GM_B = sum of simulated GMs.
- Io shadow transit 2026-01-13 03:11-05:27 TDB at Jupiter, cross-checked vs astronomy.com within 1 min. Charon shadow on Pluto 1988-01-07 01:20 TDB (not cross-checked).

**Open / to verify:** limb darkening primary source (Allen via Wikipedia), Neckel & Labs coefficients, Garcia-Munoz copper-Moon content,
Hamilton & Burns f_H, Horizons small-body force model has Earth J2?, Eberly method ref. Satellite mean elements page (ssd.jpl.nasa.gov/sats/elem)
was not fetched (web limit): don't reuse calc_e12.py semi-major axes for fold/drop without checking.

**How to apply:** B0 re-measures all oracle numbers; reuse scripts in the session scratchpad e12/ (model.py, exp_fig.py, io_shadow.py, geom.py, calc_e12.py).
Related: [[e12-moons-options]], [[dt-max-d61]], [[ephemeris-sources]].
