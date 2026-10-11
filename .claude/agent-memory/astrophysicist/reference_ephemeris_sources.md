---
name: reference-ephemeris-sources
description: Verified facts (2026-10-11) on DE440/DE441 spans, kernel sizes, perturber set, and IAS15 reference
metadata:
  type: reference
---

Verified 2026-10-11:
- DE440 span 1549-12-31 to 2650-01-25; DE441 -13200 to +17191 (https://ssd.jpl.nasa.gov/planets/eph_export.html).
  DE441 planets agree with DE440 to < 1 m over DE440 span; Moon differs ~10 m along-track at 100 yr, grows quadratically.
- NAIF kernel sizes: de440.bsp 114 MB, de440s.bsp 31 MB, de441 2 x 1.5 GB
  (https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/).
- DE440 model (Park et al. 2021, AJ 161:105, doi:10.3847/1538-3881/abd414): Sun, 8 planetary barycentres, Moon,
  Pluto barycentre, 343 asteroids (~90% belt mass), 30 KBOs + 36-point KBO ring; PPN beta=gamma=1; solar J2;
  Earth/Moon figure and tides. Integrated in TDB, ICRF3-tied.
- IAS15: Rein & Spiegel 2015, MNRAS 446, 1424 (arXiv:1409.4779): error follows Brouwer's law over 1e9 orbits.

Still NOT VERIFIED in-session: Mercury 1PN ~43"/century figure (compute from formula + IAU GM instead).
See [[physics-scope-r1]] once decided.
