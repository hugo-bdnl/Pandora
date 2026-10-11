# Asset licences

Every asset under `assets/` is listed here before use (CLAUDE.md, project rules). One row per file.

## Textures (prototype R0, spec 001)

- **Origin**: Solar System Scope, https://www.solarsystemscope.com/textures/ , via the owner's local library
  `C:\Users\Hugo\Documents\TRIED\POO\Projet-POO\frontend\public\textures\` (files dated 2026-05-19).
- **Licence**: Creative Commons Attribution 4.0 International (CC BY 4.0), https://creativecommons.org/licenses/by/4.0/
  Licence statement on the source page, checked 2026-10-11: "Distributed under Attribution 4.0 International
  license ... You may use, adapt, and share these textures for any purpose, even commercially."
- **Attribution to display in the public app (R1)**: "Planet and star textures: Solar System Scope
  (solarsystemscope.com), CC BY 4.0. Resized and re-encoded." The page does not prescribe a wording.
- **Modifications**: the owner's library holds lossy WebP re-encodes (and, for the files named `*_4k`, 4096x2048
  downscales of the originals' 8K versions). Copied unchanged from that library, only renamed to state the
  resolution. Per-file upstream provenance (NASA mission data behind some maps) is not recorded in the
  library: **not verified**; the CC BY 4.0 statement of the distributor is what is relied upon.
- **Not verified**: the library does not say whether `stars_8k.webp` is aligned to ICRF; it is a
  stand-in for the catalogue-based star field planned for R1 and is not astrometrically accurate.

| File | Content | Size (px) | Source name in library | Licence |
|---|---|---|---|---|
| `textures/sun_2k.webp` | Sun surface colour | 2048x1024 | `planets/sun.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/mercury_2k.webp` | Mercury | 2048x1024 | `planets/mercury.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/venus_surface_2k.webp` | Venus surface (no cloud layer available) | 2048x1024 | `planets/venus_surface.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/earth_day_4k.webp` | Earth day map | 4096x2048 | `planets/8k/8k_earth_daymap.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/earth_night_4k.webp` | Earth night lights | 4096x2048 | `planets/8k/8k_earth_nightmap.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/earth_normal_2k.webp` | Earth normal map | 2048x1024 | `earth_normal.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/earth_specular_2k.webp` | Earth specular (ocean mask) | 2048x1024 | `earth_specular.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/mars_4k.webp` | Mars | 4096x2048 | `planets/8k/8k_mars.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/jupiter_4k.webp` | Jupiter | 4096x2048 | `planets/8k/8k_jupiter.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/saturn_4k.webp` | Saturn | 4096x2048 | `planets/8k/8k_saturn.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/saturn_ring_alpha_4k.webp` | Saturn rings, radial strip with alpha | 4092x250 | `planets/8k/8k_saturn_ring_alpha.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/uranus_2k.webp` | Uranus | 2048x1024 | `planets/uranus.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/neptune_2k.webp` | Neptune | 2048x1024 | `planets/neptune.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/moon_4k.webp` | Moon | 4096x2048 | `moons/8k_moon.webp` | CC BY 4.0 (Solar System Scope) |
| `textures/stars_8k.webp` | Star field (equirectangular) | 8192x4096 | `8k_stars.webp` | CC BY 4.0 (Solar System Scope) |

Ceres, Vesta, Pallas and Pluto have no texture in the library: they are rendered with a flat grey albedo
(prototype only). Earth clouds and Venus atmosphere are not available (gap listed in the
`celestial-data-sources` skill) and are not rendered.

## Numerical data embedded in render code

Not assets, but sourced constants used by `src/render/body-catalog.ts` and the fake Worker:
JPL planetary physical parameters (mean radii, sidereal rotation periods), https://ssd.jpl.nasa.gov/planets/phys_par.html ;
NASA NSSDC planetary fact sheet (obliquity to orbit), https://nssdc.gsfc.nasa.gov/planetary/factsheet/ ;
JPL approximate positions Table 1 (Standish), https://ssd.jpl.nasa.gov/planets/approx_pos.html
(all retrieved 2026-10-11). Public NASA/JPL data.
