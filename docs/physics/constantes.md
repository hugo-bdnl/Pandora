# Constantes et paramètres des corps

_Version : 2026-10-18 (GM☉). Toutes les sources ont été consultées le 2026-10-11 sauf mention contraire._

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
