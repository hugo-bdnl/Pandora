---
name: e23-visual-effects
description: 2026-12-27 effets-visuels.md validated, TOL-100..105 - compact-star supernova light calibrated on SN 1987A, KW09 typos, event data to record (PO-11)
metadata:
  type: project
---

`docs/physics/effets-visuels.md`, script `tools/physics-lab/e23_effects.py`.

- Kasen & Woosley 2009 eq. 11 is misprinted: X_He normalised to 0.33, duration exponent is -1/2 (corrected in Sukhbold 2016 eq. 16, checked on Table 2). Use Sukhbold eq. 15/17/19.
- E2.2a stars are compact: Chatzopoulos 2012 eq. 3, kappa 0.020 m2/kg calibrated on SN 1987A only (worst 0.25 dex), Ni 0.05 Msun is a convention (x17 down, x3 up). Valenti 2008 eq. A3 is 5/3 too large.
- Animation energy 0.7e44 J; EVA 2.03e44 J is an upper bound, for received energy only.
- Orbit gap at debris arrival = 3 G Mej^2/(20 E), independent of distance.
- Malamud & Perets in q/a_fluide: 0.76 partial, 0.38 full, 0.076 violent.
- Unpublished: flash duration vs size (factor ~100), cooling law of a reformed planet.

**Why:** E2.3 draws from the event alone.
**How to apply:** in A3a/A4a reviews, check the § 7 fields are written at t_e; impact events lack them too. See [[e22a-events-model]].
