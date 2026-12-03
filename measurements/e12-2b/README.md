# Lot 2b d'E1.2 : Saturne aplatie, ombres Saturne - anneaux (CA-112, CA-120 volet ellipsoïde, CA-121 paires anneaux)

Machine : AMD Radeon RX 6700 (Vulkan), 1920 x 1080 pour les mesures de coût. Commit mesuré : voir `git log` de `feat/e1.2-2b`.
**Les mesures de coût sont indicatives** : la machine n'était pas au repos (autres compilations et suites de tests lancées en même temps
par d'autres agents ou par moi), voir « Dispersion ».

Sorties brutes des tests : `tests_output.txt`. Captures : `captures/`.

## Coût GPU (D117 : sous-budget « ombres » 2,6 ms)

Méthode du lot 2a (`crates/render/tests/shadows_cost.rs`) : surcoût médian du temps GPU `planets` + `atmosphere` (les anneaux sont
dessinés dans `planets`), ombres actives moins coupées (`PostSettings::set_shadows_enabled`), même scène, blocs alternés de 40 images,
3 passes, médiane des passes. Fichier du lot : `crates/render/tests/e12_2b_cost.rs` (`PANDORA_2B_PERF=<dossier> cargo nextest run -p
pandora-render --locked --release --run-ignored only --no-capture e12_2b_cost`), résultats `e12_2b_cost.{txt,csv}`.

| Scène (1080p, textures de substitution : bande radiale à détail, albédo uni) | Surcoût des ombres (médiane des 3 passes ; min, max) |
|---|---|
| Saturne et anneaux entiers (cadrage de la capture (d)), ombres dans les deux sens | +0,085 ms (0,084 ; 0,089) |
| **Globe plein écran, ombre des anneaux** (chaque fragment lancé 48 rayons vers les anneaux : pire cas) | **+0,783 ms** (0,778 ; 0,806) |
| Anneaux plein écran dans la pénombre de Saturne (caméra à 100 km : pire cas des anneaux, cercle osculateur) | +0,077 ms (0,064 ; 0,093) |
| Anneaux plein écran dans l'ombre pleine | +0,079 ms (0,074 ; 0,084) |

**Pire cas du lot : 0,78 ms, soit 30 % du sous-budget de 2,6 ms.** L'assertion de `e12_2b_cost` (release) est tenue.

**Régression des scènes du lot 2a** (même shader de sphères, `ShadowSet` passé de 160 à 224 octets, branche ellipsoïde dans
`shadow_sun_fraction`) : `shadows_pass_cost` rejoué sur les 5 scènes de 2a, textures du dépôt principal
(`PANDORA_2B_ASSETS=D:/Projects/Pandora/assets`), `shadows_cost_regression_lot2b.{txt,csv}`. L'assertion du sous-budget (2,6 ms) est
tenue, `test result: ok`.

| Scène de 2a | 2a (`measurements/2a/shadows_cost_apres_final.txt`) | Rejeu au lot 2b |
|---|---|---|
| Plein écran, orbite 400 km, pénombre de la Lune | +2,087 ms | +2,264 ms (min 2,189, **max 2,726**) ; rejeu 2 : +2,312 ms (2,284 ; 2,335) |
| Oblique, sol au centre de l'ombre | +2,219 ms | +2,281 ms (2,268 ; 2,345) ; rejeu 2 : +2,376 ms (2,359 ; 2,411) |
| Plein écran hors pénombre | +0,851 ms | +0,879 ms ; rejeu 2 : +0,889 ms (0,886 ; 0,932) |
| Éclipse de Soleil, Terre à 1,5e6 km | +0,146 ms | +0,273 ms ; rejeu 2 : +0,246 ms (0,229 ; 0,394) |
| Éclipse de Lune, Lune pleine image | +0,037 ms | +0,046 ms ; rejeu 2 : +0,050 ms (0,048 ; 0,050) |

Sur la scène verdict de 2a la médiane des passes monte de 0,18 ms (+8 %) et une passe isolée atteint 2,73 ms (> 2,6 ms) : **la médiane
des passes, qui fait foi (D117), tient ; le maximum d'une passe la dépasse, sur une machine chargée**. Je ne peux pas dire quelle part
revient au lot 2b (lecture de 224 octets au lieu de 160, une branche de plus, `ring_shadows[instance]` lu par fragment de sphère) et
quelle part à la charge de la machine : la dispersion des 3 passes de cette scène était de 0,007 ms en 2a et de 0,54 ms ici. À
rejouer machine au repos (lot 4c, CA-150).

