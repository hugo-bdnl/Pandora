# Lot 4b : banc physique long d'E1.2 (CA-102, CA-103, CA-104, CA-114 (b))

Date : 2026-12-17 / 18 (horloge de l'environnement : UTC). Commit de base : `8b3d5ef` (branche `feat/e1.2-4a`), arbre avec les fichiers nouveaux de ce lot
(`crates/world/tests/e12_4b_bench.rs`, `tools/event_bench/`, `measurements/q4-e1.2/`, `measurements/4b/`), rien de commité.
Machine : poste de dev de l'owner (Ryzen 5 5500, 12 fils logiques), **non mis au repos** ; aucun critère de ce lot n'est un critère de temps.
Env : `CARGO_BUILD_JOBS=6 PANDORA_REQUIRE_TEXTURES=1`. Verdicts : PASS, FAIL, ou **C7** (écart chiffré présenté, spec 004 § 10 : seuil d'alerte de `TOL-63`
dépassé, exigence D103 tenue ou absente). Rapport de banc demandé par CA-102 : `measurements/q4-e1.2/` (README, tableaux, CSV).

## 0. Synthèse

| CA | Verdict | Détail |
|---|---|---|
| CA-102 | **FAIL** sur une cellule, le reste PASS | Soleil, + 10 ans depuis 1976-01-01 : **3,037 km pour 3 km** (`TOL-06`, marge 0,99, dépassement de 1,2 %) ; mêmes 3,035 km sur le chemin « un seul bloc » (donc pas le découpage en sous-systèmes) ; Q4 d'E1.1 sur la même cellule : 0,389 km. Les 51 autres lignes (corps x horizon avec seuil) passent (marge mini 1,11 : Pluton, `TOL-62` à + 10 ans). Cause non établie |
| CA-103 | **PASS** pour la Lune (`TOL-74`) et pour l'exigence D103 des galiléennes ; **C7** pour 5 lunes sur 12 contre le seuil d'alerte de `TOL-63` | Obéron (2026 : 5,83 km pour 2 à + 1 an, 59,1 km pour 15 à + 10 ans), plus, depuis T0 = 1976, Europe, Ganymède, Io, Umbriel. Au T0 de référence 2026-01-01 seule Obéron dépasse |
| CA-104 (a) | **PASS** | Lune : 44,14 s au pire (contact U3) pour ±60 s (marge 1,36) ; galiléennes : 0,87 s pour ±120 s, Callisto 12,8 s (marge 9,4) |
| CA-104 (b) | **PASS** | Maxima 2026 contre NASA : -2,9 s et -1,9 s pour ±30 s ; rayons de l'ombre et de la pénombre à 0,0007 et 0,0009 degré pour 0,005 |
| CA-114 (b) | **PASS** (TOL-38, TOL-39, TOL-40, TOL-48) ; **TOL-40b : écart chiffré, information, non bloquant, identique avec et sans J2** | Voir § 5 |

## 1. CA-102 : barycentres et décalage planétocentrique (`TOL-01` à `TOL-06`, `TOL-62`)

Méthode : monde du produit (26 corps massifs, sous-systèmes, J2 / J4, sans masses-tests), `World::advance_to` jusqu'aux nœuds de la grille quotidienne qui
encadrent l'horizon (365 et 366 j, 3 652 et 3 653 j, 36 525 j), comparé aux états du jeu de données (`data/ephemeris/` et `data/ephemeris-subsystems/`, vecteurs
Horizons / DE441 extraits le 2026-10-27 pour les barycentres et le global, le 2026-12-01 pour les sous-systèmes, jamais produits par le simulateur) ; le pire des deux nœuds est retenu. Cellules exigées de D70 (`validation.md`) : + 1 an aux 4 T0
(1976-01-01, 1976-07-01, 2026-01-01, 2076-01-01), + 10 ans aux 3 premiers, + 100 ans aux 2 premiers ; les 3 autres cellules (2026 + 100 ans, 2076 + 10 et + 100 ans) et le nœud de 366 j de 2076 + 1 an sont hors plage (après 2076-12-31) et non mesurés.
Test : `pandora-world::e12_4b_bench cell_*` (`#[ignore]`). Brut : `measurements/4b/cell-*.txt`. Détail (1 ligne par T0, horizon, corps) :
`measurements/q4-e1.2/ca102-ca103-cellules.csv`. Chaque cellule du tableau : `écart (km) / seuil (km) (marge) [T0 le plus défavorable]`.

