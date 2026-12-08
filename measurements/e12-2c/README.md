# Lot 2c d'E1.2 : forme des planètes par `BodyDraw`, aplatissement des autres planètes, ombres de toutes les paires avec des lunes

Machine : AMD Radeon RX 6700 (Vulkan), 1920 x 1080 pour les mesures de coût. Base `a307684`, branche `feat/e1.2-2c`. Sorties brutes :
`tests_output.txt` (`cargo nextest run -p pandora-render -p pandora-app --locked` : 445 tests, 445 réussis, 0 échec, 18 ignorés ; clippy
`-D warnings` et `cargo fmt --check` propres), `pairs_output.txt`, `planet_shape_output.txt`, `tol70a_terre_lune.txt`,
`sweep_ellipsoid_domain_3072_1536.txt`, `chord_dense_sweep.txt`, `chord_gpu_dense_sweep.txt`, coût : `e12_2c_cost.{txt,csv}`, `shadows_cost_regression_lot2c.{txt,csv}`.
Captures : `captures/`.

## Point 1 : la forme dessinée est la forme de la simulation (suivi « 2b -> 2c »)

La table `shape.rs` (clé « saturn ») est supprimée. `BodyDraw::shape: Option<BodyShape>` (`BodyShape` : rayon équatorial `a k` et rapport
`c / a`) est lu par la passe des sphères, les anneaux et le plan d'ombres. `crates/app/src/bridge.rs::ShapeTable::from_data` lit dans les
données (`subsystems.json` : `bodies[].shape` et `extras[].shape`, pck00011) les MÊMES `a` et `c` que `SystemDef::equatorial_polar_m`, avec
le rayon de référence du corps massif (`SystemDef::planet_radius_m`) et la règle de `nbody_aim.rs` (`k = rayon courant / rayon des données`, 1
exactement à rayon inchangé). Un corps absent de la table, ou avec `a = c` (Vénus, Pluton), est une sphère. Le mode agrandi applique en
plus le facteur d'affichage (c / a inchangé). Fichiers de `lab` : `shape: None` (corps de test).

Test rouge avant l'implémentation (`ShapeTable::from_data` vide) : `699 aplatie : pas de forme`, `Terre aplatie` : 3 échecs sur 14.
Après : 14 / 14. Tests de `bridge.rs` :

- `the_drawn_shape_is_the_collision_shape_for_saturn_and_jupiter_also_after_a_radius_edit` : Saturne, Jupiter, Uranus, Neptune, rayon des
  données x1, x2, x20, x0,5 : `a` et `c` dessinés égaux à `Ellipsoid::new(a k, c k)` de `SystemDef` à 1e-15 relatif ;
- `the_drawn_earth_has_the_pck_radii_scaled_like_the_planets_also_after_a_radius_edit` : Terre (6 378 136,6 / 6 356 751,9 m exacts à rayon
  inchangé, x3) ;
- `a_body_without_flattening_or_without_data_is_a_sphere` ; `the_bridge_hands_the_shape_to_the_body_draw`.

**Limite** : le monde n'expose pas la forme de collision vivante (`NBodyRegion::planet_shapes` est privée) ; la référence du test est donc
`SystemDef` + la règle de `nbody_aim.rs` recopiée, pas la forme lue sur un monde après un `modify-body` réel. La Terre n'a AUCUNE forme de
collision dans le monde (`planet_shapes` ne parcourt que les planètes à système) : le test la compare aux données.

## Point 2 : aplatissement au rendu des autres planètes (CA-112 étendu, TOL-78 (c))

`crates/render/tests/e12_2c_planet_shape.rs`, capture 1 280 x 1 280, disque de ~600 px de rayon, pôle vertical puis horizontal, ±1 px,
tangente exacte en perspective :

| Planète | Équatorial mesuré / attendu | Polaire mesuré / attendu | Sphère de même volume |
|---|---|---|---|
| Jupiter (71 492 / 66 854 km) | 604 / 604,46 px | **565 / 565,24 px** | 590,97 px |
| Jupiter, rayon x2 (édition) | 604 / 604,46 | 565 / 565,24 | |
| Jupiter, mode agrandi x20 | 604 / 604,46 | 565 / 565,24 | |
| Uranus | 604 / 604,46 | 591 / 590,60 | 599,76 |
| Neptune | 604 / 604,46 | 594 / 594,13 | 600,96 |
| Mars | 604 / 604,46 | 601 / 600,90 | 603,25 |
| Terre | 604 / 604,46 | 602 / 602,43 | 603,77 |

