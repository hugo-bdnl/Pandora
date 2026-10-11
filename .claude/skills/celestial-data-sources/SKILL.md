---
name: celestial-data-sources
description: Where to get authoritative data and assets for the Solar System simulator - ephemerides, physical constants, rotation models, small bodies, star catalogues, planet textures - and the owner's local texture library to check first. Use before fetching any data, constant or texture.
user-invocable: false
---

# Data and asset sources

Before using any source: verify the URL still works, record the exact version or retrieval date, and
for assets record the licence in `assets/LICENSES.md`. Primary sources beat secondary ones.

## Ephemerides and orbital state

- JPL Horizons API (state vectors, any body, any epoch): https://ssd.jpl.nasa.gov/api/horizons.api
- JPL planetary ephemerides DE440 / DE441 (Park et al. 2021, AJ 161:105) and NAIF SPICE kernels:
  https://naif.jpl.nasa.gov/naif/data.html
- JPL Small-Body Database API (asteroids, comets, impactor candidates): https://ssd-api.jpl.nasa.gov/

## Physical constants and parameters

- JPL planetary physical parameters (GM, radii, density): https://ssd.jpl.nasa.gov/planets/phys_par.html
- JPL satellite physical parameters: https://ssd.jpl.nasa.gov/sats/phys_par/
- IAU 2015 Resolution B3 nominal values; IAU WGCCRE report (Archinal et al. 2018) for rotation models,
  pole orientation and prime meridians.
- NASA NSSDC planetary fact sheets (secondary, convenient cross-check):
  https://nssdc.gsfc.nasa.gov/planetary/factsheet/

## Textures and imagery

**Check the owner's local library first**: `C:\Users\Hugo\Documents\TRIED\POO\Projet-POO\frontend\public\textures\`
(Solar System Scope, CC BY 4.0, per that project's `docs/Plan-V2.md`; attribution required).

| Available locally | Gaps to fill from the sources below |
|---|---|
| 8K: Sun, Mercury, Venus surface, Earth day + night, Mars, Jupiter, Saturn + ring alpha, Moon | Uranus, Neptune (only 2K locally) |
| Earth normal + specular maps | Earth clouds, Venus atmosphere |
| 18 moons (Galileans, Saturnian, Uranian, Triton, Phobos, Deimos) | Height / normal maps for Moon and Mars |
| 8K starfield, Milky Way | Star field from a real catalogue, if required by the spec |
| Rover models `Curiosity.glb`, `Perseverance.glb`, `Spirit_and_Opportunity.glb` | Licence of the .glb files is undocumented: verify before use |

Online sources:
- Solar System Scope textures (CC BY 4.0): https://www.solarsystemscope.com/textures/
- NASA Scientific Visualization Studio (CGI Moon Kit, Blue Marble, Black Marble, Deep Star Maps):
  https://svs.gsfc.nasa.gov/
- USGS Astrogeology (global mosaics and DEMs): https://astrogeology.usgs.gov/search
- NASA 3D Resources (models): https://science.nasa.gov/3d-resources/

NASA imagery is generally not copyrighted but has usage guidelines (no implied endorsement, logo rules);
third-party images on NASA sites can carry their own licence. Check each asset.

## Star catalogues

- Hipparcos / Tycho-2, Yale Bright Star Catalogue, Gaia DR3 (via the ESA archive) for positions,
  magnitudes and colour indices.