### 1.1 Corps du global (position barycentrique)

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Ceres | TOL-05 | 0.7654 / 3 (x3.92) [1976-01-01] | 14.55 / 60 (x4.12) [2026-01-01] | 695.5 / 6000 (x8.63) [1976-07-01] | PASS |
| Earth | TOL-01 | 0.08245 / 1 (x12.13) [1976-01-01] | 3.385 / 10 (x2.95) [1976-07-01] | 34.51 / 100 (x2.90) [1976-07-01] | PASS |
| Mars | TOL-01 | 0.1792 / 1 (x5.58) [1976-01-01] | 4.079 / 10 (x2.45) [1976-07-01] | 41.61 / 100 (x2.40) [1976-07-01] | PASS |
| Mercury | TOL-01 | 0.2321 / 1 (x4.31) [1976-07-01] | 2.083 / 10 (x4.80) [1976-01-01] | 44.6 / 100 (x2.24) [1976-07-01] | PASS |
| Moon | TOL-04 | 3.924 / 60 (x15.29) [1976-07-01] | 36.79 / 600 (x16.31) [1976-01-01] | 399.8 / 5000 (x12.51) [1976-01-01] | PASS |
| Pallas | TOL-05 | 0.1432 / 3 (x20.94) [1976-07-01] | 4.491 / 60 (x13.36) [1976-07-01] | 111.4 / 6000 (x53.87) [1976-01-01] | PASS |
| Sun | TOL-06 | 0.05244 / 1 (x19.07) [1976-01-01] | 3.037 / 3 (x0.99) [1976-01-01] | 28.91 / 100 (x3.46) [1976-01-01] | FAIL |
| Venus | TOL-01 | 0.06522 / 1 (x15.33) [2076-01-01] | 3.162 / 10 (x3.16) [1976-01-01] | 29.04 / 100 (x3.44) [1976-01-01] | PASS |
| Vesta | TOL-05 | 0.1368 / 3 (x21.92) [2076-01-01] | 20.03 / 60 (x3.00) [1976-01-01] | 237.6 / 6000 (x25.26) [1976-07-01] | PASS |

### 1.2 Barycentres de système (position barycentrique, `TOL-02`, `TOL-03`)

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Jupiter | TOL-02 | 0.1366 / 1 (x7.32) [2026-01-01] | 6.659 / 50 (x7.51) [1976-07-01] | 44.06 / 500 (x11.35) [1976-01-01] | PASS |
| Neptune | TOL-03 | 0.06685 / 1 (x14.96) [1976-01-01] | 6.864 / 50 (x7.28) [2026-01-01] | 886.5 / 3000 (x3.38) [1976-01-01] | PASS |
| Pluto | TOL-03 | 0.1248 / 1 (x8.01) [2026-01-01] | 13.3 / 50 (x3.76) [2026-01-01] | 613 / 3000 (x4.89) [1976-07-01] | PASS |
| Saturn | TOL-02 | 0.01204 / 1 (x83.07) [1976-01-01] | 3.449 / 50 (x14.50) [1976-01-01] | 62.54 / 500 (x7.99) [1976-01-01] | PASS |
| Uranus | TOL-02 | 0.02118 / 1 (x47.22) [2026-01-01] | 1.75 / 50 (x28.58) [1976-01-01] | 107.4 / 500 (x4.65) [1976-01-01] | PASS |

### 1.3 Décalage planétocentrique de chaque planète (`TOL-62`, + 1 et + 10 ans ; + 100 ans en information)

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Jupiter | TOL-62 | 0.000786 / 0.1 (x127.23) [2076-01-01] | 0.01184 / 0.1 (x8.44) [1976-01-01] | 0.1232 / - [1976-01-01] | PASS |
| Neptune | TOL-62 | 0.002336 / 0.1 (x42.81) [1976-07-01] | 0.02266 / 0.2 (x8.82) [1976-07-01] | 0.2278 / - [1976-07-01] | PASS |
| Pluto | TOL-62 | 0.4485 / 1 (x2.23) [1976-01-01] | 4.492 / 5 (x1.11) [1976-01-01] | 44.86 / - [1976-01-01] | PASS |
| Saturn | TOL-62 | 0.04396 / 15 (x341.26) [2076-01-01] | 0.4013 / 16 (x39.87) [1976-07-01] | 3.937 / - [1976-07-01] | PASS |
| Uranus | TOL-62 | 0.000585 / 0.2 (x341.88) [1976-01-01] | 0.00565 / 1 (x176.99) [1976-01-01] | 0.05069 / - [1976-01-01] | PASS |

