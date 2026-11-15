# Constantes et paramètres des corps

_Version : 2026-10-20 (lot A1 de la spec 003 : Soleil dans la Galaxie, magnitudes du Soleil), 2026-11-04 (photométrie du rendu, lot R2). Toutes les sources ont été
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
| [IAU06] | Capitaine, N., Wallace, P. T., Chapront, J. 2003, « Expressions for IAU 2000 precession quantities », A&A 412(2):567-586, doi:10.1051/0004-6361:20031539 ; précession P03 adoptée par IAU 2006 Résolution B1 | IERS Conventions 2010 (TN 36), chap. 5, PDF iers-conventions.obspm.fr/content/chapter5/icc5.pdf, relu le 2026-11-13 : ε₀ = 84 381,406″ « IAU 2006 value for the obliquity of the ecliptic at J2000.0 » (texte sous l'éq. 5.22 et description de la précession IAU 2006, valeur issue de Chapront et al. 2002 ; IAU 2000 : 84 381,448″), référence bibliographique conforme |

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
| Éclairement d'une source de magnitude V = 0 (`ZERO_MAGNITUDE_ILLUMINANCE_LUX`) | 2,54 × 10⁻⁶ lx, soit `m_V = −2,5 log₁₀ E − 13,99` | [CR14] § 2, qui cite *Allen's Astrophysical Quantities* 4ᵉ éd. (Cox) | Vérifié dans [CR14] ; source primaire non relue |
| Atmosphère terrestre de rendu (`atmosphere::EARTH`) : Rayleigh, Mie, ozone, échelles, g | voir [rendu-photometrie.md § 1.1](rendu-photometrie.md#11-modèle) | [HIL20] (code) | Vérifié contre le code ; paramétrisation de rendu, pas une atmosphère mesurée |
| Albédo du sol de l'atmosphère de test | 0,294 | Albédo de Bond de la Terre, fiche reprise par `atmosphere::EARTH` (source à citer par son auteur) | Entrée de banc ; ce n'est pas un albédo de surface |
| Anneaux, I/F à α = 6°, F555W, `B_eff` = 4,5° : C / B / A | 0,1088 / 0,3665 / 0,3387 | [SF10] Table 5 | Vérifié |
| Anneaux, ϖP(6°) de la loi de couche classique, moyenne par aire sur la région de la Table 5 avec la bande réelle : C / B / A | 0,972 / 2,93 / 2,676 | Ajusté sur [SF10] Table 5 (6 élévations), loi [CFM18] éq. 3.5, bande `saturn_ring_alpha_4k.webp` (`tools/physics-lab/r2_rings_texture_fit.py`, 2026-11-04, seconde passe) | Dérivé ; résidu ≤ 2,0 % (C), 0 % à 4,5° et ≤ 22,0 % (B), ≤ 1,2 % (A). Remplace 0,96 / 2,93 / 2,71 (bande uniforme) |
| Anneaux, profondeur optique normale, même moyenne : C / B / A | 0,082 / 2 / 0,438 | C, A : même ajustement ; B : valeur des simulations de [SF10] § 4 (sans effet sur I/F) | C : cohérent avec τ_dyn = 0,1 de [SF10] § 4 ; A : cohérent avec « nominal τ ~ 0.5 » de [SF10] § 4 (vérifié) ; recoupement NSSDC (secondaire) : C 0,05-0,35, B 0,4-2,5, A 0,4-1,0 |
| Division de Cassini, ϖP et τ | ceux de C | — | **NON VÉRIFIÉ** (aucune mesure dans [SF10]) |
| Élévation du Soleil sur les anneaux, 2026-01-01 TDB | 3,58° (face sud) | Calcul : pôle IAU de Saturne + positions de `measurements/r2/framing.txt` | Calculé |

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
En R1.1 (EF-04), chaque planète dont les lunes sont ajoutées repasse au corps (5 → 599, etc.).

## Ce que ces paramètres ignorent

- Aplatissement (J2) des planètes et du Soleil (`J2SUN` = 2,196 × 10⁻⁷ dans [DE440]) : hors R1 ; effet sur la
  précession de Mercure ≈ 42,98 × 3 × 10⁻⁴ × (J2/10⁻⁷) ″/siècle (Will 2014, Living Rev. Relativ. 17:4, éq. 65),
  soit ~0,03 ″/siècle pour J2 = 2,2 × 10⁻⁷, négligeable devant les 42,98 ″/siècle du terme 1PN.
- Perte de masse du Soleil (`GMSDOT` = −9 × 10⁻¹⁴ dans [DE440], unité de l'en-tête non vérifiée) : ignorée en R1.
- Les 343 astéroïdes et les objets transneptuniens de DE440 autres que Cérès, Pallas, Vesta : ignorés (cause
  principale des écarts à 100 ans, voir [validation.md](validation.md#résultats-du-banc-préliminaire-2026-10-11)).