**Rejeu 2, après les correctifs du lot (direction du Soleil unitaire dans `ShadowSet`, forme exacte, latitude planétocentrique), textures
réelles** (`shadows_cost_textures_reelles_lot2b.{txt,csv}`) : commande
`PANDORA_2B_ASSETS=<dossier d'assets> PANDORA_2A_PERF=<dossier absolu> PANDORA_2A_LABEL=_textures_reelles_lot2b PANDORA_2A_PERF_S=3 cargo nextest run -p pandora-render --locked --release --run-ignored only --no-capture shadows_pass_cost`
(le crochet `PANDORA_2B_ASSETS` est dans `shadows_cost.rs` depuis ce commit ; il manquait au commit `65bb735` alors que ce
README le citait : les mesures du « rejeu au lot 2b » ci-dessus n'étaient donc pas reproductibles depuis le dépôt tel que commité). 5 scènes de 2a, 3
secondes par état et par passe, 3 passes. **Les médianes tiennent toutes dans 2,6 ms (pire : 2,376 ms), et aucune passe isolée ne
dépasse 2,411 ms.** Charge de la machine : non mesurée par un compteur ; aucune compilation ni test de ma part pendant la mesure
(la compilation release de 10 min 29 s était terminée), mais d'autres sessions ont pu tourner : la dispersion des 3 passes (0,02 à
0,15 ms) est plus proche de celle de 2a (0,007 ms) que du rejeu 1 (0,54 ms), signe d'une machine moins chargée. Indicatif.

## Dispersion et limites de la mesure de coût

- Machine chargée pendant les mesures (compilations et suites de tests concurrentes). Dispersion des 3 passes : 0,01 à 0,5 ms selon la
  scène.
- Textures de substitution pour les scènes Saturne de `e12_2b_cost` (pas de `.ktx2` dans un worktree) : l'échantillonnage de l'albédo
  est plus léger qu'avec la vraie texture ; le coût des ombres (48 lectures d'alpha de la bande + 48 intersections) n'en dépend pas.
  Les 5 scènes de 2a ci-dessus sont rejouées avec les textures réelles (rejeu 2).
- Le sous-budget est celui des ombres seules ; le coût total de la passe `planets` n'est pas évalué ici (CA-150, lot 4c).

## CA-112 : Saturne aplatie au rendu (TOL-78 (c))

`crates/render/tests/e12_2b_saturn_shape.rs`, capture 1280 x 1280, disque de plus de 500 px de rayon, pôle vertical puis horizontal
(l'aplatissement suit l'orientation du corps) :

| Rayon | Mesuré | Attendu (tangente exacte en perspective, pck00011 : 60 268 / 54 364 km) | Écart |
|---|---|---|---|
| Équatorial | 603 px | 603,35 px | 0,35 px (tolérance 1 px) |
| Polaire | 544 px | 544,25 px | 0,25 px (tolérance 1 px) |

Test rouge vu avant l'implémentation : sphère de rayon moyen, 583 px partout (`équatorial 583 contre 603.35`).

## CA-120 volet ellipsoïde : fraction `F` derrière l'ellipsoïde de Saturne (TOL-70)

Soleil à 9,4628 au, pôle +Z, demi-axes de pck00011. Modèle : `crates/render/src/shadows/ellipsoid.rs` (doc de module : méthode,
domaine). Trois régimes : bornes exactes (`F = 1` ou `0`), cercle osculateur (grand occultant : pénombre sur les anneaux), intégrale
elliptique (éclipse annulaire).

**(a) Modèle CPU contre quadrature de rayons 4 096 x 4 096 (intersection rayon-ellipsoïde exacte) ≤ 1e-4** :

| Point | Écart |
|---|---|
| Pleine lumière, pleine ombre (6 points) | exact (1 et 0) |
| Pénombre de 7 points du plan des anneaux (F de 0,2 à 0,8, r de 73 000 à 140 000 km, Soleil à -26,7, -6,29 et +3,58 degrés) | pire 3,0e-5 (r = 1,4e8 m, F = 0,5), autres de 3e-7 à 1,4e-5 |
| Éclipse annulaire, R_o = 0,3 à 0,8 rayon solaire (4 points) | pire 9,2e-6 |