### 1.4 Le FAIL : Soleil, `TOL-06`, + 10 ans

| T0 | + 1 an (km) | + 10 ans (km, pire des 2 nœuds) | + 100 ans (km) | E1.1 (Q4, sim, 14 corps) à + 10 ans |
|---|---|---|---|---|
| 1976-01-01 | 0,0524 | **3,037** (seuil 3) | 28,91 | 0,389 |
| 1976-07-01 | 0,0446 | 2,796 (marge 1,07) | 27,18 | 0,314 |
| 2026-01-01 | 0,0281 | 1,990 (marge 1,51) | hors plage | 0,731 |

Le dépassement est de 1,2 % sur une cellule, mais la dégradation par rapport à E1.1 à + 10 ans est de x2,7 à x8,9 sur le Soleil, jusqu'à x7,5 sur Vénus, x4,8 sur Mars et x1,7 sur la Terre
(`measurements/4b/q4-e11-contre-e12-global.md`, construit à partir de `measurements/4a/q4-ignored-sim.log`) ; la Lune s'améliore (x0,2, J2 terrestre). Diagnostic fait : le même écart (3,035 km) sort du chemin « un seul bloc de 26 corps »
(`diag_single_block_1976_ten_years`, `measurements/4b/diag-bloc-unique-1976.txt`), donc **le découpage en sous-systèmes n'est pas en cause**. Vérifié : les 14 GM de `data/bodies/bodies.json` sont ceux de `r1-massive.json` (E1.1), l'impulsion totale du jeu de départ
de 1976-01-01 donne une vitesse du barycentre de 1,94e-5 m/s (6,1 km en 10 ans, identique en E1.1) ; le jeu de GM du global d'E1.2 (planètes effectives, lunes repliées) n'a PAS été comparé à celui d'E1.1.
Reste le modèle commun d'E1.2 (J2 terrestre dans le global, planètes effectives) ou le montage du monde du produit : **non diagnostiqué plus avant** (hors périmètre de la QA).

## 2. CA-103 : lunes (`TOL-63`) et Lune (`TOL-74`)

Même méthode et mêmes sorties que § 1. Écart planétocentrique `|(rho_m - rho_P')_sim - (w_m - w_P)_Horizons|` à + 1 et + 10 ans ; Lune géocentrique à + 1, + 10, + 100 ans.
Règle de verdict : PASS si écart <= seuil d'alerte ; **C7** si l'alerte est dépassée sans dépasser l'exigence D103 (galiléennes) ou si aucune exigence n'existe (autres lunes) ; FAIL si l'exigence D103 est dépassée.

### 2.1 Au T0 de référence 2026-01-01 (celui de l'oracle de `tolerances.md`)

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Ariel | TOL-63 | 2.872 / 25 (x8.70) [2026-01-01] | 37.81 / 210 (x5.55) [2026-01-01] | n/a | PASS |
| Callisto | TOL-63 | 9.087 / 30 (x3.30) ; exigence 950 [2026-01-01] | 91.56 / 300 (x3.28) ; exigence 950 [2026-01-01] | n/a | PASS |
| Charon | TOL-63 | 2.285 / 7 (x3.06) [2026-01-01] | 22.72 / 70 (x3.08) [2026-01-01] | n/a | PASS |
| Europa | TOL-63 | 0.6763 / 10 (x14.79) ; exigence 1600 [2026-01-01] | 11.59 / 60 (x5.18) ; exigence 1600 [2026-01-01] | n/a | PASS |
| Ganymede | TOL-63 | 0.7587 / 6 (x7.91) ; exigence 1300 [2026-01-01] | 6.021 / 45 (x7.47) ; exigence 1300 [2026-01-01] | n/a | PASS |
| Io | TOL-63 | 1.712 / 20 (x11.68) ; exigence 2000 [2026-01-01] | 12.84 / 30 (x2.34) ; exigence 2000 [2026-01-01] | n/a | PASS |
| Miranda | TOL-63 | 1.416 / 40 (x28.25) [2026-01-01] | 18.67 / 400 (x21.42) [2026-01-01] | n/a | PASS |
| Oberon | TOL-63 | 5.834 / 2 (x0.34) [2026-01-01] | 59.08 / 15 (x0.25) [2026-01-01] | n/a | C7 |
| Titan | TOL-63 | 164.1 / 500 (x3.05) [2026-01-01] | 1564 / 5000 (x3.20) [2026-01-01] | n/a | PASS |
| Titania | TOL-63 | 2.907 / 26 (x8.94) [2026-01-01] | 28.53 / 260 (x9.11) [2026-01-01] | n/a | PASS |
| Triton | TOL-63 | 5.587 / 25 (x4.47) [2026-01-01] | 55.56 / 220 (x3.96) [2026-01-01] | n/a | PASS |
| Umbriel | TOL-63 | 1.936 / 20 (x10.33) [2026-01-01] | 20.59 / 190 (x9.23) [2026-01-01] | n/a | PASS |

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Moon | TOL-74 | 3.91 / 12 (x3.07) [2026-01-01] | 38.85 / 50 (x1.29) [2026-01-01] | n/a | PASS |

