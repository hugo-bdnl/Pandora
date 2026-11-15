# Asset licences

Every asset under `assets/` is listed here before use (CLAUDE.md, project rules). One row per file.

## Textures (prototype R0, spec 001)

- **Origin**: Solar System Scope, https://www.solarsystemscope.com/textures/ , via the owner's local texture library (files dated 2026-05-19).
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

## Prototype de départage Rust vs C++ (spec 002, lot S2): `proto/shared/assets/`

Checked 2026-10-15. Read-only for the variants. SHA-256, origin and transformation per file: `proto/shared/assets/MANIFEST.json`.

### HYG star database v4.4 (`catalog/hyg-subset.csv`)

- **Origin**: HYG Database v4.4 (A. Nagy / astronexus), https://codeberg.org/astronexus/hyg , file
  `data/hyg/CURRENT/hyg_v44.csv.gz` at commit `53e3df311869e813ace5f1ad2ec4ce909f13256c` (2026-07-12). File is stored
  with Git LFS; downloaded SHA-256 `00b349893b9a53106dd488d8371e8d2fa586043e500bb3cdb8bff3931682197d` equals the LFS oid.
  The GitHub mirror (astronexus/HYG-Database) is archived and no longer updated.
- **Licence**: Creative Commons Attribution-ShareAlike 4.0 International (CC BY-SA 4.0),
  http://creativecommons.org/licenses/by-sa/4.0/ . Stated in the repository `README.md` and `data/hyg/CURRENT/LICENSE`
  at that commit. HYG v3.x was CC BY-SA 2.5; v4.x is 4.0.
- **Obligations**: attribution (HYG Database, astronexus, v4.4, URL above; underlying data Hipparcos, Yale Bright Star,
  Gliese-Jahreiss as compiled by HYG) and indication of changes. **ShareAlike**: adapted material, here the subset file
  and any derivative of it, must be redistributed under CC BY-SA 4.0 (or compatible). The ShareAlike scope for code or
  renders that merely use the data is a legal question **not settled here**: to decide before any public release (R1).
- **Modifications**: columns reduced to `id, x_pc, y_pc, z_pc, mag, ci, proper`; rows removed: Sol (id 0), stars with
  `dist >= 100000` pc (missing or dubious parallax, 10 224 rows), stars with `mag > 9.5`. 91 793 rows kept. Values copied
  as text, none recomputed.
- **Not verified**: per-star accuracy; the upstream catalogues' own terms were not checked beyond HYG's statement.

| File | Content | Licence |
|---|---|---|
| `proto/shared/assets/catalog/hyg-subset.csv` | HYG v4.4 subset, mag <= 9.5, equatorial J2000 Cartesian (parsec) | CC BY-SA 4.0 (HYG) |

### Derived PNG textures (`textures/*.png`)

Lossless 8-bit PNG conversions of the WebP files listed in the "Textures (prototype R0, spec 001)" section above
(same origin, attribution and CC BY 4.0 licence: Solar System Scope). Only the container changed; same resolution,
pixel-for-pixel identical after decoding (checked at generation).

| File | Derived from | Size (px) | Licence |
|---|---|---|---|
| `proto/shared/assets/textures/earth_day_4k.png` | `textures/earth_day_4k.webp` | 4096x2048 | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_night_4k.png` | `textures/earth_night_4k.webp` | 4096x2048 | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_normal_2k.png` | `textures/earth_normal_2k.webp` | 2048x1024 | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/earth_specular_2k.png` | `textures/earth_specular_2k.webp` | 2048x1024 | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/moon_4k.png` | `textures/moon_4k.webp` | 4096x2048 | CC BY 4.0 (Solar System Scope) |
| `proto/shared/assets/textures/sun_2k.png` | `textures/sun_2k.webp` | 2048x1024 | CC BY 4.0 (Solar System Scope) |

## Textures du produit natif (lot R1, décisions D48 et D49)

Fichiers `assets/textures/*.ktx2` **générés hors git** par `tools/textures/build_textures.py` (manifeste
`tools/textures/manifest.json` : URL, empreinte et transformation de chaque source). Vérifié le 2026-10-29 et le 2026-11-03 (originaux) par render-dev,
consigné par l'orchestrateur. Transformation commune : redimensionnement, encodage BC7 sRGB avec mips (encodeur du projet).