**(b) Sortie du GPU contre modèle CPU ≤ 1e-4**, noyau de calcul sur l'adaptateur réel, entrées f32 communes :

| Point | GPU | CPU | Écart |
|---|---|---|---|
| Pleine lumière | 1,000000 | 1,000000 | 0 |
| Pleine ombre | 0,000000 | 0,000000 | 0 |
| Pénombre F = 0,3 | 0,300036 | 0,300021 | 1,5e-5 |
| Pénombre F = 0,7 | 0,699993 | 0,699999 | 5,1e-6 |
| Annulaire (R_o = 0,5, décalé de 0,3 rayon solaire) | 0,630220 | 0,630222 | 2,1e-6 |

**Balayage de 55 points de pénombre** (3 élévations du Soleil, 4 distances, 5 valeurs de F) : pire écart GPU / CPU **9,94e-5, sous
`TOL-70` (b) = 1e-4** (balayage annulaire de 15 points : 2,4e-5) ; le test l'asserte à 1e-4, sans plafond de substitution.
Cause d'un premier écart de 1,25e-4 (corrigé) : ce n'était pas la résolution f32 de la position du point (6 m à 1e8 m) mais la
soustraction `sun.xyz - x` du shader : le centre du Soleil est à 1,4e12 m, où le f32 résout ~1e5 m, et la différence est arrondie à
cette résolution. `ShadowSet` porte maintenant la direction unitaire du Soleil et sa distance `D`, et le shader (comme le modèle
CPU) calcule `normalize(dir - x / D)`, sans grande coordonnée.

**Le résidu de 9,94e-5 est le plancher f32, pas un bug.** Deux explications concordantes : (1) l'arrondi d'une direction unitaire
en f32 (~2^-24 rad par composante), qui déplace le bord de l'ombre d'environ 8,4e-5 de `F` par arrondi pour un Soleil de 4,9e-4 rad
de rayon apparent (astrophysicien) ; (2) l'annulation dans `q0 = a^2 |v0|^2 - |c0|^2` pour un rayon rasant, deux termes de même
ordre dont la différence perd des bits (revue). **Le seuil de 1e-4 est sans marge (0,6 % près) et peut dépendre de l'adaptateur
GPU** (arrondis des fonctions `normalize`, `sqrt`, FMA) : un autre adaptateur peut le dépasser sans qu'il y ait régression.

**Domaine non couvert à 1e-4** (tests `sweep_*`, `#[ignore]`, imprimés) : silhouette de 1 à ~8 rayons solaires **dont le centre est hors
du disque solaire** (recouvrement partiel par un bord), où le cercle osculateur est utilisé :

| Taille apparente R_o (rayons solaires) | Distance derrière Saturne | Pire écart au bord de la pénombre |
|---|---|---|
| 30,7 | 4e9 m | 1,6e-5 |
| 20,4 | 6e9 m | 7,2e-5 (bruit de la référence 1 024²) |
| 12,3 | 1e10 m | 1,2e-5 |
| 8,2 | 1,5e10 m | 5,5e-5 |
| 6,1 | 2e10 m | 2,9e-4 |
| 4,1 | 3e10 m | 2,0e-4 |
| 0,5 à 2,5, centre hors du disque (décalage de 1,5 rayon solaire) | 5e10 à 2,4e11 m | **3,5e-3 à 5,7e-3** |

Aucun corps du système solaire n'est dans ce domaine (Phébé, la plus éloignée des lunes qui peut entrer dans l'ombre, est à R_o ~ 9).

## CA-121 : paires « Saturne sur anneaux » et « anneaux sur Saturne » (TOL-77)

**Saturne sur anneaux** (`e12_2b_ring_shadow.rs`, `ca120_ca121_*`) : rendu du graphe complet, rapport de luminance ombres actives /
coupées de chaque pixel d'anneau contre le modèle CPU au point des anneaux vu par le pixel (rayon-plan en f64) : 1 048 576 pixels
comparés, **22 294 en pénombre** (pixel de 3 km pour une pénombre de 49 km), F rendu de 0,0000 à 1,0000, **pire écart 2e-4**. Test rouge
vu : ombre coupée dans l'instance, F rendu 1,0000 partout, pire écart 1,0.