Test rouge avant (corps sans `shape`, ce que livrait le pont pour Jupiter) : Jupiter 591 px partout, `équatorial 591 contre 604.46`. Les
constantes du test sont comparées aux données (`the_test_constants_are_the_data_of_the_simulation`).

Capture du limbe polaire de la Terre, sans atmosphère (`captures/terre_aplatie_limbe_polaire_ecart_a_la_sphere.png`, champ vertical de 60 km
à 1e8 m) : bande rouge entre l'ellipsoïde et la sphère de rayon équatorial, **738 900 pixels = 384,8 lignes** ; attendu `(a - c) / (60 km / 1 080
px)` = 21 384,7 m / 55,56 m = 384,9 px.

## Point 3 : toutes les paires de CA-121 (aucune liste d'exclusion)

Le choix des occultants est celui de la production (`ShadowPlan`), sans nom de corps : `the_choice_of_occluders_does_not_depend_on_body_names`
renomme tous les corps et obtient les mêmes `ShadowSet`. Aucun changement du choix n'a été nécessaire pour les lunes (il était déjà générique) ;
les tests des paires sont donc VERTS dès leur première exécution. Pour montrer qu'ils discriminent : en forçant `polar_ratio: 1.0` dans le plan
d'ombres (occultants sphériques), `jupiter sur io` donne un écart au modèle exact de 1,00, `uranus sur miranda` 1,00 et `earth sur moon`
8,3e-3 : 3 tests rouges (mutation annulée).

Chaque test : (1) noyau de calcul sur l'adaptateur réel (`shadow_sun_fraction` du shader, `ShadowSet` du `ShadowPlan`), sur des points de la
surface du récepteur : une grille de pixels de la vue et une transversale à travers le bord de l'ombre ; contre le modèle CPU sur les données f32
(`TOL-70` (b)) et contre le modèle exact f64 de la géométrie ; (2) graphe complet : rapport de luminance ombres actives / coupées de chaque pixel
contre la fraction exacte au point de surface vu (HDR en demi-précision : seuil d'image 3e-3).

| Paire | Test | Points (ombre / pénombre) | GPU contre CPU (TOL-70 (b), seuil 1e-4) | CPU f32 contre exact f64 | Image : pire écart (pixels comparés) |
|---|---|---|---|---|---|
| lune sur planète | Io sur Jupiter (ellipsoïde, 5,2 au) | 18 385 (3 589 / 2 800) | 1,44e-6 | 2,16e-6 | 6,3e-5 (116 964, dont 20 868 dans l'ombre) |
| planète sur lune | Jupiter sur Io (ellipsoïde occultant) | 9 096 (3 524 / 2 176) | 2,20e-5 | 9,2e-8 | 3,0e-5 (49 388, dont 19 903 dans l'ombre) |
| lune sur lune | Europe sur Io (Jupiter dans la scène) | 9 096 (2 905 / 1 570) | 1,48e-6 | 2,6e-7 | 2,7e-5 (49 388, dont 15 371 dans l'ombre) |
| Lune sur Terre | Lune sur Terre ellipsoïde (1 au) | 15 953 (102 / 5 272) | 4,08e-7 | 1,05e-7 | 1,4e-5 (99 336, dont 92 dans l'ombre) |
| Terre sur Lune | Terre ellipsoïde, règle de Danjon (noyau) ; sans atmosphère (image) | 7 874 (449 / 7 088) | 2,44e-6 | 3,14e-8 | 2,95e-6 (49 388, dont 2 273 dans l'ombre) |

Pour la Terre sur Lune, l'image est prise avec la Terre sans atmosphère : avec atmosphère, la lumière réfractée de la Lune cuivrée (CA-124)
s'ajoute à `F` et le rapport de luminance n'est plus `F` seule. Le noyau, lui, utilise la Terre à atmosphère (ombre agrandie de 2 %).

### Condition de l'astrophysicien : TOL-70 (a), Lune dans la pénombre d'une Terre ellipsoïdale

`shadows/ellipsoid_tests.rs::tol_70_a_moon_in_the_penumbra_of_an_ellipsoidal_earth_matches_the_ray_quadrature` : Terre pck00011, Soleil à 1 au,
Lune au périgée (356 500 km), à la distance moyenne (384 400 km) et à l'apogée (406 700 km) moyens (`R_o` = 3,37 à 3,85, 3,44 à 3,92 avec
l'ombre agrandie de 2 %), pôle incliné de 0° et de 23,44°, décalage le long du pôle et le long de l'équateur, `F` = 0,2 / 0,5 / 0,8 : 72 points,
quadrature de 4 096 x 4 096 rayons. Pire écart du code final : **3,66e-6** (`tol70a_terre_lune.txt`).

**Historique de la correction (B1, trouvé à la revue).**

1. Cercle osculateur du plan gnomonique (lot 2b) : 1,61e-4 à `R_o` = 3,37 (au-dessus de TOL-70 (a) = 1e-4) ; l'approximation circulaire, pas
   l'aplatissement, en est la cause.
2. Première correction du lot 2c : intégrale par cordes parallèles, Gauss-Legendre de 32 nœuds sur `x = sin theta` de -1 à 1 : le test à trois
   valeurs de `F` (0,2 / 0,5 / 0,8) donnait 6,87e-5, **mais le flux de la corde, fonction de `x`, a des points anguleux là où la frontière coupe le
   limbe solaire** et la quadrature sur [-1, 1] y converge mal. Balayage dense de la revue (200 valeurs de `F` de 0,005 à 0,995, intégrale
   radiale exacte d'un occultant circulaire) : 2,23e-4 à `R_o` = 3,37, 2,54e-4 à 3,85, 1,9e-4 à 2,2e-4 de `R_o` = 7 à 20 ; à 48 nœuds encore
   1,15e-4. Reproduit ici sur l'ancien code avant le correctif : 2,26e-4 à `R_o` = 3,37 (F = 0,900), test rouge.
3. Correctif final (`ellipsoid.rs::ChordFrame`, miroir WGSL `sh_chord_covered`) : l'intégrale en `theta` (`x = sin theta`) est découpée aux
   points anguleux, trouvés par balayage du signe de `q` sur le limbe (8 cellules de pi / 8 par demi-limbe, puis 10 itérations de fausse position d'Illinois ; la fausse position simple, 3 itérations, laissait jusqu'à 1,8e-2 rad d'écart à la racine près du contact tangent et donnait 4,7e-4 sur la conique de la contre-revue, R_o 0,2, B/A 0,902, F = 0,99878 : reproduit 0,999254 contre 0,998783 de référence, test rouge avant le correctif, 0,998783 après) et aux
   cordes tangentes à la frontière (discriminant nul, quadratique en `x`) ; entre deux bornes consécutives, un morceau dont toutes les cordes sont
   entières est exact en forme fermée (bande de disque entière, ou rien), un morceau coupé par la frontière est analytique et intégré par
   8 nœuds de Gauss-Legendre. Même algorithme en Rust et en WGSL (une boucle à un seul appel de morceau, sans tableau, pour que le shader reste
   court : une première version à tableau de bornes coûtait 7 à 13 ms).

Tests denses (`ellipsoid_chord_tests.rs`, sortie dans `chord_dense_sweep.txt`), tous contre une référence indépendante de l'intégrale par cordes :

- **Cercles** : `F` uniforme (200 valeurs de 0,005 à 0,995) plus les deux bouts (20 valeurs géométriques de 1e-5 à 0,005 et de 0,995 à 1 - 1e-5), `R_o`
  de 0,1 à 19,9, centre hors du disque solaire (le chemin de production du centre dans le disque est celui de l'ellipse) ; les `F` hors d'atteinte
  d'une petite silhouette sont sautés. Référence : intégrale radiale exacte d'un occultant circulaire.
- **Ellipses inclinées** (B/A 0,902 de Saturne et 0,9966 de la Terre, deux inclinaisons, A de 0,1 à 19) : référence = quadrature polaire (10 000 rayons)
  avec intégrale radiale exacte sur les intervalles où `q > 0` (vérifiée contre le cercle exact à 2e-6). La variation de l'orientation du cercle
  ne teste rien (`ChordFrame` s'aligne sur `g`) : seules les ellipses exercent `h_tn`.

| Plage de `R_o` | Pire `|dF|`, cercles, bouts de F inclus | Pire `|dF|`, ellipses B/A >= 0,9 |
|---|---|---|
| < 1 (0,1 à 0,8) | 9,83e-6 (0,8) ; 2,4e-7 à 6,3e-6 au-dessous | 5,5e-6 |
| 1 à 3 | 6,35e-6 | 9,5e-6 |
| >= 3,37 (Lune de 3,37 à 3,92, puis jusqu'à 19,9) | 2,73e-6 | 3,7e-6 |

Avant la correction I1 (fausse position à 3 itérations), contre-revue : 1,3e-4 à `R_o` 0,1, 1,9e-4 (0,15), 3,2e-4 (0,3), 4,7e-4 (B/A 0,902, R_o 0,2),
1,8e-5 à 3,0e-5 près de F = 1 pour R_o >= 3,37.

**Domaine des cordes** : au plus un croisement frontière-limbe par signe de `s` et par cellule de pi / 8 est détecté ; deux croisements dans la même
cellule (silhouette petite et très aplatie) sont manqués. Mesuré (même fichier, ratio 0,75 imprimé sans assertion) : B/A >= 0,9 tient TOL-70 (a) pour
`R_o` de 0,1 à 19,9 (tous les corps réels, Saturne 0,902 étant le plus aplati), B/A = 0,75 monte à 2,6e-4 à A = 0,5 (hors domaine). Un corps plus
aplati demanderait des cellules plus fines (`CHORD_SCAN` et les tables du shader) ; limite plutôt que balayage plus fin, qui coûterait à chaque pixel.

Le noyau GPU est balayé densément (`ellipsoid_gpu_tests.rs::tol_70_b_dense_sweep_of_the_chord_path_moon_in_the_penumbra_of_the_earth`, 400 positions
transversales couvrant toute la pénombre, 3 distances de la Lune, 2 inclinaisons du pôle, 2 directions, soit 4 800 points ; sortie dans
`chord_gpu_dense_sweep.txt`) : pire écart GPU contre CPU **2,37e-6** (seuil TOL-70 (b) 1e-4). Le nombre de nœuds par morceau est un compromis de coût :
à 6 nœuds l'écart du cas Terre-Lune monte à 4,0e-5, à 8 nœuds il est de 2,7e-6 ; 8 retenus.

Domaine de l'ellipsoïde, silhouette de Saturne, rejoué avec le code final et les références annoncées (`sweep_ellipsoid_domain_3072_1536.txt`,
tests `sweep_penumbra_edge_...` en 3 072² rayons et `sweep_behind_saturn_...` en 1 536² rayons, rejoués avec `--run-ignored only`) :

| `R_o` (rayons solaires) | Pire écart au bord de la pénombre (référence 3 072²) |
|---|---|
| 30,66 / 20,44 / 12,26 | 4,0e-6 / 1,7e-5 / 5,4e-6 |
| 8,18 / 6,13 / 4,09 | 2,0e-5 / 4,6e-5 / 2,3e-5 |

Silhouettes de 0,31 à 2,45 rayons solaires (référence 1 536²) : au plus 5,8e-5 (`R_o` = 1,23, décalage 0,3, éclipse annulaire, chemin de l'ellipse
inchangé), 1,5e-5 à `R_o` = 2,45 (décalage 1,5). Pire écart de tous les balayages : 5,8e-5, sous TOL-70 (a). La sortie commitée précédente
(`sweep_ellipsoid_domain_1024_1536.txt`, supprimée) était celle du code à 32 nœuds avec une référence de 1 024² : 1,9e-4 / 2,9e-4 / 1,7e-4 pour
`R_o` = 8,18 / 6,13 / 4,09 et 1,4e-4 à `R_o` = 2,45, c'est-à-dire la régression B1 ; ces chiffres ne sont pas ceux du lot 2b (non rejoués).

## Point 4 : TOL-70 (b) selon D122 (seuil `1e-4 x (theta_sun(9,5 au) / theta_sun(local))` au-delà de 9,5 au)

Mêmes tests de noyau (`tol_70_b_d122_far_systems_uranus_neptune_pluto`), distances moyennes au Soleil 19,19 / 30,07 / 39,48 au :

| Paire | Seuil D122 | GPU contre CPU mesuré | Marge |
|---|---|---|---|
| Miranda sur Uranus (ellipsoïde récepteur) | 2,02e-4 | 2,23e-6 | 90 |
| **Uranus sur Miranda** (ellipsoïde occultant) | 2,02e-4 | **1,01e-4** (au-dessus de l'ancien 1e-4) | 2,0 |
| Ariel sur Uranus | 2,02e-4 | 2,26e-6 | 89 |
| Uranus sur Ariel | 2,02e-4 | 7,62e-5 | 2,7 |
| Triton sur Neptune | 3,17e-4 | 7,61e-6 | 42 |
| Neptune sur Triton | 3,17e-4 | 3,71e-5 | 8,5 |
| Charon sur Pluton | 4,16e-4 | 6,41e-5 | 6,5 |
| **Pluton sur Charon** (sphères) | 4,16e-4 | **1,30e-4** (au-dessus de l'ancien 1e-4) | 3,2 |

Les deux pires cas dépassent 1e-4 et tiennent sous le seuil D122 ; le chemin des sphères (Pluton sur Charon) est aussi concerné, pas seulement les
ellipsoïdes. Les seuils sont ceux de D122 tels que formulés (1e-4 x 2,02, 3,17, 4,16), plus larges que les estimations d'arrondi de
`tolerances.md` (1,7e-4, 2,7e-4, 3,5e-4). Le test assert `tol_70_b(19,19 au) / 1e-4 = 19,19 / 9,5` et `tol_70_b(5,2 au) = 1e-4`.

## Point 5 : coût (D117, sous-budget des ombres 2,6 ms)

Méthode du lot 2a (`e12_2c_cost.rs`, `shadows_cost.rs`) : surcoût médian du temps GPU `planets` + `atmosphere`, ombres actives moins coupées,
1080p, blocs de 40 images alternés, 3 passes de 3 s par état, médiane des passes.
Commande : `PANDORA_2C_PERF=<dossier> PANDORA_2C_PERF_S=3 cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture e12_2c_cost`.

| Scène (1080p, textures de substitution) | Surcoût médian (min ; max) |
|---|---|
| Jupiter et ses 4 galiléennes, 4 ombres sur le disque, 20 couples candidats | +0,139 ms (0,134 ; 0,144) |
| **Lune pleine image dans la pénombre de la Terre ellipsoïde (intégrale par cordes sur chaque pixel)** | **+1,818 ms** (1,770 ; 1,824) |
| Io pleine image au bord de l'ombre de Jupiter (ellipsoïde occultant, cercle osculateur) | +0,215 ms (0,214 ; 0,215) |
| Jupiter pleine image, ombre et pénombre d'Io | +0,140 ms (0,139 ; 0,140) |
| Terre pleine image, ombre de la Lune | +0,169 ms (0,165 ; 0,170) |

**Pire cas du lot : 1,82 ms, 70 % du sous-budget** (1,41 ms avec 3 itérations de fausse position ; les 10 itérations d'Illinois de la correction I1 coûtent 0,4 ms) (profil release, `e12_2c_cost.txt`) ; assertion de `e12_2c_cost` (release) tenue. Historique :
intégrale par cordes à 48 nœuds, corde brute : 5,86 ms (`e12_2c_cost_chord48_unoptimised.txt`, au-dessus du sous-budget) ; demi-corde sans arc
sinus, sin / cos tabulés, 32 nœuds sur [-1, 1] : 1,41 à 1,55 ms (version de la revue, qui ne tenait pas TOL-70 (a), voir B1) ; correctif B1
avec découpage aux points anguleux : 7,4 ms (3 morceaux de 8 nœuds, sans forme fermée), 13,5 ms (tableau de bornes et classification des
morceaux), puis 1,41 ms une fois les morceaux de cordes entières intégrés en forme fermée, les bornes consommées dans l'ordre par une boucle
à un seul appel et les arcs sinus des racines placées en bout de corde évités. **Mise en garde** : les mesures de développement faites en profil
`dev` sont 3 à 4 fois plus lentes que le profil release sur ce noyau (`device.rs` active `InstanceFlags::DEBUG | VALIDATION` hors release) et ne sont
pas utilisables en valeur absolue.

Régression des 5 scènes de 2a (`shadows_pass_cost`, textures réelles, `PANDORA_2B_ASSETS`), `shadows_cost_regression_lot2c.txt`, profil release :
2,176 / 2,322 / 0,878 / 0,325 / 0,045 ms contre 2,132 / 2,273 / 0,894 / 0,192 / 0,047 ms à la livraison précédente du lot 2c et 2,312 / 2,376 /
0,889 / 0,246 / 0,050 au rejeu 2 du lot 2b : pas de régression du chemin des sphères ; médianes sous 2,6 ms. Cette série a été prise avec une
version intermédiaire du correctif B1 (6 nœuds par morceau) ; ces 5 scènes n'utilisent pas l'intégrale par cordes (sphères), le passage à 8 nœuds
ne les concerne pas. La scène « Soleil-Terre 36 % » varie de 0,19 à 0,33 ms d'une série à l'autre (écart plus grand que le min-max de chaque série :
état de la machine, scène de 0,2 ms).

**État de la machine** (mesure finale, correction I1) : au repos, pas de jeu ouvert, charge CPU instantanée de 7 % au lancement ; charge GPU non
enregistrée. Les séries précédentes de cette session avaient un jeu (Subnautica) ouvert. À rejouer machine au repos au lot 4c (CA-150). La série des
5 scènes de 2a (sphères) date de la version à 6 nœuds et à 3 itérations : sans changement de code sur ce chemin. Textures de substitution pour
`e12_2c_cost` (uniformes) : le coût des ombres n'en dépend pas.

## Captures (`captures/`, 1920 x 1080, textures `.ktx2` de `D:/Projects/Pandora/assets`, exposition automatique)

Positions construites (pas des éphémérides) ; les lunes n'ont pas de texture avant le lot 2d (sphères grises).

| Fichier | Contenu |
|---|---|
| `jupiter_ombres_des_galileennes.png` (+ `_sans_ombres`) | Jupiter aplatie (pôle vertical) et 4 ombres de galiléennes sur le disque ; 3 lunes sont dans le champ en avant du disque (Io sur son ombre, une au limbe haut à droite, une en bas), la 4e (Callisto, décalée de 45e6 m en -Y) est hors champ : son ombre est visible, pas elle. La version `_sans_ombres` n'a aucune des 4 taches |
| `io_au_bord_de_l_ombre_de_jupiter.png` (+ `_sans_ombres`) | Io dont le bas est dans la pénombre de Jupiter (ellipsoïde occultant), pénombre ~10 % du diamètre ; la version `_sans_ombres` montre Io entièrement éclairée |
| `io_et_jupiter_vus_de_cote.png` | Jupiter en croissant (Soleil à droite, à 5,2 au) vue de côté. **Io n'est pas visible** : elle est dans l'ombre de Jupiter, donc noire sur le fond noir ; la capture ne montre que le croissant de la planète, pas la lune, et ne prouve rien sur Io (la preuve est dans les tests de la table du point 3) |
| `terre_aplatie_disque.png` | Terre à atmosphère, ellipsoïde de pck00011 (l'aplatissement de 1/298 n'est pas visible à cette échelle) |
| `terre_aplatie_limbe_polaire_ellipsoide.png`, `..._ecart_a_la_sphere.png` | limbe polaire grossi, écart avec la sphère de rayon équatorial (738 900 px rouges) |
| `terre_aplatie_limbe_polaire_atmosphere.png`, `..._equatorial_atmosphere.png` | mêmes limbes avec l'atmosphère : aucun artefact visible |

## Ce que le lot ne fait pas, et limites

- Aucune texture de lune (lot 2d), aucun temps de lumière (lot 2e).
- **Atmosphère de la Terre aplatie** : la coquille d'atmosphère reste une sphère de 6 371 km (`ground_radius_km`), alors que la surface dessinée
  est à +7 km (équateur) et -14,4 km (pôle) de cette sphère ; la densité en altitude de l'air est donc calculée à ±14 km de l'altitude réelle
  (densité x ~5 à la surface polaire en théorie). Les captures des limbes polaire et équatorial ne montrent pas d'artefact visible. Non
  chiffré ; à traiter avec l'atmosphère (altitude relative à l'ellipsoïde).
- **Lune cuivrée** : le profil de l'ombre agrandie est calculé pour le rayon équatorial (6 378 km x 1,02) au lieu du rayon moyen (6 371 km) : 0,11 %
  de rayon d'ombre en plus (non chiffré en luminance).
- Le chemin du cercle osculateur reste utilisé au-delà de 20 rayons solaires de rayon de courbure : erreur `5e-3 / R²` (1,2e-5 à 20).
- Référence indépendante de (a) : quadrature de rayons ; la colonne « CPU f32 contre exact f64 » des paires compare le modèle CPU à lui-même sur
  des données arrondies (elle ne valide pas le modèle, c'est `ellipsoid_tests.rs` qui le fait).