| Fichier | Source (lien) et transformation | Crédit exigé | Licence |
|---|---|---|---|
| `textures/earth.ktx2` | NASA Blue Marble NG, janvier 2004, https://eoimages.gsfc.nasa.gov/images/imagerecords/73000/73938/world.200401.3x21600x10800.jpg ; 2 tuiles de 10 800 px | NASA Earth Observatory | Média NASA, pas de copyright aux États-Unis (https://www.nasa.gov/nasa-brand-center/images-and-media/) ; statut hors États-Unis non vérifié |
| `textures/earth_night.ktx2` | NASA Black Marble 2016 3 km, https://eoimages.gsfc.nasa.gov/images/imagerecords/144000/144898/BlackMarble_2016_3km.jpg ; étiré à 13 500 × 6 752, non utilisé avant R2 | NASA Earth Observatory | Média NASA, pas de copyright aux États-Unis (https://www.nasa.gov/nasa-brand-center/images-and-media/) ; statut hors États-Unis non vérifié |
| `textures/moon.ktx2` | NASA SVS CGI Moon Kit n° 4720, `lroc_color_poles_8k.tif`, https://svs.gsfc.nasa.gov/4720 ; couleurs « optimisées pour l'esthétique » | NASA's Scientific Visualization Studio ; Ernie Wright (USRA), Noah Petro (NASA/GSFC) | Lignes directrices NASA (pas de licence formelle), https://www.nasa.gov/nasa-brand-center/images-and-media/ |
| `textures/pluto.ktx2` | New Horizons LORRI-MVIC 300 m, https://astrogeology.usgs.gov/search/map/pluto_new_horizons_lorri_mvic_global_mosaic_300m ; 8 192 × 4 096, roulé de 180° en longitude (étiquette PDS : 0-360° E), teinte provisoire, sud comblé | NASA/JHUAPL/SwRI/LPI (New Horizons Team) ; USGS Astrogeology Science Center | USGS Astropedia, « Access constraints: None ; Use constraint: Please cite authors » |
| `textures/vesta.ktx2` | Vesta Dawn FC HAMO 60 m, https://astrogeology.usgs.gov/search/map/vesta_dawn_fc_hamo_global_mosaic_60m ; 8 192 × 4 096, teinte provisoire | NASA/JPL-Caltech/UCLA/MPS/DLR/IDA ; USGS Astrogeology Science Center | USGS Astropedia, « Access constraints: None ; Use constraint: Please cite authors » |
| `textures/ceres.ktx2` | Ceres Dawn FC DLR global 20 ppd (Oct 2015), `Ceres_Dawn_FC_DLR_global_20ppd_Oct2015.tif`, https://planetarymaps.usgs.gov/mosaic/Ceres_Dawn_FC_DLR_global_20ppd_Oct2015.tif (étiquette `.lbl` au même chemin ; fiche https://astrogeology.usgs.gov/search/map/ceres_dawn_fc_global_mosaic_400m) ; 7 384 × 3 692 (natif 7 383 × 3 691), roulé de 180° en longitude (étiquette PDS : 0-360° E), teinte provisoire | NASA/JPL-Caltech/UCLA/MPS/DLR/IDA ; DLR (T. Roatsch, Dawn Team) ; USGS Astrogeology Science Center | USGS Astropedia, « Access constraints: None ; Use constraint: Please cite authors » |
| `textures/sun.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_sun.jpg`, réellement 4 096 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/mercury.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_mercury.jpg`, 8 192 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/venus.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `4k_venus_atmosphere.jpg`, 4 096 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/mars.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_mars.jpg`, 8 192 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/jupiter.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_jupiter.jpg`, réellement 4 096 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/saturn.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_saturn.jpg`, réellement 4 096 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/saturn_rings.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `8k_saturn_ring_alpha.png`, 8 192 × 500` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/uranus.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `2k_uranus.jpg`, 2 048 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |
| `textures/neptune.ktx2` | Solar System Scope, https://www.solarsystemscope.com/textures/ ; original `2k_neptune.jpg`, 2 048 px` téléchargé manuellement par l'owner (2026-11-03) | Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. | CC BY 4.0 (https://creativecommons.org/licenses/by/4.0/) |

