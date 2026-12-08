# Credits and licences

Every asset and data file shipped with the application is listed here (author, source, licence, link). One table per
source family; the first column gives the repository-root path of the files (globs allowed).

## Credits

- Planet and star textures: Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded.
- Earth imagery: NASA Earth Observatory (Blue Marble: Next Generation, Black Marble).
- Moon: NASA's Scientific Visualization Studio (CGI Moon Kit; Ernie Wright, Noah Petro).
- Pluto, Ceres, Vesta: USGS Astrogeology Science Center; NASA/JHUAPL/SwRI/LPI (Pluto), NASA/JPL-Caltech/UCLA/MPS/DLR/IDA (Ceres, Vesta).
- Gaia: This work has made use of data from the European Space Agency (ESA) mission Gaia (https://www.cosmos.esa.int/gaia),
  processed by the Gaia Data Processing and Analysis Consortium (DPAC, https://www.cosmos.esa.int/web/gaia/dpac/consortium).
  Funding for the DPAC has been provided by national institutions, in particular the institutions participating in the Gaia
  Multilateral Agreement. (Gaia Collaboration, Vallenari et al. 2023, A&A, doi:10.1051/0004-6361/202243940; Gaia
  Collaboration 2016, A&A, doi:10.1051/0004-6361/201629272.)
- Hipparcos: Credit: ESA (ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200).
- Ephemerides, planetary constants and small-body data: NASA/JPL Solar System Dynamics (Horizons, Small-Body Database,
  DE440/DE441: Park, Folkner, Williams, Boggs 2021, AJ 161:105, doi:10.3847/1538-3881/abd414).
- This application is not endorsed by NASA.

## Native textures (`assets/textures/*.ktx2`)

Generated outside git by `tools/textures/build_textures.py` from the sources below (URL, SHA-256 and transformation of each
original: `tools/textures/manifest.json`). Checked 2026-10-29, and 2026-11-03 for the originals. Common transformation:
resizing, BC7 sRGB encoding with mips (project encoder `tools/textures/bc7_mode6.py`).

- **Origin**: NASA Earth Observatory, NASA SVS, USGS Astrogeology Science Center and Solar System Scope, per row.
- **Licence**: per row. NASA media: no copyright in the United States, NASA guidelines
  (https://www.nasa.gov/nasa-brand-center/images-and-media/), no formal licence. USGS Astropedia: "Access constraints: None;
  Use constraint: Please cite authors". Solar System Scope: CC BY 4.0, https://creativecommons.org/licenses/by/4.0/
  (statement on the source page, checked 2026-10-11: "Distributed under Attribution 4.0 International license ... You may use,
  adapt, and share these textures for any purpose, even commercially."; the page does not prescribe an attribution wording).
- **Modifications**: resized, re-encoded to BC7 with mips. Pluto and Ceres rolled by 180 degrees in longitude (PDS label:
  0-360 E); Pluto south filled with the mean value; Pluto, Ceres and Vesta given a provisional constant tint (not sourced,
  no albedo calibration); Black Marble stretched to 13 500 x 6 750 (not sampled before R2); Earth split in 2 tiles of 10 800 px.
- **Not verified**: the status of NASA media outside the United States; per-file upstream provenance of the Solar System
  Scope maps (NASA mission data behind some of them); Pluto, Ceres and Vesta tints and albedos are provisional.
- Exceptions to the 4 096 px target (CA-61): Uranus and Neptune (2K, no finer free source); Pallas (plain sphere, no free global
  map). The "8k_" Sun, Jupiter and Saturn files from Solar System Scope are in fact 4 096 px.

| File | Source (link) and transformation | Credit | Licence |
|---|---|---|---|
| `assets/textures/earth.ktx2` | NASA Blue Marble: Next Generation, January 2004, https://eoimages.gsfc.nasa.gov/images/imagerecords/73000/73938/world.200401.3x21600x10800.jpg ; 2 tiles of 10 800 px | NASA Earth Observatory (Reto Stöckli) | NASA media, no copyright in the US (https://www.nasa.gov/nasa-brand-center/images-and-media/); status outside the US not verified |
| `assets/textures/earth_night.ktx2` | NASA Black Marble 2016 3 km, https://eoimages.gsfc.nasa.gov/images/imagerecords/144000/144898/BlackMarble_2016_3km.jpg ; stretched to 13 500 x 6 750, not used before R2 | NASA Earth Observatory (the page gives no explicit credit) | NASA media, no copyright in the US (https://www.nasa.gov/nasa-brand-center/images-and-media/); status outside the US not verified |
| `assets/textures/moon.ktx2` | NASA SVS CGI Moon Kit no. 4720, `lroc_color_poles_8k.tif`, https://svs.gsfc.nasa.gov/4720 ; colours "optimised for aesthetics, not science" | NASA's Scientific Visualization Studio; Ernie Wright (USRA), Noah Petro (NASA/GSFC) | NASA guidelines (no formal licence), https://www.nasa.gov/nasa-brand-center/images-and-media/ |
| `assets/textures/pluto.ktx2` | New Horizons LORRI-MVIC 300 m, https://astrogeology.usgs.gov/search/map/pluto_new_horizons_lorri_mvic_global_mosaic_300m ; 8 192 x 4 096, rolled 180 degrees, provisional tint, south filled | NASA/JHUAPL/SwRI/LPI (New Horizons Team); USGS Astrogeology Science Center | USGS Astropedia: "Access constraints: None; Use constraint: Please cite authors" |
| `assets/textures/vesta.ktx2` | Vesta Dawn FC HAMO 60 m, https://astrogeology.usgs.gov/search/map/vesta_dawn_fc_hamo_global_mosaic_60m ; 8 192 x 4 096, provisional tint | NASA/JPL-Caltech/UCLA/MPS/DLR/IDA; USGS Astrogeology Science Center | USGS Astropedia: "Access constraints: None; Use constraint: Please cite authors" |
| `assets/textures/ceres.ktx2` | Ceres Dawn FC DLR global 20 ppd (Oct 2015), https://planetarymaps.usgs.gov/mosaic/Ceres_Dawn_FC_DLR_global_20ppd_Oct2015.tif (`.lbl` label at the same path; page: https://astrogeology.usgs.gov/search/map/ceres_dawn_fc_global_mosaic_400m) ; 7 384 x 3 692 (native 7 383 x 3 691), rolled 180 degrees, provisional tint | NASA/JPL-Caltech/UCLA/MPS/DLR/IDA; DLR (T. Roatsch, Dawn Team); USGS Astrogeology Science Center | USGS Astropedia: "Access constraints: None; Use constraint: Please cite authors" |
| `assets/textures/sun.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_sun.jpg` (actually 4 096 px), downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `assets/textures/mercury.ktx2` | Solar System Scope ; original `8k_mercury.jpg`, 8 192 px, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/venus.ktx2` | Solar System Scope ; original `4k_venus_atmosphere.jpg`, 4 096 px, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/mars.ktx2` | Solar System Scope ; original `8k_mars.jpg`, 8 192 px, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/jupiter.ktx2` | Solar System Scope ; original `8k_jupiter.jpg` (actually 4 096 px), downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/saturn.ktx2` | Solar System Scope ; original `8k_saturn.jpg` (actually 4 096 px), downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/saturn_rings.ktx2` | Solar System Scope ; original `8k_saturn_ring_alpha.png`, 8 192 x 500, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/uranus.ktx2` | Solar System Scope ; original `2k_uranus.jpg`, 2 048 px, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |
| `assets/textures/neptune.ktx2` | Solar System Scope ; original `2k_neptune.jpg`, 2 048 px, downloaded manually by the owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 |

## Star catalogue (`data/stars/`)

- **Origin**: Gaia DR3 (table `gaiadr3.gaia_source`, G <= 10) and Hipparcos 1997 (ESA SP-1200, table `public.hipparcos` of the
  ESA Gaia archive), both read from https://gea.esac.esa.int/archive/ on 2026-11-15. Exact queries, counts and SHA-256:
  `data/stars/stars.json`; build tool: `tools/data/stars.py`.
- **Licence**: CC BY-NC 3.0 IGO, https://creativecommons.org/licenses/by-nc/3.0/igo/ for both
  (Gaia: https://www.cosmos.esa.int/web/gaia-users/license, Hipparcos: https://www.cosmos.esa.int/web/hipparcos/catalogues).
  Accepted for a personal project with private code (D31); to be re-examined if a commercial distribution appears.
- **Attribution to display**: see Credits (Gaia and Hipparcos wording above).
- **Modifications**: Gaia subsample G <= 10; Hipparcos complement (V <= 10) merged by position at 3 arcsec (rules of
  `docs/physics/catalogue-etoiles.md` § 4); Hipparcos positions propagated from J1991.25 to J2016.0; Johnson V computed from G and
  BP - RP (Gaia DR3 documentation § 5.5.1, Table 5.9); distances 1/parallax or bin median; sorted by V; packed in binary.
- **Not verified**: Hipparcos was read from the ESA copy in the Gaia archive because CDS TAPVizieR did not answer on 2026-11-15
  (same counts as `I/239/hip_main`).

| File | Content | Licence |
|---|---|---|
| `data/stars/stars.bin` | 482 408 stars (479 830 Gaia DR3, 2 578 Hipparcos 1997), 27 014 976 bytes, SHA-256 50289ad464f52de2a6ba14eea51e592e9c9e711c3dea45f0bf51f5cfcbd4cca5 | CC BY-NC 3.0 IGO (ESA) |
| `data/stars/stars.json` | Provenance: queries, dates, counts, relations, SHA-256 | CC BY-NC 3.0 IGO (ESA) |
| `crates/data/tests/fixtures/stars-reference.bin` | Synthetic format-parity file (10 stars, not catalogue data) | Project-original |
| `crates/data/tests/fixtures/stars-reference.expected.json` | Expected values of the reference file | Project-original |

## Ephemerides (`data/ephemeris/`)

- **Origin**: NASA/JPL Solar System Dynamics, Horizons System API, https://ssd.jpl.nasa.gov/api/horizons.api (planetary
  ephemerides DE440/DE441, Park, Folkner, Williams, Boggs 2021, AJ 161:105, doi:10.3847/1538-3881/abd414). Extracted 2026-10-27.
  Request parameters are recorded in each file (`request`).
- **Licence**: JPL SSD data (US government), no usage condition displayed on the API pages. No formal licence.
- **Modifications**: one file per year 1976 to 2076, daily state vectors, ICRF, solar-system barycentre, TDB; km and km/s from
  Horizons multiplied by 1000 (m, m/s). Values otherwise as returned.
- **Not verified**: legal status outside the United States.

| File | Content | Licence |
|---|---|---|
| `data/ephemeris/*.json` | Yearly daily state vectors of the massive bodies, 1976 to 2076 (101 files) | JPL SSD data, no usage condition stated |

## Moon subsystems (`data/ephemeris-subsystems/`, `data/bodies/subsystems.json`, lot 0c of E1.2)

- **Origin**: NASA/JPL Solar System Dynamics, Horizons System API, https://ssd.jpl.nasa.gov/api/horizons.api (API v1.2),
  extracted 2026-11-25, `CENTER='500@b'` per system (satellite ephemerides JUP365, SAT441, URA184 merged, NEP098, PLU060,
  MAR099 as declared by Horizons); constants from NAIF satellite ephemeris comments and `pck00011.tpc`
  (https://naif.jpl.nasa.gov/pub/naif/generic_kernels/), see `data/sources.json` ids 23 to 29.
- **Licence**: NAIF/JPL data (US government), no usage condition displayed. No formal licence.
- **Modifications**: daily state vectors 1976 to 2076 of 18 bodies (5 planets, 12 moons: relative to the centroid of the simulated
  system, folded moons merged into the effective planet, docs/physics/lunes-et-aplatissement.md § 4.1; Mars: raw offset
  from its barycentre 4); km and km/s × 1000 (m, m/s).
  Regenerable with `python tools/data/cli.py moons --offline` from the cache.
- **Not verified**: legal status outside the United States.

| File | Content | Licence |
|---|---|---|
| `data/ephemeris-subsystems/*.json` | Yearly daily state vectors of the moon subsystems (relative to each system centroid) and Mars (offset from barycentre 4), 1976 to 2076 (101 files + `manifest.json`) | JPL SSD / NAIF data, no usage condition stated |
| `data/bodies/subsystems.json` | GM, radii, J2/J4, poles of the 18 subsystem bodies; Earth, Moon, Mercury and Venus blocks (Mercury J2 from MESSENGER HgM008, Venus J2 from Magellan MGNP180U, PDS Geosciences; `data/sources.json` ids 30, 31); frozen `a_f` and ΔJ of folded moons | JPL / NAIF / PDS data, no usage condition stated |

## Test masses (`data/testmasses/`)

- **Origin**: NASA/JPL Solar System Dynamics: SBDB Query API https://ssd-api.jpl.nasa.gov/sbdb_query.api (selection, queried
  2026-10-20/2026-10-27), SBDB API https://ssd-api.jpl.nasa.gov/sbdb.api (non-gravitational parameters, GM), Horizons API
  https://ssd.jpl.nasa.gov/api/horizons.api (state vectors, extracted 2026-10-28), Close Approach Data API
  https://ssd-api.jpl.nasa.gov/cad.api (encounter windows). Details: `docs/physics/masses-tests-donnees.md`.
- **Licence**: JPL SSD data (US government), no usage condition displayed on the API pages; to be cited as "JPL Small-Body
  Database, JPL Horizons". No formal licence.
- **Modifications**: one binary file per year 1976 to 2076 (epoch 2 July 00:00 TDB; comet grid in `index.json`), packed by the
  project tool; index with SHA-256 of each file. `data/testmasses/` holds the committed 18-object sample; `data/testmasses/full/`
  holds the complete set of about 10 000 real objects, generated outside git and shipped with the product. Excluded objects:
  `exclusions.txt`.
- **Not verified**: legal status outside the United States.

| File | Content | Licence |
|---|---|---|
| `data/testmasses/*.bin` | Sample set (18 objects), yearly state files 1976-2076 | JPL SSD data, no usage condition stated |
| `data/testmasses/index.json` | Sample index: objects, epochs, per-file SHA-256, sources | JPL SSD data, no usage condition stated |
| `data/testmasses/exclusions.txt` | Objects excluded from the sample and why | Project-original |
| `data/testmasses/full/*.bin` | Full set (about 10 000 objects), yearly state files 1976-2076 (generated, not in git) | JPL SSD data, no usage condition stated |
| `data/testmasses/full/index.json` | Full-set index | JPL SSD data, no usage condition stated |
| `data/testmasses/full/exclusions.txt` | Objects excluded from the full set and why | Project-original |

## Body constants (`data/bodies/bodies.json`)

- **Origin**: GM from the DE440 header (`header.440`, Park et al. 2021), https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de440/header.440 ;
  radii from JPL SSD Planetary Physical Parameters (https://ssd.jpl.nasa.gov/planets/phys_par.html, Archinal et al. 2018,
  CMDA 130:22), JPL Planetary Satellite Physical Parameters (https://ssd.jpl.nasa.gov/sats/phys_par/), JPL SBDB (Ceres, Pallas,
  Vesta) and the IAU 2015 Resolution B3 nominal solar radius (arXiv:1510.07674). Per-value origin recorded in the file. Extracted 2026-10-27.
- **Licence**: JPL SSD data (US government), no usage condition displayed; IAU resolutions cited as normative definitions.
- **Modifications**: GM converted from au^3/day^2 to SI.
- **Not verified**: legal status outside the United States.

| File | Content | Licence |
|---|---|---|
| `data/bodies/bodies.json` | GM and mean radius of the Sun, 9 planets, Moon, Pluto, Ceres, Pallas, Vesta | JPL SSD data, no usage condition stated |

## Source register (`data/sources.json`)

- **Origin**: project compilation of the citations of every dataset and constant used (JPL Horizons, SBDB, CAD, NAIF leap
  seconds, IERS, IAU resolutions, Gaia, Hipparcos, GRAVITY 2021, Reid and Brunthaler 2004 and others), with links and retrieval dates.
- **Licence**: project-original compilation; the cited sources keep their own terms (see the sections above and each entry).

| File | Content | Licence |
|---|---|---|
| `data/sources.json` | Register of 22 sources: citation, URL, retrieval date, licence statement | Project-original (cited sources keep their own terms) |

## Demo scenario and demo save (`data/scenarios/`, `data/saves/`)

- **Origin**: project-generated (`cargo run --release --locked -p pandora-sim-cli -- game demo --set full --out data/saves/demo-meteor-moon.pandora-save`,
  see `data/saves/README.md`). Original content derived from the ephemerides, test masses and constants above; the save
  contains the solar-system state at the demo date (impact instant minus 6 h) and no event.
- **Licence**: project-original; the JPL-derived data it embeds keep the terms of the sections above.
- **Project licence**: code under `MIT OR Apache-2.0` (D132, `LICENSE-MIT`, `LICENSE-APACHE`); third-party assets and data keep the licences recorded in this file.

| File | Content | Licence |
|---|---|---|
| `data/scenarios/demo-meteor-moon.pandora.json` | Demo scenario (meteor on the Moon) | Project-original, derived from JPL data |
| `data/saves/demo-meteor-moon.pandora-save` | Demo game save (generated, not in git) | Project-original, derived from JPL data |

## Legacy prototype textures (`assets/textures/*.webp`)

Prototype R0 textures, still tracked in git and not used by the native product.

- **Origin**: Solar System Scope, https://www.solarsystemscope.com/textures/ , via the owner's local texture library (files dated 2026-05-19).
- **Licence**: CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ (statement on the source page, checked 2026-10-11, see above).
- **Attribution**: "Planet and star textures: Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded."
- **Modifications**: lossy WebP re-encodes held in the owner's library (the `*_4k` files are 4096x2048 downscales of the 8K
  originals), copied unchanged and renamed to state the resolution.
- **Not verified**: per-file upstream provenance (NASA mission data behind some maps); whether `stars_8k.webp` is aligned to ICRF
  (a stand-in for the catalogue-based star field, not astrometrically accurate).

| File | Content | Size (px) | Source name in library | Licence |
|---|---|---|---|---|
| `assets/textures/sun_2k.webp` | Sun surface colour | 2048x1024 | `planets/sun.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/mercury_2k.webp` | Mercury | 2048x1024 | `planets/mercury.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/venus_surface_2k.webp` | Venus surface (no cloud layer) | 2048x1024 | `planets/venus_surface.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/earth_day_4k.webp` | Earth day map | 4096x2048 | `planets/8k/8k_earth_daymap.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/earth_night_4k.webp` | Earth night lights | 4096x2048 | `planets/8k/8k_earth_nightmap.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/earth_normal_2k.webp` | Earth normal map | 2048x1024 | `earth_normal.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/earth_specular_2k.webp` | Earth specular (ocean mask) | 2048x1024 | `earth_specular.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/mars_4k.webp` | Mars | 4096x2048 | `planets/8k/8k_mars.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/jupiter_4k.webp` | Jupiter | 4096x2048 | `planets/8k/8k_jupiter.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/saturn_4k.webp` | Saturn | 4096x2048 | `planets/8k/8k_saturn.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/saturn_ring_alpha_4k.webp` | Saturn rings, radial strip with alpha | 4092x250 | `planets/8k/8k_saturn_ring_alpha.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/uranus_2k.webp` | Uranus | 2048x1024 | `planets/uranus.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/neptune_2k.webp` | Neptune | 2048x1024 | `planets/neptune.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/moon_4k.webp` | Moon | 4096x2048 | `moons/8k_moon.webp` | CC BY 4.0 (Solar System Scope) |
| `assets/textures/stars_8k.webp` | Star field (equirectangular) | 8192x4096 | `8k_stars.webp` | CC BY 4.0 (Solar System Scope) |

## Prototype (not shipped)

Material used only by the prototypes, kept for provenance. Not part of the product.

### Prototype star subset and PNG textures (`proto/shared/assets/`)

Checked 2026-10-15. SHA-256, origin and transformation per file: `proto/shared/assets/MANIFEST.json`.

- **HYG star database v4.4** (A. Nagy / astronexus), https://codeberg.org/astronexus/hyg , file `data/hyg/CURRENT/hyg_v44.csv.gz`
  at commit `53e3df311869e813ace5f1ad2ec4ce909f13256c` (2026-07-12), SHA-256
  `00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d` (equal to the Git LFS oid; the GitHub mirror
  astronexus/HYG-Database is archived). Licence CC BY-SA 4.0,
  http://creativecommons.org/licenses/by-sa/4.0/ (stated in the repository `README.md` and `data/hyg/CURRENT/LICENSE` at that
  commit). Obligations: attribution (HYG Database, astronexus, v4.4; underlying Hipparcos, Yale Bright Star, Gliese-Jahreiss
  as compiled by HYG), indication of changes, ShareAlike on the subset file and its derivatives. Modifications: columns reduced to
  `id, x_pc, y_pc, z_pc, mag, ci, proper`; Sol (id 0) removed; `dist >= 100000` pc removed (missing or dubious parallax, 10 224 rows); `mag > 9.5` removed;
  91 793 rows kept. Values copied as text, none recomputed.
  Not verified: the ShareAlike scope for code or renders that merely use the data (legal question, to settle before any public
  release); per-star accuracy; the upstream catalogues' own terms.
- **Derived PNG textures**: lossless 8-bit PNG conversions of the legacy WebP textures above (same origin and CC BY 4.0
  licence, Solar System Scope); only the container changed; same resolution, pixel-for-pixel identical after decoding (checked at generation).

| File | Content | Licence |
|---|---|---|
| `proto/shared/assets/catalog/hyg-subset.csv` | HYG v4.4 subset, mag <= 9.5, equatorial J2000 Cartesian (parsec) | CC BY-SA 4.0 (HYG) |
| `proto/shared/assets/textures/earth_day_4k.png` | From `assets/textures/earth_day_4k.webp`, 4096x2048 px | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_night_4k.png` | From `assets/textures/earth_night_4k.webp`, 4096x2048 px | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_normal_2k.png` | From `assets/textures/earth_normal_2k.webp`, 2048x1024 px | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_specular_2k.png` | From `assets/textures/earth_specular_2k.webp`, 2048x1024 px | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/moon_4k.png` | From `assets/textures/moon_4k.webp`, 4096x2048 px | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/sun_2k.png` | From `assets/textures/sun_2k.webp`, 2048x1024 px | CC BY 4.0 (Solar System Scope) |

### Constants in the prototype render code (`src/render/body-catalog.ts`)

Not assets: sourced constants of the old TypeScript prototype (public NASA/JPL data, all retrieved 2026-10-11): JPL planetary
physical parameters (mean radii, sidereal rotation periods), https://ssd.jpl.nasa.gov/planets/phys_par.html ; NASA NSSDC planetary
fact sheet (obliquity to orbit), https://nssdc.gsfc.nasa.gov/planetary/factsheet/ ; JPL approximate positions Table 1 (Standish),
https://ssd.jpl.nasa.gov/planets/approx_pos.html .

| File | Content | Licence |
|---|---|---|
| `src/render/body-catalog.ts` | Prototype body constants | Public NASA/JPL data |
