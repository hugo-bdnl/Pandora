# Constantes et paramètres des corps

_Version : 2026-10-20 (lot A1 de la spec 003 : Soleil dans la Galaxie, magnitudes du Soleil), 2026-11-04 (photométrie du rendu, lot R2), 2026-11-23 (corps d'E1.2 : planètes au corps, 12 lunes (D99, D112), J2/J4, pôles, formes ; sources consultées le 2026-11-23), 2026-11-25 (repli de Puck : demi-grand axe sourcé, renvoi à `TOL-63` ; revue CA-99 : sommes des repliées corrigées, `a_f` et `ΔJ_n` figés au 2026-01-01, Mercure et Vénus (J2, `R_ref`, pôle, forme), pôles des lunes et de la Lune recopiés de pck00011, sources [HGM008], [MGN180], [PS77]) ; 2026-12-03 (revue du lot 2b : rendu des corps aplatis, `a` et `c` exacts, latitude de plaquage planétocentrique) ; 2026-12-18 (revue du lot 4b : règle (2) du § Corps d'E1.2, GM des points B du global = GM système de DE440). Toutes les sources ont été
consultées le 2026-10-11 sauf mention contraire._

Règles : (1) la dynamique utilise **GM**, jamais `G × M` ([README](README.md#unités)) ; (2) les GM viennent de l'en-tête
de l'éphéméride (DE440), pas des pages « physical properties » d'Horizons, qui peuvent différer (ex. Horizons affiche
GM☉ = 132 712 440 041,939 38 km³ s⁻² dans l'en-tête de l'objet 10, alors que DE440 utilise 132 712 440 041,279 419) ;
(3) le script de build lit les GM **directement dans `header.440`** pour garder tous les chiffres du float64, et
vérifie l'accord avec la table ci-dessous à 10⁻¹² relatif près.

## Sources primaires

| Réf. | Source | Version / accès |
|---|---|---|
| [DE440] | Park, R. S., Folkner, W. M., Williams, J. G., Boggs, D. H. 2021, « The JPL Planetary and Lunar Ephemerides DE440 and DE441 », AJ 161:105, doi:10.3847/1538-3881/abd414 | En-tête ASCII : https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de440/header.440 (GROUP 1040/1041) |
| [DE441] | Même article ; en-tête https://ssd.jpl.nasa.gov/ftp/eph/planets/ascii/de441/header.441 | Constantes GM, AU, CLIGHT **identiques** à DE440 (comparaison faite le 2026-10-11) |
| [ASTRO] | JPL SSD, « Astrodynamic Parameters » | https://ssd.jpl.nasa.gov/astro_par.html |
| [PHYS] | JPL SSD, « Planetary Physical Parameters » (rayons : Archinal et al. 2018, CMDA 130:22) | https://ssd.jpl.nasa.gov/planets/phys_par.html |
| [SATS] | JPL SSD, « Planetary Satellite Physical Parameters » | https://ssd.jpl.nasa.gov/sats/phys_par/ |
| [SBDB] | JPL Small-Body Database API (`phys-par=1`) | https://ssd-api.jpl.nasa.gov/sbdb.api?sstr=1 (2, 4) |
| [B3] | IAU 2015 Résolution B3, Mamajek et al., arXiv:1510.07674 | Valeurs nominales exactes |
| [CODATA] | NIST, CODATA 2022 recommended values | https://physics.nist.gov/cgi-bin/cuu/Value?bg (sigma, h, k) |
| [NIST811] | NIST SP 811, annexe B.8 | https://www.nist.gov/pml/special-publication-811/nist-guide-si-appendix-b-conversion-factors/nist-guide-si-appendix-b8 |
| [GRAV21] | GRAVITY Collaboration (Abuter, R., et al.) 2021, « Improved GRAVITY astrometric accuracy from modeling of optical aberrations », A&A 647:A59, doi:10.1051/0004-6361/202040208 | arXiv:2101.12098, éq. 38 et Table 3 relues le 2026-10-20 |
| [GRAV19] | GRAVITY Collaboration 2019, « A geometric distance measurement to the Galactic Center black hole with 0.3% uncertainty », A&A 625:L10, doi:10.1051/0004-6361/201935656 | Résumé arXiv:1904.05721 relu le 2026-10-20 |
| [GRAV22] | GRAVITY Collaboration 2022, « Mass distribution in the Galactic Centre based on interferometric astrometry of multiple stellar orbits », A&A 657:L12, doi:10.1051/0004-6361/202142465 | arXiv:2112.07478 § 4 relu le 2026-10-20 (volume et page d'après une source secondaire, non relus dans la revue) |
| [RB04] | Reid, M. J., Brunthaler, A. 2004, « The Proper Motion of Sgr A*. II. The Mass of Sgr A* », ApJ 616:872, doi:10.1086/424960 | arXiv:astro-ph/0408107, note de la Table 1 relue le 2026-10-20 |
| [BB19] | Bennett, M., Bovy, J. 2019, « Vertical waves in the solar neighbourhood in Gaia DR2 », MNRAS 482:1417, doi:10.1093/mnras/sty2813 | Résumé arXiv:1809.03507 relu le 2026-10-20 |
| [HIPGAL] | ESA 1997, *The Hipparcos and Tycho Catalogues*, ESA SP-1200, vol. 1 § 1.5.3 (repère galactique), repris par la documentation Gaia DR3 § 4.1.7, éq. 4.62 | https://gea.esac.esa.int/archive/documentation/GDR3/Data_processing/chap_cu3ast/sec_cu3ast_intro/ssec_cu3ast_intro_tansforms.html (consulté le 2026-10-20) |
| [B2] | IAU 2015 Résolution B2 (zéros des magnitudes bolométriques), Mamajek et al., arXiv:1510.06262 | Texte relu le 2026-10-20 (note 4 : parsec) |
| [W18] | Willmer, C. N. A. 2018, « The Absolute Magnitude of the Sun in Several Filters », ApJS 236:47, doi:10.3847/1538-4365/aabfdf | arXiv:1804.07788, Table 3 relue le 2026-10-20 |
| [CV18] | Casagrande, L., VandenBerg, D. A. 2018, « On the use of Gaia magnitudes and new tables of bolometric corrections », MNRAS 479:L102, doi:10.1093/mnrasl/sly104 | arXiv:1806.01953, § 3 relu le 2026-10-20 |
| [HIL20] | Hillaire, S. 2020, « A Scalable and Production Ready Sky and Atmosphere Rendering Technique », Computer Graphics Forum 39(4):13-22 (EGSR 2020), doi:10.1111/cgf.14050 ; code : github.com/sebh/UnrealEngineSkyAtmosphere (MIT, © 2020 Epic Games) | `Application/SkyAtmosphereCommon.cpp` relu le 2026-11-04 ; article non relu (PDF refusé, HTTP 403) |
| [SF10] | Salo, H., French, R. G. 2010, « The opposition and tilt effects of Saturn's rings from HST observations », Icarus 210:785, doi:10.1016/j.icarus.2010.07.002 (DOI de la page arXiv ; volume et pages d'après ADS 2010Icar..210..785S) | arXiv:1007.0349, Tables 4 et 5, § III.1, § 4 (τ des régions, p. 17 de la prépublication) et V.1 relus le 2026-11-04 |
| [CFM18] | Cuzzi, J. N., Filacchione, G., Marouf, E. A. 2018, « The Rings of Saturn », chap. 3 de *Planetary Ring Systems* (Tiscareno, M. S., Murray, C. D., éd.), Cambridge University Press | PDF NASA (nasa.gov/wp-content/uploads/2018/03/rings-of-saturn-2018-review-chapter.pdf) : éq. 3.5, 3.6 et texte attenant relus le 2026-11-04 |
| [CR14] | Crumey, A. 2014, « Human contrast threshold and astronomical visibility », MNRAS 442:2600, doi:10.1093/mnras/stu992 | arXiv:1405.4209, § 2 (zéro de la magnitude V en lux) relu le 2026-11-04 |
| [JUP365] | JPL SSD / NAIF, éphéméride de satellites JUP365.26 (DE440), commentaires `jup365.cmt` (BVS/NAIF 2021-03-14) | https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/satellites/jup365.cmt, consulté le 2026-11-23 |
| [SAT441] | SAT441.24 (DE440), `sat441.cmt` | même dossier, consulté le 2026-11-23 |
| [URA182] | URA182.21 (DE442), résumé inclus dans `ura184_part-1.cmt` (fusion URA184 du 2025-09-25 ; corps 701 à 705 et 799 issus de `ura183.bsp`, lui-même tiré de `ura182.bsp`) | même dossier, consulté le 2026-11-23 |
| [NEP098] | NEP098 (DE442), `nep098_part-1.cmt` | même dossier, consulté le 2026-11-23 |
| [PLU060] | PLU060 (DE440), `plu060.cmt` | même dossier, consulté le 2026-11-23 |
| [MAR099] | MAR099.01 (DE440), `mar099.cmt` (BVS/NAIF 2025-06-02) | même dossier, consulté le 2026-11-23 |
| [PCK11] | NAIF `pck00011.tpc` (2022-12-27), valeurs d'Archinal et al. 2018, « Report of the IAU WGCCRE: 2015 », CMDA 130:22, doi:10.1007/s10569-017-9805-5 | https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc, consulté le 2026-11-23 |
| [HGM008] | Champ de gravité de Mercure HgM008 (MESSENGER, degré et ordre 100), Genova, A., et al. 2019, « Geodetic Evidence That Mercury Has a Solid Inner Core », GRL 46(7):3625-3633, doi:10.1029/2018GL081135 (citation déclarée par l'étiquette : `GENOVAETAL2019`) | PDS Geosciences, `messrs_1001/data/shadr/ggmes_100v08_sha.tab` et `.lbl` (produit `HGM008.SHA`, 2019-03-15) : en-tête (rayon de référence, GM, drapeau de normalisation) et ligne (2, 0) relus le 2026-11-25 |
| [MGN180] | Champ de gravité de Vénus MGNP180U (Magellan, degré et ordre 180), Konopliv, A. S., Banerdt, W. B., Sjogren, W. L. 1999, « Venus Gravity: 180th Degree and Order Model », Icarus 139(1):3-18, doi:10.1006/icar.1999.6086 | PDS Geosciences, `mgn-v-rss-5-gravity-l2-v1/mg_5201/gravity/shgj180u.a01` (produit `RS-SHGJ180U.A01`, 1997-12-17) : en-tête et ligne (2, 0) relus le 2026-11-25 ; référence bibliographique vérifiée par recherche (titre, volume, DOI) |
| [PS77] | Pierce, A. K., Slaughter, C. D. 1977, « Solar Limb Darkening. I: λλ(3033-7297) », Solar Physics 51:25-41, doi:10.1007/BF00240442 | Scan ADS (`legacy.adsabs.harvard.edu/pdf/1977SoPh...51...25P`) : éq. 10 et 11, Tables III et IV relues le 2026-11-25 |
| [IAU06] | Capitaine, N., Wallace, P. T., Chapront, J. 2003, « Expressions for IAU 2000 precession quantities », A&A 412(2):567-586, doi:10.1051/0004-6361:20031539 ; précession P03 adoptée par IAU 2006 Résolution B1 | IERS Conventions 2010 (TN 36), chap. 5, PDF iers-conventions.obspm.fr/content/chapter5/icc5.pdf, relu le 2026-11-13 : ε₀ = 84 381,406″ « IAU 2006 value for the obliquity of the ecliptic at J2000.0 » (texte sous l'éq. 5.22 et description de la précession IAU 2006, valeur issue de Chapront et al. 2002 ; IAU 2000 : 84 381,448″), référence bibliographique conforme |
| [CRÉA] | Sources des astres créés (E2.1) : [F07], [LF14], [EK18], [HW99], [BG06], [RF20], [D06], [PM13], [LI18], [BU17], [CA11] | Références, DOI et parties lues : [creation-astres.md § Sources](creation-astres.md#sources), 2026-12-23 |

## Constantes fondamentales

| Constante | Symbole | Valeur | Incertitude | Source |
|---|---|---|---|---|
| Vitesse de la lumière | c | 299 792 458 m s⁻¹ | exacte | [CODATA] ; `CLIGHT` de [DE440] = 299 792,458 km s⁻¹ |
| Unité astronomique | au | 149 597 870 700 m | exacte | IAU 2012 Résolution B2, cité par [ASTRO] ; `AU` de [DE440] |
| Jour | d | 86 400 s | exact | [ASTRO] |
| Année julienne | — | 365,25 d | exacte | [ASTRO] |
| Constante gravitationnelle | G | 6,674 30 × 10⁻¹¹ m³ kg⁻¹ s⁻² | ± 0,000 15 × 10⁻¹¹ (2,2 × 10⁻⁵ rel.) | [CODATA] 2022 (identique à 2018) |
| Constante de Stefan–Boltzmann | σ | 5,670 374 419… × 10⁻⁸ W m⁻² K⁻⁴ | exacte | [CODATA] |
| Constante de Planck | h | 6,626 070 15 × 10⁻³⁴ J Hz⁻¹ | exacte | [CODATA] |
| Constante de Boltzmann | k_B | 1,380 649 × 10⁻²³ J K⁻¹ | exacte | [CODATA] |
| Paramètres PPN | β, γ | 1, 1 | — | Relativité générale ; `BETA`, `GAMMA` de [DE440] |
| Tonne de TNT (équivalent énergie) | — | 4,184 × 10⁹ J | conventionnelle | [NIST811] |
| Décalage TT − TAI | — | 32,184 s | exact | IERS Conventions 2010, §10.1 |
| Obliquité moyenne de l'écliptique à J2000 (affichage seulement : axe vertical de la caméra, lot U1) | ε₀ | 84 381,406″ | conventionnelle | [IAU06]. Horizons définit son repère écliptique avec 84 381,448″ (IAU 1976, manuel Horizons relu le 2026-11-13) : écart 0,042″ (2,0 × 10⁻⁷ rad), sans effet sur l'affichage, mais ne pas réutiliser ε₀ pour convertir des vecteurs Horizons écliptiques |
| Obliquité du plan `ecliptic_j2000` des éléments saisis (E2.1) | — | 84 381,448″ | conventionnelle (IAU 1976/80) | Manuel JPL Horizons, https://ssd.jpl.nasa.gov/horizons/manual.html, relu le 2026-12-23 ; usage : [creation-astres.md § 4](creation-astres.md#4-placement) |

## Valeurs nominales IAU 2015 (Résolution B3)

Utilisées comme **unités de conversion** (L☉, R☉, T☉ dans [etoiles.md](etoiles.md)) et comme valeurs du Soleil réel.

| Grandeur | Valeur nominale (exacte) | Meilleure estimation citée par [B3] |
|---|---|---|
| Rayon solaire R☉ᴺ | 6,957 × 10⁸ m | 695 658 ± 140 km (Haberreiter et al. 2008) |
| Luminosité solaire L☉ᴺ | 3,828 × 10²⁶ W | 3,8275 ± 0,0014 × 10²⁶ W |
| Température effective T☉ᴺ | 5772 K | 5772,0 ± 0,8 K |
| Irradiance totale S☉ᴺ | 1361 W m⁻² | 1361 ± 1 W m⁻² (2σ) |
| (GM)☉ᴺ | 1,327 124 4 × 10²⁰ m³ s⁻² | Non utilisé en dynamique : on prend le GM☉ de DE440 |

## Paramètres des corps R1

### GM (dynamique) — source [DE440] / [ASTRO]

Conversion de l'en-tête : `GM_SI = GM_header × (AU_km × 1000)³ / 86400²`. Terre et Lune : `GM_Terre = GMB × EMRAT / (1 + EMRAT)`,
`GM_Lune = GMB / (1 + EMRAT)` avec `EMRAT = 81,300 568 221 497 22`.

| Corps | ID Horizons | Nom en-tête | GM (m³ s⁻²) | Incertitude GM |
|---|---|---|---|---|
| Soleil | 10 | GMS | 1,327 124 400 412 794 7 × 10²⁰ (valeur vérifiée, voir note GM☉) | NON VÉRIFIÉE (table d'incertitudes de [DE440] non relue ; [ASTRO] n'en donne pas) |
| Mercure | 199 | GM1 | 2,203 186 855 1 × 10¹³ | NON VÉRIFIÉE |
| Vénus | 299 | GM2 | 3,248 585 920 × 10¹⁴ | NON VÉRIFIÉE |
| Terre | 399 | GMB, EMRAT | 3,986 004 355 07 × 10¹⁴ | NON VÉRIFIÉE |
| Lune | 301 | GMB, EMRAT | 4,902 800 118 × 10¹² | 0,001 km³ s⁻² ([SATS]) |
| Mars (système) | 4 | GM4 | 4,282 837 581 6 × 10¹³ | NON VÉRIFIÉE |
| Jupiter (système) | 5 | GM5 | 1,267 127 641 × 10¹⁷ | NON VÉRIFIÉE |
| Saturne (système) | 6 | GM6 | 3,794 058 484 18 × 10¹⁶ | NON VÉRIFIÉE |
| Uranus (système) | 7 | GM7 | 5,794 556 4 × 10¹⁵ | NON VÉRIFIÉE |
| Neptune (système) | 8 | GM8 | 6,836 527 100 58 × 10¹⁵ | NON VÉRIFIÉE |
| Pluton (système) | 9 | GM9 | 9,755 × 10¹¹ | NON VÉRIFIÉE |
| Cérès | `1;` | MA0001 | 6,262 888 864 44 × 10¹⁰ | [SBDB] : 62,6284 ± 0,0009 km³ s⁻² (Park et al. 2016) |
| Pallas | `2;` | MA0002 | 1,366 587 814 60 × 10¹⁰ | [SBDB] : 13,63 ± 0,18 km³ s⁻² (Vernazza et al. 2021) |
| Vesta | `4;` | MA0004 | 1,728 823 287 92 × 10¹⁰ | [SBDB] : 17,288 284 4 ± 0,000 003 km³ s⁻² (Park et al. 2025) |

**Note GM☉ (vérifiée le 2026-10-18).** `header.440` (GROUP 1041) donne `GMS = 0.295912208284119561D-03` au³ j⁻²
et `AU = 0.149597870699999988D+09` km (double de 149 597 870 700 m). La conversion en float64,
`(GMS × (AU_M × AU_M × AU_M)) / (86400 × 86400)`, donne **1,3271244004127947 × 10²⁰ m³ s⁻²** : c'est la valeur des
scènes (`gmM3PerS2` de `proto/shared/data/scenes/*.json`, `public/data/perf/horizons-t0.json`, champ
`gmSource: "DE440 header.440 GMS"`) et des prototypes natifs (`proto/cpp/sim/include/pandora/sim/constants.hpp`,
`proto/rs/crates/sim/src/constants.rs`). Écarts, tous ≤ 3 ulp (1 ulp = 16 384 m³ s⁻² ≈ 1,2 × 10⁻¹⁶ relatif),
donc sans effet physique :

- conversion exacte (décimale) du double de l'en-tête : 1,327 124 400 412 794 479 × 10²⁰, double le plus proche
  1,3271244004127946 × 10²⁰, soit 1 ulp sous la valeur retenue (arrondi de la conversion float64) ;
- valeur SI publiée par [ASTRO] (citant [DE440]) : 1,327 124 400 412 794 19 × 10²⁰, double 1,3271244004127942 × 10²⁰,
  soit **3 ulp sous** la valeur retenue. C'est la valeur de `src/sim-core/constants/constants.ts` (prototype TS)
  et de `proto/shared/data/body-parameters.json`. L'aller-retour [ASTRO] → au³ j⁻² ne redonne pas exactement le
  double de l'en-tête (écart ~2 × 10⁻¹⁶ relatif) : les deux publications JPL sont arrondies indépendamment.

Historique : avant le 2026-10-18, cette table donnait la valeur [ASTRO] (…412 794 19 × 10²⁰), marquée non vérifiée.
Un test qui compare GM☉ bit à bit entre TS et natif doit donc prendre la même source, pas l'une ou l'autre.

Pour les petits corps, on garde les GM de DE440 (cohérence avec l'éphéméride de référence) même si [SBDB] cite des
valeurs plus récentes ; les écarts (≤ 0,3 % pour Pallas) sont inférieurs aux incertitudes publiées.

### Rayons, masses affichées, densités

Rayon de collision = rayon moyen. Masse = GM / G (G CODATA 2022) : incertitude relative ≥ 2,2 × 10⁻⁵, due à G.
Densité, gravité de surface `g = GM/R²` et vitesse de libération `v_esc = √(2GM/R)` sont **dérivées** (calcul du
2026-10-11) ; le code les recalcule, il ne les stocke pas.

| Corps | Rayon moyen (km) | Source du rayon | Rayon équatorial (km, rendu) | Masse dérivée (kg) | ρ dérivée (kg m⁻³) | g (m s⁻²) | v_esc (km s⁻¹) |
|---|---|---|---|---|---|---|---|
| Soleil | 695 700 | [B3] R☉ᴺ | 695 700 | 1,988 410 × 10³⁰ | 1410 | 274,2 | 617,7 |
| Mercure | 2439,4 ± 0,1 | [PHYS] | 2440,53 | 3,301 001 × 10²³ | 5429 | 3,702 | 4,25 |
| Vénus | 6051,8 ± 1,0 | [PHYS] | 6051,8 | 4,867 306 × 10²⁴ | 5243 | 8,87 | 10,36 |
| Terre | 6371,0084 ± 0,0001 | [PHYS] | 6378,1366 | 5,972 168 × 10²⁴ | 5513 | 9,82 | 11,19 |
| Lune | 1737,4 ± 0,1 | [SATS] | 1737,4 | 7,345 789 × 10²² | 3344 | 1,624 | 2,376 |
| Mars (système) | 3389,50 ± 0,2 | [PHYS] | 3396,19 | 6,416 909 × 10²³ | 3934 | 3,728 | 5,027 |
| Jupiter (système) | 69 911 ± 6 | [PHYS] (niveau 1 bar) | 71 492 | 1,898 518 × 10²⁷ | 1326 | 25,93 | 60,21 |
| Saturne (système) | 58 232 ± 6 | [PHYS] (1 bar) | 60 268 | 5,684 579 × 10²⁶ | 687 | 11,19 | 36,10 |
| Uranus (système) | 25 362 ± 7 | [PHYS] (1 bar) | 25 559 | 8,681 894 × 10²⁵ | 1271 | 9,009 | 21,38 |
| Neptune (système) | 24 622 ± 19 | [PHYS] (1 bar) | 24 764 | 1,024 306 × 10²⁶ | 1638 | 11,28 | 23,57 |
| Pluton (système) | 1188,3 ± 1,6 | [PHYS] (Pluton seul) | 1188,3 | 1,461 576 × 10²² | 2079 (système / rayon de Pluton) | 0,691 | 1,281 |
| Cérès | 469,7 | [PHYS] (Park et al. 2016) ; [SBDB] diamètre 939,4 ± 0,2 | 482,1 | 9,383 589 × 10²⁰ | 2162 | 0,284 | 0,516 |
| Pallas | 256,5 | [SBDB] diamètre 513 ± 6 (Marsset et al. 2020) | 284 (½ grand axe 568) | 2,047 537 × 10²⁰ | 2897 | 0,208 | 0,326 |
| Vesta | 261,385 | [SBDB] diamètre 522,77 ± 0,1 (Park et al. 2025) | 284,62 (½ de 569,24) | 2,590 269 × 10²⁰ | 3463 | 0,253 | 0,364 |

Densité de surface pour les lois de cratère : voir [impacts.md](impacts.md#paramètres-dentrée) (Terre : 2750 kg m⁻³ ;
Pluton : 1853 kg m⁻³ de [PHYS], Pluton seul ; autres : densité dérivée ci-dessus).

## Soleil dans la Galaxie (ENF-21, CA-50)

Valeurs à utiliser pour placer le système solaire dans le repère multi-échelles (ENF-21). L'origine et les axes du
repère d'univers relèvent de l'architecture (A0) ; on donne ici la grandeur physique et une construction recommandée
qui n'exige aucun modèle du disque.

| Grandeur | Valeur retenue | Incertitude | Source | Remarque |
|---|---|---|---|---|
| Distance Soleil – Sgr A* (`R0`) | **8 275 pc = 2,553 398 × 10²⁰ m** | ± 9 pc (stat.) ± 33 pc (syst.), soit 0,4 % | [GRAV21] éq. 38 | Mesure géométrique (orbite de S2, astrométrie VLTI). [GRAV19] : 8 178 ± 13 ± 22 pc, corrigé en 8 275 ± 13 ± 31 pc par [GRAV21] (Table 3, aberrations optiques) ; [GRAV22] : 8 277 ± 9 pc (stat.), cohérent à 2 pc |
| Direction de Sgr A* (ICRS, J2000) | α = 17 h 45 min 40,0409 s, δ = −29° 00′ 28,118″ | ~1 mas | [RB04], note de la Table 1 | Mouvement propre apparent 6,379 ± 0,024 mas/an ([RB04], reflet du mouvement du Soleil) : 0,6″ en 100 ans, négligeable |
| Hauteur du Soleil au-dessus du **plan moyen physique** du disque (`z☉`) | **20,8 pc** | ± 0,3 pc | [BB19] | Plan moyen de la densité stellaire locale (Gaia DR2) |
| Hauteur du Soleil au-dessus du **plan galactique IAU** | 0 par définition | — | [HIPGAL] | Le plan IAU passe par le Soleil ; Sgr A* y est à b = −0,046° (calcul ci-dessous) |
| Parsec | (648 000/π) au exactement = 3,085 677 581 × 10¹⁶ m | exact | [B2] note 4 | Avec l'au exacte (IAU 2012 B2) |

Construction recommandée (calcul du 2026-10-20 ; script de session non versionné, l'écriture de cette tâche étant
limitée à `docs/physics/` ; à verser dans `tools/physics-lab/`) :

- Vecteur unitaire de Sgr A* en ICRS : `û = (−0,054 657 18 ; −0,872 843 98 ; −0,484 928 84)`.
- **Position du barycentre du système solaire dans un repère centré sur Sgr A*, axes ICRS** :
  `r_SSB = −R0 û = (1,395 615 × 10¹⁹ ; 2,228 718 × 10²⁰ ; 1,238 216 × 10²⁰) m`, `|r_SSB| = 2,553 398 × 10²⁰ m`.
  L'écart Soleil–SSB (≤ ~0,01 au) vaut ~10⁻⁹ `R0`, très en dessous de l'incertitude de `R0` : Soleil et SSB sont
  confondus à cette échelle.
- Garder les **axes ICRS** dans le repère d'univers évite toute rotation des étoiles (catalogues en ICRS) et des
  éphémérides (ICRF). La position galactique ne sert alors qu'à une translation.
- Passage aux coordonnées galactiques (affichage, E3) : `r_gal = A′_G r_ICRS`, matrice de [HIPGAL] éq. 4.62 (pôle nord
  galactique α = 192,859 48°, δ = +27,128 25°, l_Ω = 32,931 92° ; ces trois angles sont les grandeurs de définition, la
  matrice est donnée à 16 décimales) :

```
A′_G = [ −0.0548755604162154  −0.8734370902348850  −0.4838350155487132
         +0.4941094278755837  −0.4448296299600112  +0.7469822444972189
         −0.8676661490190047  −0.1980763734312015  +0.4559837761750669 ]
```

  Contrôles faits : le pôle nord galactique est envoyé sur (0, 0, 1) à 2 × 10⁻¹⁶ près ; orthogonalité à 2,2 × 10⁻¹⁶ ;
  Sgr A* en (l, b) = (359,944 25° ; −0,046 16°), soit 6,7 pc sous le plan IAU à la distance `R0`.
- Modèle de disque (E3, pas E1.1) : le plan moyen physique passe 20,8 pc sous le Soleil ([BB19]) ; s'il doit aussi
  contenir Sgr A*, il est incliné de atan((20,8 − 6,67) / 8 275) = 0,098° sur le plan IAU (correction du 2026-10-21 ;
  la version précédente indiquait 0,19° par erreur).

Domaine et limites : `R0` porte 0,4 % d'incertitude (~33 pc ≈ 10¹⁸ m), sans effet en E1.1 (zoom limité à 10⁵ au,
EF-09b). Le Soleil est fixe dans ce repère : sa vitesse galactique (~240 km/s d'après [RB04]) le déplace de ~0,025 pc
par siècle, hors de toute échelle visible en E1.1. Sgr A* est assimilé au centre dynamique de la Galaxie.

## Magnitudes du Soleil (CA-62)

| Bande | Magnitude absolue M☉ | Apparente à 1 au | Source | Usage |
|---|---|---|---|---|
| **Johnson V (système Vega)** | **4,81** | −26,76 | [W18] Table 3 ; incertitude ~0,02 mag, 3–4 % avec l'étalonnage de Vega (résumé de [W18]) | **Bande de référence recommandée** de la chaîne photométrique et de CA-62 (raison : [catalogue-etoiles.md](catalogue-etoiles.md#4-bis-bande-photométrique-commune)) |
| Hipparcos Hp (Vega) | 4,93 | −26,64 | [W18] Table 3 (« Bessell Murphy Hp ») | Contrôle |
| Gaia G (Vega, bandes passantes DR2) | 4,67 | −26,90 | [CV18] § 3 | Contrôle ; les bandes passantes EDR3/DR3 diffèrent un peu de celles de DR2 (écart non chiffré ici, **NON VÉRIFIÉ**) |
| Bolométrique | 4,74 | −26,832 | [B2] (valeur correspondant à L☉ᴺ) | Hors CA-62 |

Contrôle de cohérence : la relation G − V de Gaia DR3 ([catalogue-etoiles.md § 4 bis](catalogue-etoiles.md#4-bis-bande-photométrique-commune)) donne
pour la couleur solaire BP − RP = 0,82 ([CV18]) G − V = −0,153, contre M_G − M_V = 4,67 − 4,81 = −0,14 : accord à
0,013 mag, dans la dispersion de la relation (0,030 mag).

Calcul de CA-62 (b) : `m☉ = M☉,V + 5 log₁₀(d / 10 pc)`, `d` = distance caméra–Soleil. `m_Sirius` est lue dans
`stars.csv` (même bande V) **et corrigée de la distance caméra–Sirius** : `m_Sirius(cam) = V_cat + 5 log₁₀(d_cam / d_cat)`,
`d_cat = 1/ϖ`. Sans cette correction le critère est faux à 10⁵ au : Sirius est à 1/ϖ = 2,637 pc = 543 900 au
(ϖ = 379,21 mas, V = −1,44, Hipparcos 1997, `I/239/hip_main`), donc une caméra à 10⁵ au du Soleil la voit jusqu'à
0,44 mag plus brillante ou 0,37 mag plus faible selon la direction.

| Distance caméra–Soleil | m☉ (V) | Rapport de flux Soleil / Sirius |
|---|---|---|
| 1 au | −26,762 | 1,345 × 10¹⁰ |
| 10³ au | −11,762 | 1,345 × 10⁴ |
| 10⁵ au, caméra perpendiculaire à la direction de Sirius | −1,762 | 1,391 (Sirius à −1,404) |
| 10⁵ au, caméra du côté opposé à Sirius | −1,762 | 1,886 |
| 10⁵ au, caméra déplacée **vers** Sirius | −1,762 | 0,896 : Sirius est plus brillante que le Soleil, mais à ≥ 134,7° de lui dans le ciel de la caméra (voir ci-dessous) |

CA-62 (c) suppose le Soleil dans le champ ; il est vrai pour toute position de la caméra à 10⁵ au. Justification
(calcul du 2026-10-21, revue adverse du lot A1) : Sirius ne dépasse le Soleil que si l'angle, vu du Soleil, entre la
direction de la caméra et celle de Sirius est inférieur à 37,8° ; la séparation Soleil–Sirius vue de la caméra vaut alors au moins 134,7°, donc
les deux ne sont jamais dans un même champ de 60°. Parmi les 20 étoiles les plus brillantes, seule Sirius peut dépasser
le Soleil à 10⁵ au (α Cen A, V = −0,01 à 1,34 pc, atteint −0,98 au mieux). La correction de distance de Sirius reste
obligatoire pour (b).

## Photométrie du rendu (R2)

Modèles, domaines de validité et calculs : [rendu-photometrie.md](rendu-photometrie.md).

| Grandeur | Valeur | Source | Statut |
|---|---|---|---|
| Assombrissement centre-bord du Soleil, loi quadratique `I(μ)/I(1) = a₀ + a₁ μ + a₂ μ²` (`SUN_LIMB_DARKENING`, ombres M2) | `a₀` = 0,29462 ; `a₁` = 0,98032 ; `a₂` = −0,27494 (λ = 552,200 nm) | [PS77] Table III, ligne 5522,00 Å (éq. 10, moindres carrés sur les points normaux) | Vérifié (2026-11-25). Remplace 0,30 / 0,93 / −0,23 (Allen via Wikipédia, non vérifié) ; effet en [ombres-eclipses.md § 1.2](ombres-eclipses.md#12-assombrissement-centre-bord) |
| Éclairement d'une source de magnitude V = 0 (`ZERO_MAGNITUDE_ILLUMINANCE_LUX`) | 2,54 × 10⁻⁶ lx, soit `m_V = −2,5 log₁₀ E − 13,99` | [CR14] § 2, qui cite *Allen's Astrophysical Quantities* 4ᵉ éd. (Cox) | Vérifié dans [CR14] ; source primaire non relue |
| Atmosphère terrestre de rendu (`atmosphere::EARTH`) : Rayleigh, Mie, ozone, échelles, g | voir [rendu-photometrie.md § 1.1](rendu-photometrie.md#11-modèle) | [HIL20] (code) | Vérifié contre le code ; paramétrisation de rendu, pas une atmosphère mesurée |
| Transmission des nuages et aérosols de la Lune cuivrée, facteur unique R = V = B (`AEROSOL_TRANSMISSION`, `T_aer`) | **0,12** (plage 0,07 à 0,15 pour Danjon L = 2 à 3) | Calage 2026-12-22, [ombres-eclipses.md § 3](ombres-eclipses.md#3-lune-cuivrée-lumière-réfractée-dans-lombre-de-la-terre) : photométrie de Hernitschek et al. 2008 et Schmude 2004, modèle clair de Mallama 2021, échelle de Danjon de Stothers 2004 et Keen 2019 | Dérivé, à un facteur ~1,5 près ; paramètre de rendu, pas une transmission mesurée |
| Albédo du sol de l'atmosphère de test | 0,294 | Albédo de Bond de la Terre, fiche reprise par `atmosphere::EARTH` (source à citer par son auteur) | Entrée de banc ; ce n'est pas un albédo de surface |
| Anneaux, I/F à α = 6°, F555W, `B_eff` = 4,5° : C / B / A | 0,1088 / 0,3665 / 0,3387 | [SF10] Table 5 | Vérifié |
| Anneaux, ϖP(6°) de la loi de couche classique, moyenne par aire sur la région de la Table 5 avec la bande réelle : C / B / A | 0,972 / 2,93 / 2,676 | Ajusté sur [SF10] Table 5 (6 élévations), loi [CFM18] éq. 3.5, bande `saturn_ring_alpha_4k.webp` (`tools/physics-lab/r2_rings_texture_fit.py`, 2026-11-04, seconde passe) | Dérivé ; résidu ≤ 2,0 % (C), 0 % à 4,5° et ≤ 22,0 % (B), ≤ 1,2 % (A). Remplace 0,96 / 2,93 / 2,71 (bande uniforme) |
| Anneaux, profondeur optique normale, même moyenne : C / B / A | 0,082 / 2 / 0,438 | C, A : même ajustement ; B : valeur des simulations de [SF10] § 4 (sans effet sur I/F) | C : cohérent avec τ_dyn = 0,1 de [SF10] § 4 ; A : cohérent avec « nominal τ ~ 0.5 » de [SF10] § 4 (vérifié) ; recoupement NSSDC (secondaire) : C 0,05-0,35, B 0,4-2,5, A 0,4-1,0 |
| Division de Cassini, ϖP et τ | ceux de C | — | **NON VÉRIFIÉ** (aucune mesure dans [SF10]) |
| Élévation du Soleil sur les anneaux, 2026-01-01 TDB | 3,58° (face sud) | Calcul : pôle IAU de Saturne + positions de `measurements/r2/framing.txt` | Calculé |

## Corps d'E1.2 : planètes au corps, lunes, aplatissement

Règles (détail : [lunes-et-aplatissement.md](lunes-et-aplatissement.md)) : (1) **GM d'une planète à lunes et de ses lunes = GM de
l'éphéméride de satellites** qui produit les vecteurs Horizons (sources déclarées `jup365_merged`, `sat441l`, `ura184_merged`,
`nep098_merged`, `plu060_merged`), jamais `GM_système DE440 − Σ lunes` ; (2) le global porte, pour chaque système non dissous,
`GM_B^glob = GM_k`, GM système de DE440 (`header.440`), le sous-système gardant `μ_S`, somme des GM simulés (planète, lunes
repliées, membres) ; résidu `δ_B = GM_k − μ_S` ([lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b), révisé le 2026-12-18 ; était `GM_B = μ_S`) ; (3) zonaux non normalisés, avec le rayon de référence de
la même éphéméride ; (4) valeurs copiées des fichiers avec tous leurs chiffres ; le script de build les relit dans les fichiers
`.cmt` et vérifie l'accord à 10⁻¹⁵ relatif.

### GM des planètes au corps et des lunes

km³ s⁻² (× 10⁹ pour m³ s⁻²). « Repliées » : GM ajouté à la planète (`μ_P' = μ_P + Σ`).

| Corps | NAIF | GM | Source | Incertitude ([SATS] ; éphéméride parfois différente) |
|---|---|---|---|---|
| Jupiter | 599 | 1,266865319003704 × 10⁸ | [JUP365] | — |
| Io | 501 | 5 959,915466180539 | [JUP365] | ± 0,00135 |
| Europe | 502 | 3 202,712099607295 | [JUP365] | ± 0,00181 |
| Ganymède | 503 | 9 887,832752719638 | [JUP365] | ± 0,00247 |
| Callisto | 504 | 7 179,283402579837 | [JUP365] | ± 0,00324 |
| Repliées de Jupiter | 505, 514, 515, 516 | 0,1645634534798259 + 0,030148 + 0,000139 + 0,002501 = 0,1973514535 | [JUP365] | — |
| Système simulé Jupiter `μ_S` | 5 | 1,267127618414429 × 10⁸ (« System » de JUP365) ; DE440 `GM5` = 1,267127641 × 10⁸ | [JUP365], [DE440] | écart −1,8 × 10⁻⁸ |
| Saturne | 699 | 3,793120623436167 × 10⁷ | [SAT441] | — |
| Titan | 606 | 8 978,137095521046 | [SAT441] | ± 0,00025 |
| Repliées de Saturne | 601 à 605, 612 | 2,503488768152587 + 7,210366688598896 + 41,21352885489587 + 73,11607172482067 + 153,9417519146563 + 0,0004757419551776972 = 277,9856837 | [SAT441] | — |
| Abandonnées de Saturne | 607, 608, 609 | 0,3704913747932265 ; 120,5151060137642 ; 0,5547860052791678 | [SAT441] | — |
| Système simulé Saturne `μ_S` | 6 | 3,794046235714 × 10⁷ (calcul) ; DE440 `GM6` = 3,79405848418 × 10⁷ | calcul | écart −3,2 × 10⁻⁶ |
| Uranus | 799 | 5,793950610340896 × 10⁶ | [URA182] | — |
| Ariel | 701 | 83,43074677282458 | [URA182] | [SATS] (URA111) : 83,5 ± 1,4 |
| Umbriel | 702 | 85,40300422326412 | [URA182] | 85,1 ± 1,9 |
| Titania | 703 | 222,8006351879754 | [URA182] | 226,9 ± 4,1 |
| Obéron | 704 | 214,2098399407347 | [URA182] | 205,3 ± 5,8 |
| Miranda (D112) | 705 | 4,105527241181560 | [URA182] | [SATS] (URA111) : 4,3 ± 0,2 |
| Repliée d'Uranus | 715 | 0,1275 (Puck) ; repliée en monopôle dans `μ_P'`, sans `ΔJ_n` ([lunes § 3.5](lunes-et-aplatissement.md#35-lunes-repliées--j_n-équivalents-membres-seulement)) ; `a` moyen 86 004 km (URA182, [JPL SSD sats/elem](https://ssd.jpl.nasa.gov/sats/elem/), consulté le 2026-11-25). Absente de l'oracle du 2026-11-23 (Uranus à son seul GM) : hypothèse de l'écart d'Obéron, [`TOL-63`](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12) | [URA182] | — |
| Système simulé Uranus `μ_S` | 7 | 5,794560687594262 × 10⁶ (« System » d'URA182.21, inchangé par D112 : Miranda y était repliée) ; DE440 `GM7` = 5,7945564 × 10⁶ | [URA182] | écart +7,4 × 10⁻⁷ |
| Neptune | 899 | 6,835099968446816 × 10⁶ | [NEP098] | — |
| Triton | 801 | 1 428,495462910464 | [NEP098] | [SATS] (NEP097) : 1 428,49546 ± 0,61603 |
| Repliées de Neptune | 803 à 808 | 0,008530281246540886 + 0,02358873197992170 + 0,1167318403814998 + 0,1898985039060690 + 0,2548437405693583 + 2,583422379120727 = 3,1770155 | [NEP098] | — |
| Système simulé Neptune `μ_S` | 8 | 6,836531640925204 × 10⁶ (« System » de NEP098, Néréide de GM nul) ; DE440 `GM8` = 6,83652710058 × 10⁶ | [NEP098] | écart +6,6 × 10⁻⁷ |
| Pluton | 999 | 869,3261226311508 | [PLU060] | — |
| Charon | 901 | 106,1011388236118 | [PLU060] | ± 0,3 |
| Abandonnées de Pluton | 902 à 905 | 1,496 × 10⁻³ ; 2,008 × 10⁻³ ; 6,04 × 10⁻⁵ ; 4,05 × 10⁻⁵ | [PLU060] | — |
| Système simulé Pluton `μ_S` | 9 | 975,4272615 (calcul) ; DE440 `GM9` = 975,5 | calcul | écart −7,5 × 10⁻⁵ |
| Mars (affichage) | 499 | 42 828,37485735626 | [MAR099] | — |
| Mars (dynamique) | 499 | `GM4` de DE440, 42 828,375816 (Phobos et Déimos repliés ; état = DE441 du barycentre `4`, reflet < 1 m ignoré, m1) | [DE440] | — |

Incertitudes des GM des planètes : **NON VÉRIFIÉES** (comme en E1.1).

### Lunes repliées : `a_f` et `ΔJ_n` figés (états du 2026-01-01)

**Décision de l'orchestrateur (revue CA-99, 2026-11-25)** : `a_f` est calculé **une seule fois**, sur les états Horizons du
**2026-01-01 00:00 TDB** (JD 2461041,5), quel que soit le T0 de la simulation ou du banc (2026, 1976, grille annuelle), puis
traité comme une constante ; la condition d'emploi `a_f ≤ 0,5 r_min` de
[lunes § 3.5](lunes-et-aplatissement.md#35-lunes-repliées--j_n-équivalents-membres-seulement) se juge sur les distances de la même
date. `a_f` = demi-grand axe osculateur à deux corps `1/a = 2/r − v²/(μ_P + μ_f)`, `μ_P` = GM de la planète seule, `μ_f` = GM de la
lune (table ci-dessus), vecteur planétocentrique Horizons (`CENTER='500@599'` etc., `REF_SYSTEM='ICRF'`, `VEC_CORR='NONE'`,
`TIME_TYPE='TDB'`), identique à `w_f − w_P` de `500@b` à l'arrondi. `ΔJ_n` avec le `R_ref` de la planète (table des zonaux).
Calcul astrophysicist du 2026-11-25 (script de session `a_f.py`, sources déclarées par Horizons : `jup365_merged`, `sat441l`,
`ura184_merged`, `nep098_merged`) ; le build recalcule ces valeurs et doit retrouver `a_f` à 1 m près et chaque `ΔJ_n` à 10⁻⁶
relatif près (arrondi de l'affichage).

| Système (`r_min` : membre le plus proche, 2026-01-01) | Lune repliée | `a_f` (km) | `a_f / r_min` | Dans `ΔJ_n` | `ΔJ2` | `ΔJ4` |
|---|---|---|---|---|---|---|
| Jupiter (Io, 422 255,6 km) | Amalthée (505) | 181 997,073 | 0,4310 | oui | 4,2091 × 10⁻⁹ | −2,0458 × 10⁻⁸ |
| | Thébé (514) | 222 379,614 | **0,5266** | **non** (GM replié seul) | — | — |
| | Adrastée (515) | 129 873,816 | 0,3076 | oui | 1,8104 × 10⁻¹² | −4,4810 × 10⁻¹² |
| | Métis (516) | 128 879,614 | 0,3052 | oui | 3,2078 × 10⁻¹¹ | −7,8185 × 10⁻¹¹ |
| | **Somme Jupiter** | | | | **4,242965 × 10⁻⁹** | **−2,054061 × 10⁻⁸** |
| Saturne (Titan, 1 187 070,3 km) | Mimas (601) | 186 022,578 | 0,1567 | oui | 3,1375 × 10⁻⁷ | −2,2372 × 10⁻⁶ |
| | Encelade (602) | 238 411,408 | 0,2008 | oui | 1,4843 × 10⁻⁶ | −1,7385 × 10⁻⁵ |
| | Téthys (603) | 294 975,056 | 0,2485 | oui | 1,2987 × 10⁻⁵ | −2,3285 × 10⁻⁴ |
| | Dioné (604) | 377 653,497 | 0,3181 | oui | 3,7766 × 10⁻⁵ | −1,1099 × 10⁻³ |
| | Rhéa (605) | 527 213,652 | 0,4441 | oui | 1,5497 × 10⁻⁴ | −8,8757 × 10⁻³ |
| | Hélène (612) | 377 411,049 | 0,3179 | oui | 2,4542 × 10⁻¹⁰ | −7,2033 × 10⁻⁹ |
| | **Somme Saturne** | | | | **2,075180 × 10⁻⁴** | **−1,023813 × 10⁻²** |
| Uranus (Miranda, 129 899,1 km) | Puck (715) | 86 051,657 | **0,6625** | **non** (GM replié seul) | — | — |
| | **Somme Uranus** | | | | **0** | **0** |
| Neptune (Triton, 354 736,4 km) | Naïade (803) | 48 294,071 | 0,1361 | oui | 2,3732 × 10⁻⁹ | −6,7693 × 10⁻⁹ |
| | Thalassa (804) | 50 139,689 | 0,1413 | oui | 7,0738 × 10⁻⁹ | −2,1749 × 10⁻⁸ |
| | Despina (805) | 52 588,086 | 0,1482 | oui | 3,8508 × 10⁻⁸ | −1,3024 × 10⁻⁷ |
| | Galatée (806) | 62 005,190 | 0,1748 | oui | 8,7089 × 10⁻⁸ | −4,0948 × 10⁻⁷ |
| | Larissa (807) | 73 592,494 | 0,2075 | oui | 1,6464 × 10⁻⁷ | −1,0905 × 10⁻⁶ |
| | Protée (808) | 117 674,003 | 0,3317 | oui | 4,2672 × 10⁻⁶ | −7,2264 × 10⁻⁵ |
| | **Somme Neptune** | | | | **4,566850 × 10⁻⁶** | **−7,392250 × 10⁻⁵** |

Lecture : Thébé sort de la condition (0,527 > 0,5) : son GM reste replié, sans `ΔJ_n` (effet de son `ΔJ2` de 1,2 × 10⁻⁹ : nul en
pratique). Le `ΔJ4` de Neptune (−7,4 × 10⁻⁵) dépasse en valeur absolue le J4 de la planète (−3,6 × 10⁻⁵), comme celui de Saturne ;
effet sur Triton `(R_ref/r)⁴ ΔJ4` ≈ 1,8 × 10⁻⁹ (calcul). Puck : `a_f` osculateur 86 051,7 km contre 86 004 km de demi-grand
axe moyen (JPL SSD), écart 0,05 %, sans effet sur la condition. La piste (b) de [lunes § 5.3](lunes-et-aplatissement.md#53-piste-b--champ-lointain-quadripolaire-moyen-piste-à-mesurer-non-retenue)
(non retenue) utiliserait ces mêmes `a_f`, pour toutes les repliées.

### Zonaux et rayons de référence

| Planète | `R_ref` (km) | J2 | J4 | Source |
|---|---|---|---|---|
| Jupiter | 71 492 | 1,46965063 × 10⁻² | −5,866085 × 10⁻⁴ | [JUP365] (`RADIUS`, `J502`, `J504`) |
| Saturne | 60 330 | 1,629061510215236 × 10⁻² | −9,351185734877162 × 10⁻⁴ | [SAT441] (`RADIUS`, `J602`, `J604`) |
| Uranus | 25 559 | 3,508966976546036 × 10⁻³ | −3,579347133056984 × 10⁻⁵ | [URA182] ; **pas** 4,035987277058390 × 10⁻³ du bloc URA184 (petites lunes) : [lunes-et-aplatissement.md § 4.3](lunes-et-aplatissement.md#43-uranus--j2-tranché-r28) |
| Neptune | 24 764 | 3,536205996177839 × 10⁻³ | −3,595236402334314 × 10⁻⁵ | [NEP098] |
| Terre | 6 378,1366 | 1,08262539 × 10⁻³ | non utilisé (−1,619898 × 10⁻⁶) | [DE440] `header.440` (`RE`, `J2E`, `J4E`), relu le 2026-11-23 |
| Mars | 3 396,0 | 1,956608633534895 × 10⁻³ | non utilisé | [MAR099] |
| Mercure | 2 440,0 | 5,029142693 × 10⁻⁵ (± 8,3 × 10⁻¹⁰, formelle) | non utilisé | [HGM008] : `C̄20` normalisé = −2,2491009859417 × 10⁻⁵ (± 3,72 × 10⁻¹⁰), `J2 = −√5 C̄20` (drapeau de normalisation = 1 dans l'en-tête) ; GM du modèle 22 031,863566 km³ s⁻² (la dynamique garde `GM1` de [DE440], écart 2,3 × 10⁻⁷ relatif, sans effet sur J2) |
| Vénus | 6 051,0 | 4,404435325 × 10⁻⁶ (± 1,5 × 10⁻⁹, formelle) | non utilisé | [MGN180] : `C̄20` = −1,96972335776 × 10⁻⁶ (± 6,745 × 10⁻¹⁰), `J2 = −√5 C̄20` (drapeau = 1) ; GM du modèle 324 858,592079 km³ s⁻² (`GM2` de [DE440] : 324 858,592, écart 2,4 × 10⁻¹⁰ relatif) |
| Pluton | — | 0 | — | [PLU060] (`J902 = 0`) |

**Mercure et Vénus (D104, décision de l'orchestrateur du 2026-11-25 : « aplatissement partout », aucune exclusion).** Même terme
que la Terre et Mars ([lunes § 3.3](lunes-et-aplatissement.md#33-zonal-j2-j4-de-la-planète)), J2 seul, ressenti à moins de
`R_app` ([lunes § 5.2](lunes-et-aplatissement.md#52-j2-des-masses-tests-rayon-dapplication)) : `R_app` = 6,67 × 10⁵ km (0,00446 au)
pour Mercure, 1,12 × 10⁶ km (0,00748 au) pour Vénus (calcul, `a_lim` = 10⁻¹³ m s⁻²). Les `R_ref` (2 440,0 et 6 051,0 km) sont
ceux des modèles de gravité, **pas** les rayons de forme (2 440,53 et 6 051,8 km). Domaine : les deux champs sont non
hydrostatiques (Vénus tourne en 243 j ; son J2 est 250 fois plus petit que celui de la Terre) ; les tesseraux, du même ordre que J2
(`C̄22` = 1,2458 × 10⁻⁵ pour Mercure, 8,578 × 10⁻⁷ pour Vénus, mêmes fichiers), sont ignorés comme pour toutes les planètes.
**Effet (information, calcul du 2026-11-25, script de session `mv_j2.py`)** : (1) sur l'orbite héliocentrique de la planète, le
couple Soleil–planète reçoit `1,5 μ☉ J2 R_ref²/a⁴` = 5,3 × 10⁻¹⁵ m s⁻² (Mercure ; Vénus 2,3 × 10⁻¹⁶), sous `a_lim` :
le Soleil est hors de `R_app`, le terme n'est **pas appliqué** (même règle que pour la Terre, 1,8 × 10⁻¹⁴ m s⁻²). S'il l'était,
l'écart à état initial égal serait de 5,7 m à + 10 ans et 59 m à + 100 ans pour Mercure, 0,49 et 4,3 m pour Vénus (deux corps,
orbite équatoriale, RK4 à pas fixe identique dans les deux calculs) ; comparaison : le J2 du Soleil, ignoré, ferait 2,1 et 22 km
sur Mercure par le même calcul. (2) Le terme agit donc sur les masses-tests et les corps massifs placés à moins de `R_app`
(survol, événement) : accélération relative `1,5 J2 (R_ref/r)²` de l'attraction, 7,5 × 10⁻⁵ (Mercure) et 6,6 × 10⁻⁶ (Vénus) au
ras de la surface.

### Figure des Galiléennes (JUP365)

| Lune | `R_s` (km, `S#RADEQ`) | `J2_s` | `C22_s` |
|---|---|---|---|
| Io | 1 829,4 | 1,8236 × 10⁻³ | 5,497 × 10⁻⁴ |
| Europe | 1 562,6 | 4,389 × 10⁻⁴ | 1,324 × 10⁻⁴ |
| Ganymède | 2 631,2 | 1,335 × 10⁻⁴ | 4,0 × 10⁻⁵ |
| Callisto | 2 410,3 | 3,66 × 10⁻⁵ | 1,0 × 10⁻⁵ |

### Pôles (IAU 2015, pck00011)

Rotation propre W, Soleil, Charon, Cérès, Pallas et Vesta : [orientation-corps.md § 3](orientation-corps.md#3-éléments). Terre et Lune : valeurs
du rapport IAU 2009, reprises par [PCK11] (le rapport 2015 n'en donne pas).

`T` en siècles juliens TDB depuis J2000 ; angles en degrés ; angles de précession-nutation en degrés et degrés par siècle.

| Corps | α₀ | δ₀ |
|---|---|---|
| Jupiter | 268,056595 − 0,006499 T + termes `BODY599_NUT_PREC_RA` (amplitudes ≤ 0,0021°) | 64,495303 + 0,002413 T + termes `BODY599_NUT_PREC_DEC` (≤ 0,0009°) ; angles `BODY5_NUT_PREC_ANGLES` |
| Saturne | 40,589 − 0,036 T | 83,537 − 0,004 T |
| Uranus | 257,311 | −15,175 |
| Neptune | 299,36 + 0,70 sin N | 43,46 − 0,51 cos N ; N = 357,85 + 52,316 T |
| Pluton (et Charon) | 132,993 | −6,163 |
| Terre | 0,00 − 0,641 T | 90,00 − 0,557 T (précession seule) |
| Mars | 317,269202 − 0,10927547 T + 0,000068 sin(198,991226 + 19139,4819985 T) + 0,000238 sin(226,292679 + 38280,8511281 T) + 0,000052 sin(249,663391 + 57420,7251593 T) + 0,000009 sin(266,183510 + 76560,6367950 T) + **0,419057 sin(79,398797 + 0,5042615 T)** | 54,432516 − 0,05827105 T + 0,000051 cos(122,433576 + 19139,9407476 T) + 0,000141 cos(43,058401 + 38280,8753272 T) + 0,000031 cos(57,663379 + 57420,7517205 T) + 0,000005 cos(79,476401 + 76560,6495004 T) + **1,591274 cos(166,325722 + 0,5042615 T)** |
| Lune (301) | 269,9949 + 0,0031 T − 3,8787 sin E1 − 0,1204 sin E2 + 0,07 sin E3 − 0,0172 sin E4 + 0,0072 sin E6 − 0,0052 sin E10 + 0,0043 sin E13 | 66,5392 + 0,013 T + 1,5419 cos E1 + 0,0239 cos E2 − 0,0278 cos E3 + 0,0068 cos E4 − 0,0029 cos E6 + 0,0009 cos E7 + 0,0008 cos E10 − 0,0009 cos E13 |
| Io (501) | 268,05 − 0,009 T + 0,094 sin J3 + 0,024 sin J4 | 64,5 + 0,003 T + 0,04 cos J3 + 0,011 cos J4 |
| Europe (502) | 268,08 − 0,009 T + 1,086 sin J4 + 0,06 sin J5 + 0,015 sin J6 + 0,009 sin J7 | 64,51 + 0,003 T + 0,468 cos J4 + 0,026 cos J5 + 0,007 cos J6 + 0,002 cos J7 |
| Ganymède (503) | 268,2 − 0,009 T − 0,037 sin J4 + 0,431 sin J5 + 0,091 sin J6 | 64,57 + 0,003 T − 0,016 cos J4 + 0,186 cos J5 + 0,039 cos J6 |
| Callisto (504) | 268,72 − 0,009 T − 0,068 sin J5 + 0,59 sin J6 + 0,01 sin J8 | 64,83 + 0,003 T − 0,029 cos J5 + 0,254 cos J6 − 0,004 cos J8 |
| Titan (606) | 39,4827 | 83,4279 |
| Miranda (705) | 257,43 + 4,41 sin U11 − 0,04 sin U17 | −15,08 + 4,25 cos U11 − 0,02 cos U17 |
| Ariel (701) | 257,43 + 0,29 sin U13 | −15,1 + 0,28 cos U13 |
| Umbriel (702) | 257,43 + 0,21 sin U14 | −15,1 + 0,2 cos U14 |
| Titania (703) | 257,43 + 0,29 sin U15 | −15,1 + 0,28 cos U15 |
| Obéron (704) | 257,43 + 0,16 sin U16 | −15,1 + 0,16 cos U16 |
| Triton (801) | 299,36 − 32,35 sin N8 − 6,28 sin N10 − 2,08 sin N11 − 0,74 sin N12 − 0,28 sin N13 − 0,11 sin N14 − 0,07 sin N15 − 0,02 sin N16 − 0,01 sin N17 | 41,17 + 22,55 cos N8 + 2,1 cos N10 + 0,55 cos N11 + 0,16 cos N12 + 0,05 cos N13 + 0,02 cos N14 + 0,01 cos N15 |
| Mercure (199) | 281,0103 − 0,0328 T | 61,4155 − 0,0049 T |
| Vénus (299) | 272,76 | 67,16 |

Contrôle Mars : à J2000, α₀ = 317,681°, δ₀ = 52,886°, égaux au pôle de MAR099 (`ZACPL4` = 317,6809, `ZDEPL4` = 52,8864) ; sans les
termes longs, 1,5° d'écart.

**Lunes, Lune, Mercure et Vénus (revue CA-99, 2026-11-25)** : modèles recopiés de [PCK11] par programme (script de session
`poles_md.py`, lecture des blocs `\begindata`), sans arrondi. Convention du fichier : `α₀ = α_c + α_t T + Σ_i A_i sin θ_i`,
`δ₀ = δ_c + δ_t T + Σ_i D_i cos θ_i`, `A_i` = `BODYnnn_NUT_PREC_RA[i]`, `D_i` = `BODYnnn_NUT_PREC_DEC[i]`, `θ_i` = i-ième couple
(constante, taux par siècle) de `BODYn_NUT_PREC_ANGLES` du système n (indices à partir de 1, termes nuls omis). Angles utilisés :

- BODY3 : E1 = 125,045 − 1935,5364525 T ; E2 = 250,089 − 3871,072905 T ; E3 = 260,008 + 475263,3328725 T ; E4 = 176,625 + 487269,629985 T ; E6 = 311,589 + 964468,49931 T ; E7 = 134,963 + 477198,869325 T ; E10 = 15,134 − 5806,6093575 T ; E13 = 25,053 + 473327,79642 T
- BODY5 : J3 = 283,9 + 4850,7 T ; J4 = 355,8 + 1191,3 T ; J5 = 119,9 + 262,1 T ; J6 = 229,8 + 64,3 T ; J7 = 352,25 + 2382,6 T ; J8 = 113,35 + 6070 T
- BODY7 : U11 = 102,23 − 2024,22 T ; U13 = 304,01 − 51,94 T ; U14 = 308,71 − 93,17 T ; U15 = 340,82 − 75,32 T ; U16 = 259,14 − 504,81 T ; U17 = 204,46 − 4048,44 T
- BODY8 : N8 = 177,85 + 52,316 T ; N10 = 355,7 + 104,632 T ; N11 = 533,55 + 156,948 T ; N12 = 711,4 + 209,264 T ; N13 = 889,25 + 261,58 T ; N14 = 1067,1 + 313,896 T ; N15 = 1244,95 + 366,212 T ; N16 = 1422,8 + 418,528 T ; N17 = 1600,65 + 470,844 T

Contrôles : U17 = 2 U11 (204,46 = 2 × 102,23 ; −4 048,44 = 2 × −2 024,22), d'où les termes `−0,04 sin 2U11`, `−0,02 cos 2U11`
de Miranda ; N10 à N17 = 2 N8 à 9 N8 (Triton). Charon : pôle de Pluton (`BODY901_POLE_*` = `BODY999_POLE_*`, aucun terme). Titan :
`BODY606_NUT_PREC_*` tous nuls. **Ordres de grandeur des termes** : Triton 32° (précession autour du pôle de Neptune), Miranda
4,4°, Lune 3,9° (α) et 1,5° (δ), Europe 1,1°, Callisto 0,59°, Ganymède 0,43°, autres ≤ 0,3° : un pôle tronqué aux termes
constants est faux d'autant ; tous les termes non nuls sont obligatoires. Usage : rendu, ombres (`TOL-78`) et, pour Mercure et
Vénus, le zonal (§ 3.3 de [lunes](lunes-et-aplatissement.md#33-zonal-j2-j4-de-la-planète)). Mercure : le pôle ajusté par
[HGM008] (α = 281,0082°, δ = 61,4164° à J2000, étiquette du produit) diffère de celui de [PCK11] de moins de 0,002° : [PCK11] retenu,
comme pour les autres corps. **Build** : les clés `BODY{301,501,502,503,504,606,701,702,703,704,705,801,901,199,299}_POLE_RA`,
`_POLE_DEC`, `_NUT_PREC_RA`, `_NUT_PREC_DEC` et `BODY{3,5,6,7,8}_NUT_PREC_ANGLES` sont relues dans `pck00011.tpc` et comparées
à cette table (égalité des décimales publiées).

### Formes et rayons

Ellipsoïdes de révolution (collision, rendu, ombres), [PCK11] `BODY*_RADII`, équatorial / polaire (km) : Terre 6 378,1366 /
6 356,7519 ; Mars 3 396,19 / 3 376,20 ; Jupiter 71 492 / 66 854 ; Saturne 60 268 / 54 364 ; Uranus 25 559 / 24 973 ; Neptune
24 764 / 24 341 (niveau 1 bar pour les géantes) ; Mercure 2 440,53 / 2 438,26 ; Vénus 6 051,8 (sphère) ; Pluton 1 188,3 (sphère). Lunes : sphères de rayon moyen [SATS] : Io 1 821,49 ± 0,50 ;
Europe 1 560,80 ± 0,30 ; Ganymède 2 631,20 ± 1,70 ; Callisto 2 410,30 ± 1,50 ; Titan 2 574,76 ± 0,02 ; Miranda 235,8 ± 0,7 ; Ariel 578,9 ± 0,6 ; Umbriel
584,7 ± 2,8 ; Titania 788,9 ± 1,8 ; Obéron 761,4 ± 2,6 ; Triton 1 352,60 ± 2,40 ; Charon 606,0 ± 0,5. Triaxiaux de [PCK11] pour Io,
Europe, Titan, Ariel, Miranda (240,4 × 234,2 × 232,9 km) : rendu seulement, au choix de render-dev.

**Rendu des corps aplatis (revue du lot 2b, 2026-12-03).** (1) Le rendu dessine l'ellipsoïde avec **exactement** `a` et `c`
ci-dessus, lus à la même source que la forme de collision (`equatorial_polar_m` des données des sous-systèmes, lot 1f) ; les ombres
(ellipsoïde occultant) aussi. Si l'utilisateur change le rayon, `a` et `c` suivent l'échelle `k = radius_m / 58 232 km` (Saturne), comme la forme de contact
(`nbody_aim.rs`) ; correctif `c755c7e`. L'ellipsoïde de même volume que `BodyDraw::radius_m` est **refusé** : pour Saturne il donne 60 272 /
54 368 km, car 58 232 km ([PHYS], rayon moyen volumique) ≠ `(a²c)^(1/3)` = 58 228 km ([PCK11]) ; la surface dessinée est alors à 4 km
de la surface de contact (2 px à 2 km/px) et CA-112 (±1 px) n'est plus tenu dès que le rayon du disque dépasse ~15 000 px.
(2) **Latitude de plaquage des textures : planétocentrique**, `φc = asin(r̂·k̂)`, `r` = vecteur centre → point de surface dans le
repère du pôle IAU (`k̂`). Ni la latitude réduite `β` (composante polaire du point ramené à la sphère, utilisée au premier passage du lot 2b, corrigée par
`6958635` : jusqu'à
2,95° de la planétocentrique vers 45°, ~20 px sur un disque de 600 px), ni la planétographique `φg = asin(n̂·k̂)` (normale ; jusqu'à
5,90° de la planétocentrique pour Saturne). La convention de la texture livrée (Solar System Scope `8k_saturn.jpg`,
`assets/LICENSES.md`) n'est **pas documentée par sa source (NON VÉRIFIÉ)**, et la carte ne porte aucun repère datable (pas
d'hexagone polaire, bandes lissées et non centrées sur l'équateur ; examen de `assets/textures/saturn_4k.webp` le 2026-12-03). Choix :
planétocentrique, comme les mosaïques de l'USGS (« Latitude Type: Planetocentric » des cartes de Japet et d'Encelade,
astrogeology.usgs.gov, consultées le 2026-12-03) et le repère du corps de la simulation. À revoir si une carte sourcée de Saturne à
latitude planétographique est adoptée : passer alors à `asin(n̂·k̂)`. Les ombres sont géométriques et ne dépendent pas de ce choix.

Densités moyennes [SATS] (g cm⁻³ ; cratère et Roche) : Io 3,5276 ; Europe 3,0130 ; Ganymède 1,9416 ; Callisto 1,8340 ; Titan 1,8814 ;
Miranda 1,178 ; Ariel 1,539 ; Umbriel 1,523 ; Titania 1,653 ; Obéron 1,664 ; Triton 2,0649 ; Charon 1,853. Le code les recalcule depuis le GM et le
rayon (comme en E1.1) ; écart attendu aux valeurs [SATS] ≤ 3 % (GM d'une autre éphéméride pour les lunes d'Uranus).

## Choix barycentre ou corps

Un corps simulé sans ses satellites doit être représenté par le **barycentre de son système** avec le **GM du système** :

- Le centre d'une planète oscille autour du barycentre de son système. Prendre la position du centre avec le GM du
  système donnerait une vitesse initiale fausse (vitesse orbitale autour du barycentre incluse), d'où une orbite
  héliocentrique erronée qui diverge rapidement.
- Ordres de grandeur (dérivés de [ASTRO]/[PHYS], calcul du 2026-10-11, estimation) : décalage centre–barycentre de
  Saturne ~300 km (Titan) pour un rayon de 58 232 km ; de Jupiter quelques centaines de km ; de Mars < 1 m.
  **Pluton : ~2 100 km**, plus grand que le rayon de Pluton (1188 km), car Charon a ~12 % de la masse du système.

Choix R1 : Mercure 199, Vénus 299, Terre 399, Lune 301 (corps) ; Mars 4, Jupiter 5, Saturne 6, Uranus 7, Neptune 8,
Pluton 9 (barycentres). Conséquence pour Pluton : sphère de collision et rendu centrés au barycentre, donc à
~2 100 km de la vraie position de Pluton (point ouvert P1 du [README](README.md#points-ouverts-décisions-à-présenter-pas-tranchées-ici)).
En R1.1 (EF-04), chaque planète dont les lunes sont ajoutées repasse au corps (5 → 599, etc.). **E1.2 (D99, D100)** : Mars au corps
499 (GM `GM4`, état DE441 de `4` : le décalage centre–barycentre < 1 m est ignoré), Jupiter, Saturne, Uranus, Neptune et Pluton au corps dans leur sous-système, le global portant le barycentre
([§ Corps d'E1.2](#corps-de12--planètes-au-corps-lunes-aplatissement)).

## Ce que ces paramètres ignorent

- Aplatissement (J2) du Soleil (`J2SUN` = 2,196 × 10⁻⁷ dans [DE440]) : ignoré (celui des planètes entre en E1.2, D104) ; effet sur la
  précession de Mercure ≈ 42,98 × 3 × 10⁻⁴ × (J2/10⁻⁷) ″/siècle (Will 2014, Living Rev. Relativ. 17:4, éq. 65),
  soit ~0,03 ″/siècle pour J2 = 2,2 × 10⁻⁷, négligeable devant les 42,98 ″/siècle du terme 1PN.
- Perte de masse du Soleil (`GMSDOT` = −9 × 10⁻¹⁴ dans [DE440], unité de l'en-tête non vérifiée) : ignorée en R1.
- Les 343 astéroïdes et les objets transneptuniens de DE440 autres que Cérès, Pallas, Vesta : ignorés (cause
  principale des écarts à 100 ans, voir [validation.md](validation.md#résultats-du-banc-préliminaire-2026-10-11)).