Exceptions à CA-61 (≥ 4 096 px) : Uranus et Neptune (2K, aucune source libre plus fine) ; Pallas (sphère unie, aucune
cartographie globale libre) . Soleil, Jupiter et Saturne : les fichiers « 8k_ » de Solar System Scope font 4 096 px (seuil tenu, sans marge). Teintes et albédos
de Pluton, Cérès et Vesta : provisoires, à sourcer par l'astrophysicien.

**Écran de crédits (EF-34)**, lignes distinctes :
- « Planet and star textures: Solar System Scope (solarsystemscope.com), CC BY 4.0. Resized and re-encoded. »
- « Earth imagery: NASA Earth Observatory (Blue Marble: Next Generation, Black Marble). »
- « Moon: NASA's Scientific Visualization Studio (CGI Moon Kit; Ernie Wright, Noah Petro). »
- « Pluto, Ceres, Vesta: USGS Astrogeology Science Center; NASA/JHUAPL/SwRI/LPI (Pluto), NASA/JPL-Caltech/UCLA/MPS/DLR/IDA (Ceres, Vesta). »
- « This application is not endorsed by NASA. »

## Star catalogue (`data/stars/`)

- **Origin**: Gaia DR3 (table `gaiadr3.gaia_source`, G <= 10) and Hipparcos 1997 (ESA SP-1200, table `public.hipparcos` of the
  ESA Gaia archive), both read from https://gea.esac.esa.int/archive/ on 2026-11-15. Exact queries, counts and SHA-256:
  `data/stars/stars.json`; build tool: `tools/data/stars.py`.
- **Licence**: CC BY-NC 3.0 IGO, https://creativecommons.org/licenses/by-nc/3.0/igo/ for both
  (Gaia: https://www.cosmos.esa.int/web/gaia-users/license, Hipparcos: https://www.cosmos.esa.int/web/hipparcos/catalogues).
  Accepted for a personal project with private code (D31); to be re-examined if a commercial distribution appears.
- **Attribution to display**:
  - Gaia: "This work has made use of data from the European Space Agency (ESA) mission Gaia (https://www.cosmos.esa.int/gaia),
    processed by the Gaia Data Processing and Analysis Consortium (DPAC, https://www.cosmos.esa.int/web/gaia/dpac/consortium).
    Funding for the DPAC has been provided by national institutions, in particular the institutions participating in the Gaia
    Multilateral Agreement." Gaia Collaboration, Vallenari et al. 2023, A&A, doi:10.1051/0004-6361/202243940; Gaia
    Collaboration 2016, A&A, doi:10.1051/0004-6361/201629272.
  - Hipparcos: "Credit: ESA", ESA 1997, The Hipparcos and Tycho Catalogues, ESA SP-1200.
- **Modifications**: Gaia subsample G <= 10; Hipparcos complement (V <= 10) merged by position at 3" (rules of
  `docs/physics/catalogue-etoiles.md` § 4); Hipparcos positions propagated from J1991.25 to J2016.0; Johnson V computed from G and
  BP - RP (Gaia DR3 documentation § 5.5.1, Table 5.9); distances 1/parallax or bin median; sorted by V; packed in binary.

| File | Content | Licence |
|---|---|---|
| `data/stars/stars.bin` | 482 408 stars (479 830 Gaia DR3, 2 578 Hipparcos 1997), 27 014 976 bytes, SHA-256 50289ad464f52de2a6ba14eea51e592e9c9e711c3dea45f0bf51f5cfcbd4cca5 | CC BY-NC 3.0 IGO (ESA) |
| `data/stars/stars.json` | Provenance: queries, dates, counts, relations, SHA-256 | CC BY-NC 3.0 IGO (ESA) |
| `crates/data/tests/fixtures/stars-reference.bin` | Synthetic format-parity file (10 stars, not catalogue data) | Project-original |
| `crates/data/tests/fixtures/stars-reference.expected.json` | Expected values of the reference file | Project-original |