### 2.2 Pire cas sur les 4 T0 (1976-01-01, 1976-07-01, 2026-01-01, 2076-01-01)

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Ariel | TOL-63 | 11.41 / 25 (x2.19) [1976-07-01] | 122.6 / 210 (x1.71) [1976-07-01] | 2089 / - [1976-07-01] | PASS |
| Callisto | TOL-63 | 9.087 / 30 (x3.30) ; exigence 950 [2026-01-01] | 91.56 / 300 (x3.28) ; exigence 950 [2026-01-01] | 720.6 / - ; exigence 950 [1976-01-01] | PASS |
| Charon | TOL-63 | 4.124 / 7 (x1.70) [1976-01-01] | 41.3 / 70 (x1.70) [1976-01-01] | 412.4 / - [1976-01-01] | PASS |
| Europa | TOL-63 | 13.52 / 10 (x0.74) ; exigence 1600 [1976-01-01] | 33.41 / 60 (x1.80) ; exigence 1600 [1976-01-01] | 422.7 / - ; exigence 1600 [1976-01-01] | C7 |
| Ganymede | TOL-63 | 9.326 / 6 (x0.64) ; exigence 1300 [1976-01-01] | 99.94 / 45 (x0.45) ; exigence 1300 [1976-01-01] | 997.9 / - ; exigence 1300 [1976-01-01] | C7 |
| Io | TOL-63 | 8.316 / 20 (x2.41) ; exigence 2000 [1976-07-01] | 46.68 / 30 (x0.64) ; exigence 2000 [1976-07-01] | 485 / - ; exigence 2000 [1976-07-01] | C7 |
| Miranda | TOL-63 | 15.51 / 40 (x2.58) [2076-01-01] | 161 / 400 (x2.48) [1976-07-01] | 2281 / - [1976-07-01] | PASS |
| Oberon | TOL-63 | 5.834 / 2 (x0.34) [2026-01-01] | 59.08 / 15 (x0.25) [2026-01-01] | 276.8 / - [1976-01-01] | C7 |
| Titan | TOL-63 | 185.7 / 500 (x2.69) [2076-01-01] | 1696 / 5000 (x2.95) [1976-07-01] | 1.664e+04 / - [1976-07-01] | PASS |
| Titania | TOL-63 | 6.921 / 26 (x3.76) [2076-01-01] | 38.96 / 260 (x6.67) [1976-07-01] | 390.1 / - [1976-07-01] | PASS |
| Triton | TOL-63 | 11.18 / 25 (x2.24) [1976-07-01] | 108.5 / 220 (x2.03) [1976-07-01] | 1090 / - [1976-07-01] | PASS |
| Umbriel | TOL-63 | 29.05 / 20 (x0.69) [1976-01-01] | 288.7 / 190 (x0.66) [1976-01-01] | 2783 / - [1976-01-01] | C7 |

| Corps | Seuil | + 1 an | + 10 ans | + 100 ans | Verdict |
|---|---|---|---|---|---|
| Moon | TOL-74 | 3.916 / 12 (x3.06) [1976-07-01] | 38.85 / 50 (x1.29) [2026-01-01] | 398.1 / 1200 (x3.01) [1976-01-01] | PASS |

Obéron (signalée par le SUIVIS du lot 0d) : **5,834 km pour 2 km à + 1 an (x2,9) et 59,08 km pour 15 km à + 10 ans (x3,9)** au T0 2026 (lot 1c : 5,83 / 59,09, B0 : 5,84 / 59,09 : stable) ;
2,77 / 27,9 km à 1976-01-01 ; 2,22 km à 2076-01-01 (+ 1 an). L'exigence D103 ne porte que sur les galiléennes et la Lune : **aucune exigence pour Obéron**, donc écart C7 à présenter
avec ses mesures. Hypothèse du lot 1c (Puck, non vérifiée) : non reprise ici.