**Bande de bord de CA-121 (TOL-77 (e)), cause démontrée.** Sur les 2 464 pixels de la bande de 10 km d'un bord net, le GPU s'écartait
du modèle CPU de 5,8e-2 et aucun décalage de position (tangentiel jusqu'à 1 km, radial jusqu'à 5 km) ne l'expliquait. Convention de
pixel et point `x` du shader étaient justes (écart maximal du point du shader au point exact : 16, 34 et 148 m en x, y, z de la vue,
mesuré en écrivant `x` dans le tampon HDR ; la fraction du modèle au point du shader égale celle au point exact) ; instance (normale,
Soleil, bande) conforme. Le noyau de test, alimenté avec l'instance et les points du rendu en repère vue, redonnait exactement les
valeurs du rendu (0,4636 contre 0,5174 du modèle), alors qu'en repère monde il redonnait le modèle : le motif de 48 rayons dépendait du
repère, par le vecteur d'aide fixe de la base du disque solaire (`helper = X` ou `Y` selon `s_hat.x`), qui fait tourner le tournesol
de 90 degrés d'un repère à l'autre. Correctif : base liée au plan des anneaux (`e1 = n x s_hat`), dans le shader et le modèle CPU.
Après : dépassement de l'enveloppe de 50 m (17 points : centre, 8 directions à 25 m et à 50 m, tolérance 1e-4) égal à 0 sur les
2 464 pixels ; pire écart hors bande 1e-5 ; TOL-77 (d) 4,6e-5 (bande de test) et 3,7e-6 (bande livrée).

