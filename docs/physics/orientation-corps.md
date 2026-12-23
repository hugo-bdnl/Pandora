# Orientation des corps : axe et rotation propre (D136, lot 3g, CA-128)

_Version : 2026-12-15 ; 2026-12-23 (corps créés en E2.1 : ils tournent, § 1 règle 5 et § 7). Propriétaire : `astrophysicist`. Tolérance : `TOL-80` ([tolerances.md](tolerances.md#orientation-des-corps-d136)).
Script : `tools/physics-lab/orientation_vs_horizons.py` (bibliothèque standard, cache hors dépôt)._

Source unique des éléments : NAIF, `pck00011.tpc` (2022-12-27), https://naif.jpl.nasa.gov/pub/naif/generic_kernels/pck/pck00011.tpc,
noté [PCK11], `data/sources.json` id 29, relu le 2026-12-15. Il reprend le rapport IAU 2015 (Archinal et al. 2018, CMDA 130:22,
doi:10.1007/s10569-017-9805-5), **sauf la Terre et la Lune** : le rapport 2015 n'en donne pas, [PCK11] garde les valeurs du rapport
2009 (commentaire du noyau). Mots-clés : `BODYnnn_POLE_RA`, `_POLE_DEC`, `_PM`, `_NUT_PREC_RA`, `_NUT_PREC_DEC`, `_NUT_PREC_PM`, et
`BODYn_NUT_PREC_ANGLES` du système `n`.

## 1. Règles à coder (résumé)

1. Orientation publiée = fonction **pure** de (corps, `t` TDB). Aucun état intégré, aucun effet d'un événement.
2. **Tous** les termes de [PCK11] sont évalués, séculaires et périodiques, pôle et W. Aucune troncature (§ 5).
3. `α₀`, `δ₀` viennent du **même** code et des **mêmes** données que le zonal : `IauPole::angles_deg` (`crates/sim/src/iau_pole.rs`). On
   y ajoute W ; on n'écrit pas un second modèle de pôle (§ 6).
4. Instant : `t` de l'image, sans temps de lumière, comme la position (§ 4).
5. Corps **créé par `create-body`** (E2.1, D154, ADR-0032) : pôle constant et W linéaire, tirés de la période et de l'inclinaison du magasin
   ([creation-astres.md § 5](creation-astres.md#5-orientation)), évalués par le même `IauPole`. Corps sans élément, ou créé par `spawn-body`
   (parties d'E1.2 comprises) : `DQuat::IDENTITY` (§ 7). La règle 1 tient : fonction pure de (grandeurs du magasin, `t`) ; seul un
   événement qui change la période ou l'inclinaison change ces grandeurs.
6. Aucune carte n'est à décaler (§ 9).

## 2. Formules

Unités : degrés. `t` : secondes TDB depuis J2000 (JD 2451545,0 TDB, époque de [PCK11]).

```text
d = t / 86400                       (jours TDB)
T = t / (86400 x 36525)             (siècles juliens TDB)
theta_i = phase_i + taux_i T        (+ acc_i T^2 : présent dans le format, nul pour tous les termes utilisés ici)

alpha0 = a0 + a1 T + somme_i A_i sin(theta_i)
delta0 = d0 + d1 T + somme_i D_i cos(theta_i)
W      = w0 + w1 d + w2 d^2 + somme_i P_i sin(theta_i)
```

`W` est en **jours**, `alpha0`, `delta0` et `theta` en **siècles**. Le seul `w2` non nul est celui de la Lune (−1,4 × 10⁻¹² ° par jour²).
Réduire `W` modulo 360 avant la conversion en radians : à 100 ans, `w1 d` ≈ 3 × 10⁷ °, arrondi `f64` ~4 × 10⁻⁹ °, négligeable.

**Ne pas borner `delta0` à 90°** : pour la Terre, `delta0 = 90 − 0,557 T` dépasse 90° avant 2000. Les rotations ci-dessous restent justes
(le pôle de 1976 sort à α = 180,15°, δ = 89,87°).

### Rotation vers l'ICRF

Repère du corps (droit) : `z` = pôle nord IAU, `x` = équateur à la longitude 0, `y` = longitude 90° **est**.

```text
v_ICRF = R_z(alpha0 + 90) R_x(90 - delta0) R_z(W) v_corps
```

`W` se compte sur l'équateur du corps, vers l'est, depuis le nœud ascendant de cet équateur sur l'équateur ICRF (ascension droite
`alpha0 + 90`). Repère « sphère » du rendu (`sphere.wgsl` : `+Y` = pôle, `+X` = longitude 0, longitude est croissante vers `−Z`) :

```text
v_ICRF = R_z(alpha0 + 90) R_x(90 - delta0) R_z(W) R_x(+90) v_sphere
```

C'est la composition déjà écrite dans `sphere_to_icrf` (`crates/app/src/orientation.rs`) : elle est **juste** (vérifiée, § 8) ; seuls
ses éléments sont incomplets. Transcendantes : `det_math`, comme `IauPole`.

**Sens** : le pôle « nord » IAU d'une planète ou d'une lune est celui qui est au nord du plan invariable du système solaire, pas celui de
la main droite. D'où `w1 < 0` pour Vénus, Uranus, ses lunes et Triton. La longitude **est** de ce document et de toutes les cartes du produit est toujours la
main droite autour du pôle nord IAU. Horizons affiche souvent la longitude **ouest** : changer le signe selon l'en-tête
(`{West-longitude positive}`).

## 3. Éléments

Table écrite par programme depuis [PCK11], sans arrondi. Les termes périodiques du pôle sont ceux de
[constantes.md § Pôles](constantes.md#pôles-iau-2015-pck00011) ; ceux de W sont plus bas.

| Corps (NAIF) | α₀ constant | α₀ par siècle | δ₀ constant | δ₀ par siècle | W₀ | Ẇ (° par jour) | Termes périodiques (α₀ ; δ₀ ; W) |
|---|---|---|---|---|---|---|---|
| Soleil (10) | 286,13 | 0 | 63,87 | 0 | 84,176 | 14,1844 | aucun |
| Mercure (199) | 281,0103 | −0,0328 | 61,4155 | −0,0049 | 329,5988 | 6,1385108 | 0 ; 0 ; 5 |
| Vénus (299) | 272,76 | 0 | 67,16 | 0 | 160,2 | −1,4813688 | aucun |
| Terre (399) | 0 | −0,641 | 90 | −0,557 | 190,147 | 360,9856235 | aucun |
| Mars (499) | 317,269202 | −0,10927547 | 54,432516 | −0,05827105 | 176,049863 | 350,891982443297 | 5 ; 5 ; 6 |
| Jupiter (599) | 268,056595 | −0,006499 | 64,495303 | 0,002413 | 284,95 | 870,536 | 5 ; 5 ; 0 |
| Saturne (699) | 40,589 | −0,036 | 83,537 | −0,004 | 38,9 | 810,7939024 | aucun |
| Uranus (799) | 257,311 | 0 | −15,175 | 0 | 203,81 | −501,1600928 | aucun |
| Neptune (899) | 299,36 | 0 | 43,46 | 0 | 249,978 | 541,1397757 | 1 ; 1 ; 1 |
| Pluton (999) | 132,993 | 0 | −6,163 | 0 | 302,695 | 56,3625225 | aucun |
| Lune (301) | 269,9949 | 0,0031 | 66,5392 | 0,013 | 38,3213 | 13,17635815 | 7 ; 8 ; 13 |
| Io (501) | 268,05 | −0,009 | 64,5 | 0,003 | 200,39 | 203,4889538 | 2 ; 2 ; 2 |
| Europe (502) | 268,08 | −0,009 | 64,51 | 0,003 | 36,022 | 101,3747235 | 4 ; 4 ; 4 |
| Ganymède (503) | 268,2 | −0,009 | 64,57 | 0,003 | 44,064 | 50,3176081 | 3 ; 3 ; 3 |
| Callisto (504) | 268,72 | −0,009 | 64,83 | 0,003 | 259,51 | 21,5710715 | 3 ; 3 ; 3 |
| Titan (606) | 39,4827 | 0 | 83,4279 | 0 | 186,5855 | 22,5769768 | aucun |
| Triton (801) | 299,36 | 0 | 41,17 | 0 | 296,53 | −61,2572637 | 9 ; 7 ; 9 |
| Charon (901) | 132,993 | 0 | −6,163 | 0 | 122,695 | 56,3625225 | aucun |
| Miranda (705) | 257,43 | 0 | −15,08 | 0 | 30,7 | −254,6906892 | 2 ; 2 ; 4 |
| Ariel (701) | 257,43 | 0 | −15,1 | 0 | 156,22 | −142,8356681 | 1 ; 1 ; 2 |
| Umbriel (702) | 257,43 | 0 | −15,1 | 0 | 108,05 | −86,8688923 | 1 ; 1 ; 2 |
| Titania (703) | 257,43 | 0 | −15,1 | 0 | 77,74 | −41,3514316 | 1 ; 1 ; 1 |
| Obéron (704) | 257,43 | 0 | −15,1 | 0 | 6,77 | −26,7394932 | 1 ; 1 ; 1 |
| Cérès (2000001) | 291,418 | 0 | 66,764 | 0 | 170,65 | 952,1532 | aucun |
| Pallas (2000002) | 33 | 0 | −3 | 0 | 38 | 1105,8036 | aucun |
| Vesta (2000004) | 309,031 | 0 | 42,235 | 0 | 285,39 | 1617,3329428 | aucun |

Termes de W. `θs.i` = i-ième couple du tableau `BODYs_NUT_PREC_ANGLES` (indices à partir de 1) :

| Corps | Termes de W (degrés) |
|---|---|
| Mercure | 0,01067257 sin θ1.1 − 0,00112309 sin θ1.2 − 0,0001104 sin θ1.3 − 0,00002539 sin θ1.4 − 0,00000571 sin θ1.5 |
| Mars | 0,000145 sin θ4.21 + 0,000157 sin θ4.22 + 0,00004 sin θ4.23 + 0,000001 sin θ4.24 + 0,000001 sin θ4.25 + 0,584542 sin θ4.26 |
| Neptune | −0,48 sin θ8.1 |
| Lune | 3,561 sin θ3.1 + 0,1208 sin θ3.2 − 0,0642 sin θ3.3 + 0,0158 sin θ3.4 + 0,0252 sin θ3.5 − 0,0066 sin θ3.6 − 0,0047 sin θ3.7 − 0,0046 sin θ3.8 + 0,0028 sin θ3.9 + 0,0052 sin θ3.10 + 0,004 sin θ3.11 + 0,0019 sin θ3.12 − 0,0044 sin θ3.13 |
| Io | −0,085 sin θ5.3 − 0,022 sin θ5.4 |
| Europe | −0,98 sin θ5.4 − 0,054 sin θ5.5 − 0,014 sin θ5.6 − 0,008 sin θ5.7 |
| Ganymède | 0,033 sin θ5.4 − 0,389 sin θ5.5 − 0,082 sin θ5.6 |
| Callisto | 0,061 sin θ5.5 − 0,533 sin θ5.6 − 0,009 sin θ5.8 |
| Triton | 22,25 sin θ8.8 + 6,73 sin θ8.10 + 2,05 sin θ8.11 + 0,74 sin θ8.12 + 0,28 sin θ8.13 + 0,11 sin θ8.14 + 0,05 sin θ8.15 + 0,02 sin θ8.16 + 0,01 sin θ8.17 |
| Miranda | 1,15 sin θ7.11 − 1,27 sin θ7.12 − 0,09 sin θ7.17 + 0,15 sin θ7.18 |
| Ariel | 0,05 sin θ7.12 + 0,08 sin θ7.13 |
| Umbriel | −0,09 sin θ7.12 + 0,06 sin θ7.14 |
| Titania | 0,08 sin θ7.15 |
| Obéron | 0,04 sin θ7.16 |

Angles utilisés, pôle et W (θ3.i = Ei, θ5.i = Ji, θ7.i = Ui, θ8.1 = N, θ8.i = Ni de constantes.md) :

| Système | Angles θ = phase (°) + taux (° par siècle) × T |
|---|---|
| 1 | θ1.1 = 174,7910857 + 149472,53587500003 T ; θ1.2 = 349,5821714 + 298945,07175000006 T ; θ1.3 = 164,3732571 + 448417,60762500006 T ; θ1.4 = 339,1643429 + 597890,1435000001 T ; θ1.5 = 153,9554286 + 747362,679375 T |
| 3 | θ3.1 = 125,045 − 1935,5364525 T ; θ3.2 = 250,089 − 3871,072905 T ; θ3.3 = 260,008 + 475263,3328725 T ; θ3.4 = 176,625 + 487269,629985 T ; θ3.5 = 357,529 + 35999,0509575 T ; θ3.6 = 311,589 + 964468,49931 T ; θ3.7 = 134,963 + 477198,869325 T ; θ3.8 = 276,617 + 12006,300765 T ; θ3.9 = 34,226 + 63863,5132425 T ; θ3.10 = 15,134 − 5806,6093575 T ; θ3.11 = 119,743 + 131,84064 T ; θ3.12 = 239,961 + 6003,1503825 T ; θ3.13 = 25,053 + 473327,79642 T |
| 4 | θ4.11 = 198,991226 + 19139,4819985 T ; θ4.12 = 226,292679 + 38280,8511281 T ; θ4.13 = 249,663391 + 57420,7251593 T ; θ4.14 = 266,18351 + 76560,636795 T ; θ4.15 = 79,398797 + 0,5042615 T ; θ4.16 = 122,433576 + 19139,9407476 T ; θ4.17 = 43,058401 + 38280,8753272 T ; θ4.18 = 57,663379 + 57420,7517205 T ; θ4.19 = 79,476401 + 76560,6495004 T ; θ4.20 = 166,325722 + 0,5042615 T ; θ4.21 = 129,071773 + 19140,0328244 T ; θ4.22 = 36,352167 + 38281,0473591 T ; θ4.23 = 56,668646 + 57420,929536 T ; θ4.24 = 67,364003 + 76560,2552215 T ; θ4.25 = 104,79268 + 95700,4387578 T ; θ4.26 = 95,391654 + 0,5042615 T |
| 5 | θ5.3 = 283,9 + 4850,7 T ; θ5.4 = 355,8 + 1191,3 T ; θ5.5 = 119,9 + 262,1 T ; θ5.6 = 229,8 + 64,3 T ; θ5.7 = 352,25 + 2382,6 T ; θ5.8 = 113,35 + 6070 T ; θ5.11 = 99,360714 + 4850,4046 T ; θ5.12 = 175,895369 + 1191,9605 T ; θ5.13 = 300,323162 + 262,5475 T ; θ5.14 = 114,012305 + 6070,2476 T ; θ5.15 = 49,511251 + 64,3 T |
| 7 | θ7.11 = 102,23 − 2024,22 T ; θ7.12 = 316,41 + 2863,96 T ; θ7.13 = 304,01 − 51,94 T ; θ7.14 = 308,71 − 93,17 T ; θ7.15 = 340,82 − 75,32 T ; θ7.16 = 259,14 − 504,81 T ; θ7.17 = 204,46 − 4048,44 T ; θ7.18 = 632,82 + 5727,92 T |
| 8 | θ8.1 = 357,85 + 52,316 T ; θ8.8 = 177,85 + 52,316 T ; θ8.10 = 355,7 + 104,632 T ; θ8.11 = 533,55 + 156,948 T ; θ8.12 = 711,4 + 209,264 T ; θ8.13 = 889,25 + 261,58 T ; θ8.14 = 1067,1 + 313,896 T ; θ8.15 = 1244,95 + 366,212 T ; θ8.16 = 1422,8 + 418,528 T ; θ8.17 = 1600,65 + 470,844 T |

**Piège Mars** : `BODY4_NUT_PREC_ANGLES` contient des **triplets** (`BODY4_MAX_PHASE_DEGREE = 2`), les autres systèmes des couples.

### Écarts avec les valeurs du dépôt

| Où | Constat | À faire |
|---|---|---|
| `data/bodies/subsystems.json` | Pôle, angles et W des 22 corps présents (Terre, Mercure, Vénus, Lune, 18 corps de `bodies`) : **identiques** à [PCK11], terme à terme (comparaison par programme) | Rien |
| Idem | Soleil, Cérès, Pallas, Vesta absents | Ajouter leurs éléments (table ci-dessus) aux données |
| `crates/data/src/subsystem_bodies.rs` (`pole_ok`) | `pm_deg_poly` n'est pas contrôlé (valeur non finie ou `null` acceptée) | Exiger présence et valeurs finies dès que W sert |
| `crates/app/src/orientation.rs` | Les 13 jeux de constantes sont égaux à [PCK11], mais les termes séculaires et périodiques manquent. Erreur de pôle sur 1976-2076 : Lune 1,61°, Mars 1,60°, Neptune 0,51°, Terre 0,42° | Remplacer par le modèle complet |
| Idem, en-tête | « sous le degré » : **faux** pour Mars et la Lune | Corriger |
| Idem, `rotation_elements` | « Pallas sans éléments » : **faux**, [PCK11] en donne (`BODY2000002_*`) | Ajouter ; le test `bodies_without_elements_stay_unrotated` doit prendre un autre identifiant |

## 4. Instant à employer

- **Image** : orientation à `t`, l'instant géométrique de l'image, pour tous les corps. Les positions affichées sont déjà géométriques à `t`
  ([ombres § 2](ombres-eclipses.md#2-temps-de-lumière-ef-04b-3), « Rendu ») : même règle.
- **Récepteur d'ombre** : orientation à `t` (le point éclairé est pris à `t`).
- **Occultant aplati et anneaux** : le § 2 d'ombres-eclipses lit leur position à `t − τ`. Leur pôle est pris à `t` : le pôle le plus rapide
  (Terre, 2,7 × 10⁻⁷ rad par jour) bouge de moins de 10⁻⁷ rad en 7 h. Un seul quaternion par corps et par image. `W` est sans effet sur
  un ellipsoïde de révolution et sur des anneaux.
- **Conséquence pour les comparaisons** : un observateur voit un corps tel qu'il était à `t − τ`. Pour comparer une image à une photo ou à
  Horizons, évaluer le modèle à `t − τ`. Jupiter tourne de 26° pendant 43 min de temps de lumière.

## 5. Termes périodiques : tout garder

Écart maximal sur 1976-2076 (2 004 instants, pas de 18 jours), contre le modèle complet. « Pôle » : angle entre les deux axes.
« Orientation » : angle de la rotation qui sépare les deux repères (pôle et méridien ensemble).

| Corps | Pôle, sans périodiques (°) | Orientation, sans périodiques (°) | Pôle figé à ses constantes (°) | Verdict |
|---|---|---|---|---|
| Triton | 21,39 | 21,39 | 21,39 | Obligatoire (précession autour du pôle de Neptune, 688 ans) |
| Miranda | 4,27 | 4,46 | 4,27 | Obligatoire |
| Mars | 1,57 | 1,81 | 1,60 | Obligatoire (termes à 0,504° par siècle, quasi constants) |
| Lune | 1,60 | 1,60 | 1,61 | Obligatoire (inclinaison de Cassini, 18,6 ans) |
| Neptune | 0,51 | 0,51 | 0,51 | Obligatoire |
| Europe | 0,50 | 0,50 | 0,50 | Obligatoire |
| Ariel, Titania | 0,28 | 0,29 ; 0,28 | 0,28 | Utile |
| Callisto | 0,28 | 0,28 | 0,28 | Utile |
| Ganymède | 0,24 | 0,24 | 0,24 | Utile |
| Umbriel | 0,20 | 0,22 | 0,20 | Utile |
| Obéron | 0,16 | 0,16 | 0,16 | Utile |
| Io | 0,051 | 0,051 | 0,053 | Invisible, gardé |
| Mercure | 0 | 0,011 | 0,012 | Invisible, gardé (libration en longitude) |
| Jupiter | 0,0020 | 0,005 | 0,0020 | Invisible, gardé |
| Terre | pas de terme | pas de terme | 0,42 | Le terme **séculaire** (précession) est obligatoire |
| Saturne | pas de terme | pas de terme | 0,004 | Séculaire gardé |
| Soleil, Vénus, Uranus, Pluton, Charon, Titan, Cérès, Pallas, Vesta | pas de terme | pas de terme | 0 | |

Repère : 0,06° déplace un point de la surface de 0,5 px sur un disque de 1 000 px. **Choix : tous les termes, sans seuil.** Les données sont déjà
chargées, l'évaluation est générique, et un seuil ferait diverger le pôle du rendu de celui du zonal. Coût : 26 corps, 13 sinus au
plus par série (Lune) ; négligeable devant une image (**estimation**, à mesurer si `publish_view` est dans un chemin chaud).

## 6. Un seul pôle : rendu, anneaux, ombres, zonal, collisions

- [lunes § 3.7](lunes-et-aplatissement.md#37-pôles) et § 10 : le zonal, la forme aplatie et le contact lisent `IauPole::direction_at(t)`. Le rendu lit
  `orientation * Y`. Les deux doivent être **le même vecteur** au même `t` : écart ≤ 10⁻¹² rad (arrondi du quaternion).
- Le zonal fige le pôle au début du pas : écart ≤ 2,7 × 10⁻⁷ rad par jour de pas (Terre), sans effet visible. Ce n'est pas une incohérence.
- Anneaux : normale = `orientation * Y` de Saturne. Ombres : axe de l'ellipsoïde = `orientation * Y` de l'occultant. Navigation : idem.
- Les images et captures faites avec l'identité sont fausses (pôle = `+Y` ICRF, dans le plan de l'équateur céleste) : captures de Saturne, ombre des
  anneaux et ellipsoïdes à refaire. Contrôle chiffré : latitude subsolaire de Saturne le 2026-07-01 = **−6,29°**, déjà la référence de la
  capture (d) ([ombres § 4](ombres-eclipses.md#4-références-des-cinq-captures-d106-ef-04b-4-ca-123)).

## 7. Cas tranchés

| Cas | Règle | Justification et erreur |
|---|---|---|
| Jupiter, Saturne, Uranus | **Système III** (rotation du champ magnétique), celui de [PCK11] | En-tête d'Horizons : « System III ». Les nuages tournent à d'autres vitesses selon la latitude : non modélisé. Les cartes n'ont pas de méridien d'origine connu : la longitude d'un détail (Grande Tache rouge) **n'est pas prédictive** |
| Neptune | Système II de [PCK11] (541,1397757° par jour, nuages) | En-tête d'Horizons : « System II, optically observed features ». Le rapport 2009 donnait 536,3128492 : ne pas reprendre |
| Vénus | Rotation du corps solide, −1,4813688° par jour | La texture du produit montre les nuages, qui tournent bien plus vite : non modélisé, à dire dans « Ce que le modèle ignore » |
| Soleil | [PCK11], rotation rigide | Rotation différentielle ignorée ; carte sans méridien connu |
| Terre | Modèle de [PCK11], **sans** ERA ni nutation | § 7.1 |
| Lune libérée, système dissous | Même modèle, sans changement | Sans couple, un corps garde son axe et sa vitesse : c'est bien ce que fait W linéaire. La lune n'est plus synchrone de sa nouvelle orbite, ce qui est juste. Les termes périodiques du pôle, forcés par la planète, continuent à tort : ≤ 8,5° de pôle pour Miranda (deux fois l'amplitude), ≤ 0,2° par an pour Triton ; accepté pour garder le pôle bit-identique (CA-111) |
| Corps modifié (masse, rayon, GM) | Même modèle | Pôle cinématique, CA-111. Ni le moment d'inertie ni la période ne sont recalculés : « rotation non recalculée » |
| Corps percuté, fusion | Le survivant garde son orientation et son modèle | Le moment cinétique de l'impact est ignoré. Ordre de grandeur, sphère homogène : `Δω/ω ≤ m v / (0,4 M R ω)` ; 10¹⁵ kg à 20 km/s sur la Terre : 2 × 10⁻⁸ (**estimation**). Faux pour un impact géant |
| Corps supprimé | Rien à publier | |
| Corps créé par `create-body` (E2.1) | Pôle et W de [creation-astres.md § 5](creation-astres.md#5-orientation), `TOL-84` | Valeurs saisies ou par défaut (analogues réels, conventions). Axe fixe : ni précession, ni marées ; modifier masse, rayon ou état ne le change pas |
| Corps créé par `spawn-body` (E1.1, E1.2, météores et tirs visés) | `IDENTITY`, sans rotation | Aucune donnée : ne rien inventer. Sphère de teinte unie, donc invisible à l'œil |
| Corps réel sans élément | `IDENTITY`, sans rotation | Aucun corps massif de la scène n'est dans ce cas. Masses-tests : points, pas d'orientation |
| Date hors 1976-2076 | Même modèle, sans borne | Polynômes ajustés sur l'époque moderne ; au-delà de quelques siècles, non garanti (précession terrestre linéarisée, rotation ralentie par les marées ignorée) |
| Cérès, Vesta | [PCK11] | Horizons utilise un autre modèle, non documenté dans sa réponse : § 8 |
| Pallas | [PCK11], α₀ = 33°, δ₀ = −3° | Éléments donnés au degré ; corps affiché en sphère unie, sans effet visible |

À grande vitesse du temps, la rotation se replie (effet stroboscopique) : au-delà de ~12 jours par seconde à 60 images/s, Jupiter fait plus d'un
demi-tour par image. C'est un effet d'affichage, pas une erreur du modèle : l'orientation de chaque image reste exacte.

### 7.1 Terre : [PCK11] contre rotation réelle

Référence : ITRF93 d'Horizons (rotation mesurée, nutation comprise). Option B : `W = ERA(UT1) − 90 − alpha0`, avec
`ERA = 360 (0,7790572732640 + 1,00273781191135448 Tu)` (IERS Conventions 2010, éq. 5.14, relue) et `UT1 ≈ UTC`.

| Date (12 h TT) | [PCK11] : écart de longitude (°) | En temps | À l'équateur | Option B (°) |
|---|---|---|---|---|
| 1976-07-01 | +0,0625 | 15 s | 7,0 km | +0,0005 |
| 2000-01-01 | +0,0478 | 11 s | 5,3 km | +0,0024 |
| 2026-07-01 | +0,0855 | 21 s | 9,5 km | −0,0004 |
| 2076-07-01 | +0,2018 (contre le ΔT **prédit** par Horizons) | 48 s | 22 km | sans objet : secondes intercalaires inconnues |

Écart d'axe : 0,0025° (nutation omise). Cause de l'écart de longitude : [PCK11] prend W linéaire en TDB, donc suppose la différence
TDB − UT1 ; elle n'est pas prévisible à long terme. **Choix : [PCK11]**. Le terminateur est faux de 0,34 minute en 2026, de moins d'une
minute en 2076, soit 0,75 px au plus sur un disque de 1 000 px en 2026 (1,8 px en 2076) ; l'ombre de l'éclipse du 2026-08-12 est décalée de ~4 km sur le sol
(65° N). L'option B est au moins 20 fois plus juste aux dates testées, mais ajoute un cas particulier et la table des secondes intercalaires dans un calcul
de rendu. À reprendre seulement si une exigence demande un lieu au sol à mieux que 10 km.

## 8. Validation contre Horizons

**Ce que la référence prouve, et ce qu'elle ne prouve pas.** Horizons annonce `IAU_MARS`, `IAU_IO`, etc. : pour ces corps il utilise les mêmes
éléments. L'accord prouve la convention, l'époque, les unités, les termes et le code, **pas** les éléments. Références réellement
indépendantes : Terre (`ITRF93`), Lune (`MOON_ME`), et l'alignement des cartes (§ 9).

**Requête** (API `https://ssd.jpl.nasa.gov/api/horizons.api`, relevé du 2026-12-15), par exemple pour Io :

```text
EPHEM_TYPE='OBSERVER' COMMAND='501' CENTER='500@599' TLIST='2461223.0' TIME_TYPE='TT' QUANTITIES='14,32' ANG_FORMAT='DEG' EXTRA_PREC='YES'
EPHEM_TYPE='VECTORS'  COMMAND='501' CENTER='500@599' TLIST='2461223.0' TIME_TYPE='TDB' REF_SYSTEM='ICRF' REF_PLANE='FRAME' VEC_CORR='LT'
```

Quantité 14 : point sous l'observateur. Depuis le centre du Soleil (`500@10`), c'est le point **subsolaire**, donc le terminateur (quantité 15,
avec un seul temps de lumière). Quantité 32 : pôle ICRF, plus direct que l'angle de position 17, qui s'en déduit. Latitudes planétodésiques
converties : `tan φ_c = (c/a)² tan φ_d`. Le modèle est évalué à `t − τ`. La Terre est vue du Soleil.

Écarts maximaux aux quatre dates 1976-07-01, 2000-01-01, 2026-07-01, 2076-07-01 (12 h TT) :

| Corps | Modèle Horizons | Pôle (°) | Longitude (°) | Latitude (°) |
|---|---|---|---|---|
| Terre | ITRF93 | 0,0025 | 0,2018 (0,0855 en 2026) | 0,0023 |
| Lune | MOON_ME | 0,0027 | 0,0020 | 0,0015 |
| Jupiter ; Saturne ; Uranus ; Neptune | IAU | ≤ 0,00001 | 0,0024 ; 0,0019 ; 0,0005 ; 0,0005 | < 0,00001 |
| Soleil | IAU | < 0,00001 | 0,0004 | < 0,00001 |
| Mercure, Vénus, Mars, Pluton, 12 lunes | IAU | ≤ 0,00001 | ≤ 0,00005 | < 0,00001 |
| Pallas | IAU | < 0,00001 | 0,00001 | 0,29 (ellipsoïde triaxial, conversion de latitude sans objet) |
| Cérès | « IAU », autre modèle | 0,005 | −0,88 (1976) ; +0,28 (2026) ; +1,44 (2076) | 0,005 |
| Vesta | « IAU », autre modèle | 0,11 | −2,29 (1976) ; +1,03 (2026) ; +4,36 (2076) | 0,19 |

Résidu des géantes, constant dans le temps : il vaut `Ẇ R/c` (Jupiter : 71 492 km, 0,238 s, 0,0024°). Horizons date donc la lumière de la surface,
le script du centre. Ce n'est pas une erreur du modèle.

**Cérès et Vesta** : les écarts sont linéaires (6,3 × 10⁻⁵ et 1,8 × 10⁻⁴ ° par jour) et s'annulent vers 2014 et 2011, époques des mesures de Dawn
(interprétation). Le modèle d'Horizons n'est pas documenté dans sa réponse : **origine NON VÉRIFIÉE**. [PCK11] est gardé : c'est la source unique, et son
méridien est celui des cartes (§ 9). Ces deux corps ne servent pas de cas de test contre Horizons.

**Bon sens** (calculé au 2026-07-01 : pôle contre normale de l'orbite du barycentre) : Mercure 0,03°, Vénus 2,64°, Terre 23,44°, Mars 25,20°, Jupiter
3,12°, **Saturne 26,73°**, **Uranus 82,23°**, Neptune 28,35°, Pluton 119,61°. Uranus tourne à l'envers autour de son pôle nord IAU : son
obliquité usuelle est 180 − 82,23 = **97,77°** (Vénus : 177,36°).

**Faces synchrones**, longitude est du point sous la planète, aux mêmes dates : Lune −4,3 ; +5,0 ; −3,2 ; +2,8° (librations, latitude ≤ 6,7°) ; **Io
−0,01 ; −0,67 ; +0,08 ; −0,61°** ; Europe −0,8 à −1,9° ; Ganymède −2,2 à −2,6° ; Callisto +0,5 à +1,7° ; Titan −0,3 à +4,9° ; Triton +2,7 à
+2,8° ; Charon +1,4 à +1,6° ; lunes d'Uranus +0,3 à +1,5°. Un biais de 1 à 3° est normal (Horizons donne les mêmes valeurs) : un test « longitude ≈ 0 »
doit accepter 8° pour la Lune et 6° pour les autres.

### 8.1 Cas chiffrés de `TOL-80`

Mode d'emploi : `q` = orientation du produit à `t` ; `b = q⁻¹ u` (repère « sphère ») ; longitude est = `atan2(−b.z, b.x)`, latitude =
`asin(b.y)`. Pôle = `q * Y`, converti en α, δ. Directions arrondies à 10⁻⁹, instants à 1 ms.
« Vu de » : code NAIF de l'observateur (10 Soleil, 399 Terre, 599 à 899 planètes) ; vu de 10, le point est subsolaire.

| Cas (12 h TT) | `t` au corps (s TDB) | Direction ICRF unitaire `u` (corps vers observateur) | Horizons : lon. E ; lat. centrique | Horizons : pôle α ; δ | Modèle : lon. E ; lat. | Modèle : pôle α ; δ |
|---|---|---|---|---|---|---|
| Terre, vu de 10, 2026-07-01 | 836178692,717 | −0,161711225 ; 0,905430095 ; 0,392486717 | 3,38081 ; 23,08476 | 0,63536 ; 89,85156 | 3,46634 ; 23,08286 | 359,83015 ; 89,85241 |
| Terre, vu de 10, 1976-07-01 | −741658107,349 | −0,175142320 ; 0,903281432 ; 0,391673106 | 3,27015 ; 23,08084 | 181,08214 ; 89,87043 | 3,33269 ; 23,08316 | 0,15065 ; 90,13090 |
| Lune, vu de 399, 2026-07-01 | 836179198,656 | −0,435115560 ; 0,804618796 ; 0,404058217 | 356,78202 ; 3,85791 | 271,87964 ; 67,95253 | 356,78003 ; 3,85778 | 271,87897 ; 67,95227 |
| Mars, vu de 10, 2076-07-01 | 2414101622,253 | 0,680586350 ; 0,672704736 ; 0,290293918 | 161,76522 ; 15,12418 | 317,59800 ; 52,83920 | 161,76527 ; 15,12418 | 317,59800 ; 52,83920 |
| Jupiter, vu de 10, 2026-07-01 | 836176567,078 | 0,556085690 ; −0,758921887 ; −0,338830747 | 79,72659 ; 0,72458 | 268,05767 ; 64,49668 | 79,72899 ; 0,72458 | 268,05767 ; 64,49668 |
| Saturne, vu de 10, 2026-07-01 | 836174478,095 | −0,990160457 ; −0,139148234 ; −0,014833673 | 119,22382 ; −6,29187 | 40,57946 ; 83,53594 | 119,22571 ; −6,29187 | 40,57946 ; 83,53594 |
| Uranus, vu de 10, 2026-07-01 | 836169490,466 | −0,475514975 ; −0,808264556 ; −0,347266347 | 246,74882 ; 72,31501 | 257,31100 ; −15,17500 | 246,74833 ; 72,31501 | 257,31100 ; −15,17500 |
| Io, vu de 599, 2026-07-01 | 836179198,593 | 0,996394972 ; 0,069388162 ; 0,048809242 | 0,07835 ; −0,00224 | 268,10249 ; 64,48280 | 0,07836 ; −0,00224 | 268,10249 ; 64,48280 |
| Titan, vu de 699, 2026-07-01 | 836179195,848 | 0,509348998 ; −0,860467616 ; 0,012612691 | 4,55015 ; −0,29198 | 39,48270 ; 83,42790 | 4,55016 ; −0,29198 | 39,48270 ; 83,42790 |
| Miranda, vu de 799, 2076-07-01 | 2414102399,566 | −0,901655702 ; 0,277546939 ; −0,331639400 | 1,51043 ; −0,17974 | 256,95753 ; −10,87489 | 1,51043 ; −0,17974 | 256,95753 ; −10,87489 |
| Triton, vu de 899, 1976-07-01 | −741657601,183 | −0,927166339 ; −0,365170679 ; 0,083743383 | 2,70962 ; 0,02164 | 293,30776 ; 20,84461 | 2,70962 ; 0,02164 | 293,30776 ; 20,84461 |
| Neptune, vu de 10, 2076-07-01 | 2414087443,176 | 0,389564280 ; −0,848923948 ; −0,357166350 | 122,18612 ; 25,84150 | 299,78972 ; 43,05741 | 122,18664 ; 25,84150 | 299,78972 ; 43,05741 |

Pour le pôle de la Terre, comparer les **vecteurs** (angle), jamais α seul : près de 90° de déclinaison, α est mal défini.

**Contrôle négatif** (CA-128) : avec `DQuat::IDENTITY`, chaque cas doit échouer (pôle sur `+Y` ICRF : écart d'axe ≥ 85,8° sur les 12 cas, calculé).

## 9. Cartes : méridien et sens

Le shader lit `u = 0,5 + longitude_est/360`, pôle nord en haut : il attend la longitude 0 au centre et l'est à droite. Contrôle du 2026-12-15 : textures
livrées (`assets/textures/*.ktx2`) décodées, croix posée aux coordonnées du Gazetteer IAU/USGS (fichiers
`<CORPS>_nomenclature_center_pts.zip`, https://planetarynames.wr.usgs.gov/GIS_Downloads), alignement jugé à l'œil (~1°).

| Textures | Centre de l'image livrée | Sens | Repères contrôlés | À décaler |
|---|---|---|---|---|
| Terre (jour et nuit) | 0° (Greenwich) | est à droite | Continents, villes | non |
| Lune | 0° | est à droite | Tycho, Copernic, Tsiolkovskiy | non |
| Mercure | 0° | est à droite | Kuiper (31,3° O, 11,3° S), Debussy, Rachmaninoff | non |
| Mars | 0° | est à droite | Olympus Mons, Huygens, Lyot | non |
| Pluton, Cérès | 0° après le décalage de 180° **déjà fait** au build | est à droite | Wright Mons, Elliot ; Occator, Haulani | non |
| Vesta | 0° | est à droite | Marcia (339,5° E), Numisia, Cornelia ; Claudia = 146° E au Gazetteer | non |
| Io, Triton, Charon | 0° | est à droite | Pélé, Loki, Prométhée ; Akupara ; Kubrick, Clarke | non |
| Europe, Ganymède, Callisto, Titan | 0° après le décalage de 180° **déjà fait** au build | est à droite | Pwyll ; Osiris, Tros ; Valhalla ; Menrva, Kraken | non |
| Miranda, Ariel, Umbriel, Titania, Obéron | 0° | est à droite | Elsinore ; Kachina ; Wunda ; Gertrude, Ursula ; Hamlet | non |
| Soleil, Vénus, Jupiter, Saturne, Uranus, Neptune | **inconnu** (Solar System Scope ne le documente pas) | supposé est à droite | Aucun repère fixe | sans objet |

**Aucune carte ne demande un nouveau décalage.** Piège évité pour Vesta : deux systèmes existent, décalés de 150° (Claudia à 356° E ou à 146° E).
La carte, le Gazetteer et W₀ = 285,39° de [PCK11] sont dans le même (Claudia à 146° E). Ne pas prendre le W₀ de
l'autre système (75,39° selon un document PDS de Dawn vu seulement par extrait, accès refusé : **NON VÉRIFIÉ**, non utilisé).

Jupiter : la Grande Tache rouge est à ~48° O sur la texture. Sa longitude réelle en Système III dérive avec le temps : sa position affichée est
fausse d'un angle non déterminé. La date et le méridien de la carte sont **NON VÉRIFIÉS**.

## 10. Ce que le modèle ignore

Nutation, mouvement du pôle et variations de la durée du jour (Terre) ; rotation différentielle et vents (Soleil, Vénus, géantes) ; libration physique fine de la Lune
(résidu 0,003° contre `MOON_ME`) ; couples de marée et changements de rotation par impact ou par événement ; repère dynamique propre des lunes
quand la simulation s'écarte de l'histoire réelle (les termes périodiques restent ceux de l'histoire réelle).