Les autres dépassements d'alerte (C7) n'existent que depuis T0 = 1976 : Europe 13,52 km pour 10 (+ 1 an), Ganymède 9,33 pour 6 (+ 1 an) et 99,94 pour 45 (+ 10 ans), Io 46,68 pour 30 (+ 10 ans, 1976-07-01),
Umbriel 29,05 pour 20 et 288,7 pour 190. L'exigence D103 des galiléennes est tenue avec une marge d'au moins x13 (Ganymède, 99,94 km pour 1 300 km). Les seuils d'alerte de `TOL-63` ont été fixés
sur l'oracle à T0 2026 (colonne « Oracle » de `tolerances.md`) : **leur validité à d'autres T0 est une question pour l'astrophysicist**.

## 3. CA-104 : instants d'événements

### 3.1 Méthode

Un seul module de détection (`tools/event_bench/detect.py`, `geometry.py`), appliqué à deux trajectoires : Horizons (`tools/event_bench/fetch.py`, requêtes sauvegardées dans
`measurements/q4-e1.2/horizons/*.csv` avec requête, source et date) et Pandora (`ca104_dump_trajectories`, positions et vitesses du monde du produit aux mêmes instants, T0 = 2026-01-01,
`measurements/q4-e1.2/pandora/*.csv`). Géométrie de `ombres-eclipses.md` : temps de lumière § 2 (tau_0 puis 2 applications, récepteur au centre), Terre = ellipsoïde pck00011 agrandi de 1/85 (§ 1.3),
maximum d'une éclipse de Lune = distance minimale du centre de la Lune à l'axe de l'ombre, contacts U1 à U4 avec le cône d'ombre agrandi ; maximum d'une éclipse de Soleil = distance minimale de l'axe
de l'ombre de la Lune au centre de la Terre ; transit d'ombre = l'axe Soleil-lune touche l'ellipsoïde de Jupiter (71 492 / 66 854 km, métrique aplatie). Racines à 1 ms.
Écarts à `validation.md`, déclarés : pas de **2 min** au lieu de 1 min, avec interpolation de Hermite cubique (position et vitesse) des deux côtés : erreur mesurée par décimation <= 0,011 m à 4 min pour les
galiléennes, 1,2e-4 m pour la Lune ; événements des fenêtres de 2 min contre balayage de 30 min : <= 1 ms. Pôle de Jupiter sans termes de nutation (<= 0,0021 degré, même effet sur les deux trajectoires).
Contrôles du banc : 30 tests Python (cas analytiques, contrôles négatifs sur les données archivées : un décalage de 70 km de la Lune fait dépasser `TOL-64` sur U1 à U4, un décalage de 100 km d'Io déplace
l'événement de 5,8 s = distance / vitesse), requêtes Horizons comparées à `data/ephemeris/` (écart 0 m au nœud, mêmes source DE441), cadence d'échantillonnage de Pandora sans effet (saut unique contre
4 408 avances : 0 m sur 8 corps, deux instants).
Reproduction du tableau du § 5.1 d'`ombres-eclipses.md` : mêmes événements, instants à 1 min près (Io 17:28:20 pour 17:29, Callisto 04:19:48 pour 04:20), paramètres d'impact de Io, Europe, Ganymède
identiques (0,35 ; 0,47 ; 0,91), Callisto 0,900 et 0,873 contre 0,93 et 0,89 (le tableau utilise un balayage de 2 h : minimum surestimé) ; les deux sont <= 0,95.

### 3.2 (a) Pandora contre Horizons, même algorithme (`TOL-64`, `TOL-65`)

Les deux premiers transits de Io, Europe, Ganymède après 2036-01-01 00:00 TDB et les deux premiers de Callisto de paramètre d'impact <= 0,95 après 2037-05-15 00:00 TDB sont ceux du balayage
(même nombre d'événements sur les deux trajectoires, aucun oublié : `measurements/q4-e1.2/ca104-evenements.md`).

| Événement | Écart Pandora - Horizons (s) | Seuil (s) | Marge | Verdict |
|---|---|---|---|---|
| lunar-2036-02-11 maximum | -43.650 | 60 (TOL-64) | x1.4 | PASS |
| lunar-2036-02-11 U1 | -43.465 | 60 (TOL-64) | x1.4 | PASS |
| lunar-2036-02-11 U2 | -43.155 | 60 (TOL-64) | x1.4 | PASS |
| lunar-2036-02-11 U3 | -44.143 | 60 (TOL-64) | x1.4 | PASS |
| lunar-2036-02-11 U4 | -43.830 | 60 (TOL-64) | x1.4 | PASS |
| solar-2035-09-02 maximum | -41.605 | 60 (TOL-64) | x1.4 | PASS |
| Io #1 entrée (b = 0.347) | -0.733 | 120 (TOL-65) | x163.7 | PASS |
| Io #1 sortie | -0.755 | 120 (TOL-65) | x158.9 | PASS |
| Io #2 entrée (b = 0.347) | -0.734 | 120 (TOL-65) | x163.5 | PASS |
| Io #2 sortie | -0.756 | 120 (TOL-65) | x158.7 | PASS |
| Europa #1 entrée (b = 0.470) | -0.815 | 120 (TOL-65) | x147.2 | PASS |
| Europa #1 sortie | -0.866 | 120 (TOL-65) | x138.6 | PASS |
| Europa #2 entrée (b = 0.471) | -0.814 | 120 (TOL-65) | x147.4 | PASS |
| Europa #2 sortie | -0.865 | 120 (TOL-65) | x138.7 | PASS |
| Ganymede #1 entrée (b = 0.910) | -0.522 | 120 (TOL-65) | x229.9 | PASS |
| Ganymede #1 sortie | -0.578 | 120 (TOL-65) | x207.6 | PASS |
| Ganymede #2 entrée (b = 0.909) | -0.524 | 120 (TOL-65) | x229.0 | PASS |
| Ganymede #2 sortie | -0.581 | 120 (TOL-65) | x206.5 | PASS |
| Callisto #1 entrée (b = 0.900) | -12.686 | 120 (TOL-65) | x9.5 | PASS |
| Callisto #1 sortie | -12.726 | 120 (TOL-65) | x9.4 | PASS |
| Callisto #2 entrée (b = 0.873) | -12.743 | 120 (TOL-65) | x9.4 | PASS |
| Callisto #2 sortie | -12.778 | 120 (TOL-65) | x9.4 | PASS |

Lecture : l'écart de la Lune (43 à 44 s) est la traduction de son écart géocentrique de 38,85 km à + 10 ans (`TOL-74`, vitesse relative 0,885 km/s) ; `TOL-64` est tenu avec une marge de **1,36** au pire (contact U3),
celle que `tolerances.md` annonçait « 1,04 au pire » ; l'écart est systématique (mêmes -43 s sur les 5 événements), pas une orientation défavorable. Evénements avec la durée : `measurements/q4-e1.2/ca104-ecarts.csv`.

### 3.3 (b) Contrôle de l'algorithme contre NASA (`TOL-75`)

Références NASA GSFC (Fred Espenak), consultées le 2026-12-17 : `https://eclipse.gsfc.nasa.gov/LEplot/LEplot2001/LE2026Mar03T.pdf` (maximum 11:34:52,1 TD, `U. Radius` 0,6983 degré, `P. Radius` 1,2361 degré,
contacts en UT avec DeltaT = 75 s), `LEdecade/LEdecade2021.html` et `LEdecade2031.html`, `SEdecade/SEdecade2021.html` et `SEdecade2031.html` (colonne « TD of Greatest Eclipse »). Le tableau de 2026-08-12
(17:47:05 TD) est le seul usage de la page `SEdecade2021` ; la carte `SE2026Aug12T` n'a pas pu être récupérée (404), sans effet sur `TOL-75` (instant seul).

| Éclipse | NASA (TD) | Horizons - NASA (s) | Pandora - NASA (s) | Seuil | Verdict |
|---|---|---|---|---|---|
| Lune 2026-03-03, maximum | 11:34:52,1 | -2,24 | -2,93 | 30 s (`TOL-75`) | PASS |
| Soleil 2026-08-12, maximum | 17:47:05 | +0,73 | -1,85 | 30 s (`TOL-75`) | PASS |
| rayon de l'ombre au maximum 2026-03-03 | 0,6983 degré | 0,6976 | 0,6976 (-0,0007) | 0,005 degré | PASS |
| rayon de la pénombre au maximum 2026-03-03 | 1,2361 degré | 1,2352 | 1,2352 (-0,0009) | 0,005 degré | PASS |
| Soleil 2035-09-02 (information) | 01:56:46 | +0,31 | -41,29 | n/a | info |
| Lune 2036-02-11 (information) | 22:13:06 | -1,41 | -45,06 | n/a | info |

Les deux dernières lignes montrent que l'algorithme s'accorde avec NASA à 0,3 et 1,4 s sur la trajectoire Horizons : l'écart de Pandora à NASA y est celui de la trajectoire (§ 3.2), pas de la méthode.
Information : les contacts U1 à U3 du 2026-03-03 calculés sont 15 à 17 s plus tôt que NASA (U4 : 2 s) ; hors `TOL-75` ; question posée à l'astrophysicist.

## 4. Tests écrits

| Fichier | Rôle |
|---|---|
| `crates/world/tests/e12_4b_bench.rs` | `cell_1976_01_01`, `cell_1976_07_01`, `cell_2026_01_01`, `cell_2076_01_01` (CA-102, CA-103, `#[ignore]`), `ca104_dump_trajectories` (`#[ignore]`, `PANDORA_4B_OUT`), `diag_single_block_1976_ten_years` (`#[ignore]`, diagnostic) |
| `tools/event_bench/` | détection, requêtes Horizons, comparaison, rapport de cellules ; `tools/event_bench/tests/` : 30 tests Python |

`cell_1976_01_01` **échoue** aujourd'hui (Soleil, `TOL-06`, § 1.4) : c'est le résultat. Il est `#[ignore]` (mesure manuelle, 167 s) mais `--run-ignored all` (CA-161) le rouge tant que l'écart n'est ni corrigé ni
accepté par l'owner (C7) ; ne pas relâcher le seuil du test pour le faire passer.

## 5. CA-114 (b) : `TOL-38` à `TOL-40b` et `TOL-48` avec le J2 terrestre actif (`PANDORA_J2_EARTH=1`)

Test : `pandora-world::p4b_closure_full closure_holds_on_the_full_set_for_every_object_and_pair` (jeu complet `data/testmasses/full/`, 10 000 objets, SPK `sb441-n16.bsp` de `.cache/`, 12 fils, 290 s), rejoué
**avec** (`measurements/4b/ca114b-closure-avec-j2.txt`) et **sans** (`ca114b-closure-sans-j2.txt`) le J2, au même commit : le test passe dans les deux cas (code 0).

| Seuil | Grandeur | Avec J2 | Sans J2 | Seuil | Verdict |
|---|---|---|---|---|---|
| `TOL-38` astéroïdes | p99 / p99,9 / max (km), 920 091 milieux | 0,3531 / 1,5301 / 64,1008 | identique | 1 / 3 / 100 | PASS |
| `TOL-38` comètes | idem, 396 296 milieux | 0,0010 / 0,0047 / 0,3350 | identique | 1 / 3 / 100 | PASS |
| `TOL-39` (b) avec paramètres | idem, 297 979 milieux, écart brut | 0,0661 / 0,2572 / 16,0844 | identique | 1 / 3 / 100 | PASS |
| `TOL-39` (a), modèle de référence | dépassements | 1 (137052, 1,3268 km pour 1,2293 km, signalé, plafond 1,4 km) | identique | exception unique de `tolerances.md` | PASS (exception connue) |
| `TOL-40` modèle de référence à 27 corps | pire écart | 2,4204 km (322P), 0 dépassement | identique | 3 km | PASS |
| `TOL-40b`, depuis un état JPL, production | p99 / p99,9 / max (km) | 0,9783 / 3,6588 / 151,2233 | identique | 1,5 / 5 / 200 | PASS (information) |
| `TOL-40b`, depuis un T0 dérivé à mi-paire | p99 / p99,9 / max (km) | **2,0316 / 7,2127** / 85,7279 | identique | 1,5 / 5 / 200 | **écart chiffré (information, non bloquant)** : p99 et p99,9 dépassent ; identique sans J2 et déjà consigné (`tolerances.md`, 2026-11-04) : pas dû au J2 |
| `TOL-48` (sans paramètres), 4 595 paires | pire écart | 1,8e-5 km (0,018 m) | 0,0169 km (308635) | 1 km | PASS |
| `TOL-48+39` (avec paramètres), 2 586 paires | pire rapport | 0,244 (252P, 0,9766 km pour 4,0024 km) | 0,5801 (Apophis) | 1 | PASS |
| Apophis, paire du périgée 2029-04-13 -> 04-14 | écart | **0,044 m** | 0,580143 km | 1,000112 km | PASS |

Les autres lignes de sortie (TOL-40 de production : 2 811 propagations au-delà de 3 km sur 1 500 objets, information « ce n'est plus le contrôle des données » depuis D59) sont identiques bit à bit
(`diff` des deux sorties : seuls les temps de calcul et les lignes `TOL-48` diffèrent). Le J2 terrestre ne change donc que les passes proches de la Terre (fenêtres `TOL-48`), comme attendu. Détail par paire :
`ca114b-tol48-fenetres-avec-j2.csv`, `ca114b-tol48-fenetres-sans-j2.csv`, dépassements de production `ca114b-depassements-production-*.csv`. Résultats identiques à ceux de `tolerances.md` (rejeu du 2026-11-28).

## 6. Non vérifié

- L'algorithme de détection est celui de `ombres-eclipses.md`, écrit en Python de banc ; **le code d'ombre du produit (`crates/render/src/shadows`) n'est pas mesuré ici** : CA-104 compare des trajectoires, pas le rendu (CA-120 à CA-125).
- Pandora n'est mesuré qu'à partir de T0 = 2026-01-01 pour les événements (11,45 ans) ; le second T0 facultatif (1976-01-01, éclipses de 1986) n'est pas fait.
- Pas de 2 min avec Hermite, pas de 1 min : l'interpolation est contrôlée (<= 0,011 m) mais pas comparée à une requête Horizons directe au pas de 1 min.
- Les 7 cellules `TOL-62` / `TOL-63` à + 100 ans et les cellules hors plage ne sont qu'en information ou absentes.
- La carte NASA de 2026-08-12 (`SE2026Aug12T`) : 404 ; seul le tableau « TD of Greatest Eclipse » a servi.
- `cargo nextest run --workspace` complet : non lancé (orchestrateur). Lancés ici : `pandora-lab` (115 tests, garde `test_tiers` verte), tests Python de `tools/` (code 0), clippy (2 commandes) et `cargo fmt --check` propres.
- CA-114 (c) (présentation à l'owner) : lot 4e.

## 7. Questions pour l'astrophysicist

1. `TOL-06` à + 10 ans (3 km, « P ») : Soleil à 3,037 km depuis 1976-01-01 dans le monde E1.2, 0,389 km en E1.1 sur la même cellule. Relever le seuil (avec quelle justification), ou chercher la cause dans le modèle commun d'E1.2 ?
2. Les seuils d'alerte de `TOL-63` valent-ils pour tout T0 (le banc des lunes de `validation.md` cite 1976-01-01 et 2026-01-01) ? Depuis 1976 : Europe, Ganymède, Io, Umbriel les dépassent ; depuis 2026 seule Obéron.
3. Obéron : écart C7 stable depuis B0 (5,84 / 59,09 -> 5,83 / 59,09 -> 5,83 / 59,08) ; l'hypothèse du pôle ou de Puck reste à vérifier.
4. Contacts U1 à U3 du 2026-03-03 : 15 à 17 s plus tôt que NASA, maximum à 2 s et U4 à 2 s : ΔT, règle de Danjon (ombre 0,0007 degré plus petite) ou ellipsoïde au lieu de la sphère ?
5. Pas de 2 min avec Hermite au lieu du pas de 1 min de `validation.md` : acceptable (erreur <= 0,011 m) ?

## 8. Rejeu après le correctif « option A » (2026-12-19)

Cause du FAIL de CA-102 établie (astrophysicist, ablation physics-dev) : le point B de Saturne dans le global portait `μ_S`,
122,48 km³ s⁻² sous le GM système de DE440 (Japet non simulé). Correctif : `GM_B^glob = GM_k`, résidu `δ_B` à part
(`docs/physics/lunes-et-aplatissement.md` § 4.2, ADR-0029 am. 7). Sorties : `cell-*-optA.txt`.

| CA | Verdict | Preuve |
|---|---|---|
| CA-102 | **PASS** | Soleil + 10 ans : 3,037 → **0,390 km** (1976-01-01), 2,80 → 0,31 (1976-07-01), 1,99 → 0,73 (2026-01-01), seuil 3 km ; + 100 ans 28,9 → 10,4 (seuil 100). Aucune ligne ne franchit un seuil qu'elle ne franchissait déjà ; les lignes en hausse (Mars + 100 ans 21,8 km, barycentre de Jupiter + 10 ans 10,7 km, Pallas 2,19 km…) reproduisent la Q4 d'E1.1 à 0,27 m près sur 180 lignes (contrôle astrophysicist) |
| CA-103 | inchangé (PASS, Obéron C7) | lignes `TOL-63` des lunes identiques à 1e-4 près |

Les cellules 2026 et 2076 ont été rejouées après les correctifs suivants (`7a89b88` et au-delà) et sont identiques ligne
à ligne ; les deux cellules 1976 ne l'ont pas été (positions des 26 corps massifs prouvées inchangées par
`the_old_mars_rule_reproduces_every_massive_object_from_before_the_correction`).