**Anneaux sur Saturne** (`ca121_the_rendered_ring_shadow_on_the_globe_follows_the_model`) : 572 006 pixels de globe comparés, **64 598
dans l'ombre des anneaux** ; sont EXCLUS 18 442 pixels où l'anneau est devant le globe (rayon du pixel coupant le plan des anneaux, dans
leur étendue, avant le globe : le pixel montre l'anneau) et 2 464 pixels dans la bande de 10 km d'un bord net. **Pire écart hors bande
1e-5** (assertion 1e-4). L'ancienne borne de 5,8e-2 venait des pixels exclus. Anneaux : pire écart 2e-4 (assertion 1e-3, avant 3e-2).

**TOL-77** (`shadows/ring_gpu_tests.rs`, `shadows/ellipsoid_gpu_tests.rs`) :

| Volet | Seuil | Mesuré |
|---|---|---|
| (a) transmission `exp(-tau/mu0)` contre la formule f64, 30 couples (tau de 0 à 2, mu0 de 0,05 à 1) | CPU 1e-6 relatif ; GPU 1e-3 | CPU 0 ; GPU 7,2e-7 |
| (b) rayon du point d'intersection rayon-plan, 72 rayons (5 élévations du Soleil, 24 points du globe) | 1 km | 76 m (GPU contre f64 sur entrées f32) |
| (c) point des anneaux dans l'ombre de Saturne, classification contre le test rayon-ellipsoïde f64, hors d'une bande de 10 km | identique | 4 798 points (3 068 dans l'ombre, 1 730 éclairés), 0 différence |
| (d) fraction transmise sur le globe, GPU contre CPU | 1e-4 | 4,75e-5 sur 55 points (36 dans l'ombre), bande de test ; 5,0e-6 (32 dans l'ombre), bande LIVRÉE |
| (e) 48 rayons contre quadrature 2 048^2, bande LIVRÉE, méridien subsolaire (111 points) | 5e-2 dans la bande de ~10 km d'un bord net ; 1e-3 hors bande | 7,7e-3 dans la bande (10 points) ; **1,05e-3 hors bande (101 points)** (1,9e-3 avant le correctif de la base du disque solaire) |

**Modèle de l'ombre des anneaux** (`crates/render/src/rings/shadow.rs`) : 48 rayons en tournesol vers le disque solaire (pondérés par
l'assombrissement centre-bord), traversée du plan, `T = exp(-tau_n(r)/|mu0|)` avec `tau_n` lu sur la bande radiale comme `rings.wgsl`.
Contre la quadrature de 2 048 x 2 048 rayons, **bande livrée** (`saturn_rings.ktx2`, décodée par le GPU puis relue ; rejeu :
`PANDORA_2B_ASSETS=<dossier d'assets> cargo nextest run -p pandora-render --locked --no-capture tol_77_d_and_e`, sans la variable le
test se replie sur `assets/` du dépôt et n'est ignoré, avec un message, que si le fichier y est absent ; variable définie et
fichier absent : le test panique) : 5,9e-3 dans la bande de ~10 km d'un bord net (bande de substitution : 2,7e-2), mais **1,9e-3 hors
bande, au-dessus de la cible 1e-3** (avec la bande de substitution : 1e-8). Cause : l'empreinte du Soleil dans le plan des anneaux fait
190 à 290 km, soit 25 à 35 texels de la bande (7,6 km) ; la bande a du détail à l'échelle du texel et 48 rayons l'échantillonnent
(bruit de 0,5 niveau de 255). Le test assert 2,5e-3 (régression). Décision pour l'orchestrateur : 96 rayons (coût des ombres d'anneaux
x2, pire cas 0,78 ms -> ~1,5 ms) ou accepter 2e-3. Pas essayé : le changement de `SAMPLES` casse la comparaison GPU / CPU tant que le
shader n'est pas changé de même.

## Forme de Saturne et latitude de texture

Saturne est dessinée avec `a = 60 268 km`, `c = 54 364 km` (pck00011) à l'échelle `k = rayon / 58 232 km` : `a` exact au rayon de
référence, `a x k` sinon (`shape.rs`, comme `nbody_aim.rs`). Un corps à anneaux sans forme en table est une sphère (c/a = 1) : l'ombre
de la planète sur les anneaux n'est jamais coupée. La latitude de texture est planétocentrique (angle du vecteur centre-surface avec
l'équateur), non réduite : test `the_texture_latitude_is_planetocentric_on_the_flattened_body`, repère à 44,91 degrés à la rangée 211
(attendue 211,1) ; avec la latitude réduite il tombait à 230 (~2,9 degrés plus bas, ~19 px).

## Ce que le lot ne fait pas

- Ombres de Saturne et des anneaux sur les lunes, ombres des lunes sur les anneaux et sur Saturne : lot 2c (la machinerie ellipsoïde est
  dans `ShadowSet`, mais aucun test de bout en bout n'a de lune).
- Aplatissement des autres planètes : lot 2c. La forme de Saturne vient d'une table du rendu (`crates/render/src/shape.rs`), pas de la
  simulation (voir le rapport : `BodyDraw` ne porte pas le rayon polaire).
- Lumière diffusée par les anneaux vers le globe et lumière renvoyée par Saturne : différées (D101).
- Mode agrandi : aucune ombre (D116), vérifié par `d116_the_enlarged_display_mode_has_no_ring_or_planet_shadow`.

## Captures (`captures/`, 1920 x 1080, textures `.ktx2` locales, exposition automatique)

Pôle de Saturne vers le haut de l'image, Soleil à `-6,29` degrés du plan (2026-07-01, `ombres-eclipses.md` § 4 (d)) ou à `-20` degrés
(pour grossir les ombres). **Géométrie du 2026-07-01 : le Soleil est au sud du plan, l'ombre des anneaux tombe donc sur l'hémisphère
NORD** (voir le rapport).

| Fichier | Contenu |
|---|---|
| `saturne_ombre_sur_les_anneaux_2026-07-01.png` (+ `_sans_ombres`) | Saturne et anneaux entiers, caméra à 38 degrés du Soleil : l'ombre de Saturne sur la partie lointaine des anneaux |
| `saturne_ombre_sur_les_anneaux_soleil_a_-20deg.png` | idem, Soleil à -20 degrés : l'ombre de Saturne est un coin franc sur les anneaux |
| `anneaux_ombrant_saturne_soleil_a_-6deg.png` (+ `_sans_ombres`) | Globe, caméra près du Soleil : la bande d'ombre des anneaux sur l'hémisphère nord, division de Cassini lisible |
| `anneaux_ombrant_saturne_soleil_a_-20deg.png` | idem, bande d'ombre élargie |
| `saturne_aplatie_pole_vertical.png` | Disque seul, aplatissement visible (rapport 0,902) |
