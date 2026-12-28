# E2.2, mesure d'entrée : le moteur actuel jusqu'à 10 000 ans contre JPL DE441

_2026-12-24, branche `docs/e2.2-cadrage` (`d4e5b78`), Ryzen 5 5500. Remplace les estimations de
[options-e2.2.md § 7.2](../../docs/physics/options-e2.2.md). Mesure seule : aucun modèle, aucun seuil modifié._

## L'essentiel

- **Contrôle à + 100 ans : concordant.** Les 14 écarts sont ceux du banc 4b (`measurements/4b/cell-1976_01_01-optA.txt`), à tous
  les chiffres affichés.
- **10 000 ans coûtent 1 min 30 s sans lunes** (un fil). Avec les 12 lunes hors Terre : environ 1 h sur un fil, 34 min sur cinq (extrapolé de 100 ans).
- **Les planètes restent justes à quelques milliers de kilomètres près à + 3 000 ans**, sauf Neptune (24 000 km) et Pluton (129 000 km).
  C'est surtout une avance ou un retard sur l'orbite : la forme des orbites ne bouge presque pas.
- **La Lune se dégrade la première** : 6 200 km à + 1 000 ans, 34 000 km à + 3 000 ans, 250 000 km (37° d'avance) à + 10 000 ans. La marée
  Terre-Lune, absente du moteur, est la première cause.
- **L'intégrateur n'est pas en cause** : 1,2 km au pire sur 10 000 ans (Lune), 170 m pour les planètes. Tout le reste est le modèle.

## Écarts à DE441

Départ 1976-01-01 TDB. Écart de position en km : **au jour dit (pire relevé depuis le départ)**. Planètes, Soleil et astéroïdes :
barycentrique. Lune : géocentrique. Jupiter à Pluton : barycentre du système.

| Corps | + 100 | + 300 | + 600 | + 1 000 | + 3 000 | + 8 000 |
|---|---|---|---|---|---|---|
| Soleil | 10,4 (10,4) | 229 (229) | 343 (343) | 676 (676) | 1 744 (1 744) | 4 809 (4 811) |
| Mercure | 16,4 (16,4) | 240 (240) | 346 (363) | 685 (685) | 1 514 (2 019) | 8 542 (9 913) |
| Vénus | 10,3 (10,3) | 231 (231) | 347 (347) | 631 (718) | 1 630 (2 138) | 9 234 (9 234) |
| Terre | 12,5 (12,5) | 226 (226) | 352 (353) | 673 (703) | 1 701 (1 847) | 6 728 (6 728) |
| Mars | 21,8 (21,9) | 224 (224) | 360 (431) | 647 (668) | 1 846 (1 981) | 6 727 (6 727) |
| Jupiter | 53,1 (53,1) | 126 (301) | 388 (552) | 728 (1 021) | 2 590 (2 590) | 4 499 (6 124) |
| Saturne | 31,1 (31,1) | 206 (272) | 341 (421) | 719 (751) | 2 028 (2 028) | 4 967 (5 115) |
| Uranus | 117 (138) | 495 (495) | 1 120 (1 245) | 2 041 (2 041) | 3 393 (3 896) | 11 113 (14 021) |
| Neptune | 875 (875) | 2 385 (2 385) | 7 474 (7 474) | 11 543 (11 846) | 22 856 (24 300) | 18 379 (24 300) |
| Pluton | 690 (690) | 4 587 (4 587) | 12 767 (12 767) | 7 378 (15 732) | 129 449 (129 449) | 375 453 (569 955) |
| **Lune** | 398 (398) | 1 418 (1 418) | 2 930 (2 930) | 6 207 (6 207) | 33 622 (33 622) | 163 594 (176 934) |
| Cérès | 574 (574) | 6 221 (6 221) | 11 502 à + 520 | — | — | — |
| Pallas | 138 (138) | 5 026 (5 026) | 7 726 (10 454) à + 520 | — | — | — |
| Vesta | 198 (198) | 212 (812) | 660 (812) à + 520 | — | — | — |

**Où la référence s'arrête** (réponses d'Horizons, 2026-12-24) : planètes, Soleil et Lune au **9999-12-30**, soit + 8 024 ans ; Cérès, Pallas et
Vesta au **2500-12-31**, soit + 524 ans. DE441 lui-même va jusqu'en 17191, mais il faudrait lire son fichier et non l'API.

**+ 10 000 ans, par un second départ.** Depuis l'an −24 (JD 1712278,5), T0 + 10 000 ans tombe en 9976. Cette scène n'a pas les trois
astéroïdes (inconnus d'Horizons à cette date), ce qui la dégrade : comparée au départ 1976, elle est 6 à 14 fois moins bonne à
+ 100 ans pour les planètes intérieures.

| Pire relevé, km | + 100 | + 1 000 | + 3 000 | + 8 000 | **+ 10 000** |
|---|---|---|---|---|---|
| Mercure, Vénus, Terre | 185 | 1 651 | 4 255 | 11 583 | **16 963** |
| Mars | 134 | 1 275 | 7 145 | 22 742 | **29 132** |
| Jupiter, Saturne, Uranus | 117 | 1 263 | 5 293 | 11 623 | **15 126** |
| Neptune | 909 | 9 803 | 18 364 | 27 015 | **29 444** |
| Pluton | 160 | 9 029 | 34 455 | 473 947 | **643 664** |
| Lune (géocentrique) | 383 | 6 084 | 33 277 | 168 905 | **251 123** |

Les deux départs donnent la même Lune à 5 % près. Pour Mars et Pluton ils diffèrent d'un facteur 3 à 4 à + 3 000 ans.

## Place sur l'orbite, ou forme de l'orbite ?

Écart relatif au Soleil (à la Terre pour la Lune). Terre : forme de l'orbite du barycentre Terre-Lune.

| Corps, + 8 000 ans | Le long de l'orbite | Avance ou retard | Demi-grand axe | Excentricité | Plan de l'orbite |
|---|---|---|---|---|---|
| Mercure | 9 124 km | 40″ | 7 m | 2 × 10⁻⁸ | 0,15″ |
| Terre | 6 027 km | 8,3″ | 0,5 km | 2 × 10⁻⁸ | 0,02″ |
| Mars | 3 168 km | 2,6″ | 0,2 km | 8 × 10⁻⁸ | 0,02″ |
| Jupiter | 2 262 km | 0,6″ | 1,1 km | 1 × 10⁻¹⁰ | 0,005″ |
| Neptune | 18 340 km | 0,8″ | 56 km | 3 × 10⁻⁸ | 0,09″ |
| Pluton | 351 300 km | 13″ | 487 km | 3 × 10⁻⁶ | 1,7″ |
| Lune | 166 000 km | 23,5° | 1 424 km | 5 × 10⁻³ | 400″ |

La forme est donc valable bien au-delà de la position. Les autres corps et durées : `tableaux.txt` et `ecarts.csv`.

## D'où viennent les écarts

| Écart | Cause | Preuve |
|---|---|---|
| Lune, partie en `t²` | **Marée Terre-Lune absente** | La longitude moyenne de la Lune (Pandora − DE441) s'ajuste avec un terme de 12,5 à 12,8″/siècle² sur 600 à 3 000 ans. La marée seule en prédit 13 (½ × 26″/siècle², source [NA] des options). Soit 1 270″ sur 3 176″ à + 1 000 ans, et 11 400″ sur 17 000″ à + 3 000 ans |
| Lune, partie en `t` : ~200″/siècle | **Non identifiée** | C'est elle qui domine jusqu'à ~1 600 ans. Elle existait déjà à + 100 ans (398 km) |
| Cérès, Pallas, Vesta | **13 gros astéroïdes absents** | En les ajoutant (SB441-N16), le pire à + 500 ans tombe de 10 895 à 551 km (Cérès), 10 454 à 351 (Pallas), 812 à 356 (Vesta). Rien de notable ne change pour les planètes |
| Soleil et planètes intérieures, écart commun de 0,6 km/an | **Dérive d'ensemble du barycentre des corps simulés** | Il se déplace en ligne droite de 611 km en 1 000 ans ; dans DE441 il reste à moins de 220 km de son point de départ. L'écart du Soleil égale cet écart à 1 km près. Origine : les corps de DE441 absents du moteur, Éris surtout (établi le 2026-12-28, [mesure](../e22a-avance/LECTURE.md)) |
| Neptune, Pluton | **Non identifiée** | Ni les astéroïdes ni l'intégrateur |

**La dérive commune ne se voit pas** : elle déplace tout le système. Rapportée au Soleil, l'erreur à + 1 000 ans n'est que de 17 km pour Mercure, 108 pour Vénus,
28 pour la Terre, 117 pour Mars. Un seuil barycentrique mesurerait donc surtout cette dérive.

## Énergie et coût

| Durée | Énergie newtonienne | Énergie du modèle (avec 1PN et J2 terrestre) | Calcul sans lunes, 1 fil |
|---|---|---|---|
| + 100 ans | 2,3 × 10⁻⁹ | 3,4 × 10⁻¹² | 0,8 s |
| + 1 000 ans | 2,4 × 10⁻⁹ | 5,6 × 10⁻¹² | 8 s |
| + 3 000 ans | 2,5 × 10⁻⁹ | 5,6 × 10⁻¹² | 26 s |
| + 10 000 ans | 2,5 × 10⁻⁹ | 9,2 × 10⁻¹² | 86 s |

Écart relatif maximal depuis le départ. L'oscillation de 2,5 × 10⁻⁹ est l'effet normal du 1PN (`TOL-14` : 10⁻⁸), pas une dérive.

| Scène, sans masses-tests | Par millénaire | 10 000 ans |
|---|---|---|
| Sans lunes, 1 fil | **8 s** | 86 s, mesuré |
| Avec les 12 lunes, 1 fil | **362 s** | ~1 h, extrapolé |
| Avec les 12 lunes, 5 fils | **202 s** | ~34 min, extrapolé |

Avec lunes : mesuré sur 100 ans, deux fois, à 1 % près. Les 10 000 ans avec lunes n'ont pas été lancés (borne des 40 minutes sur un fil). C'est inutile pour
la précision : les planètes ne lisent jamais les lunes (ADR-0029), leurs positions sont les mêmes. Coût du noyau seul : le monde du produit
(sauvegardes, détection, publication) s'y ajoute et n'est pas mesuré.

## Proposition de paliers affichables

**Proposition, non décidée.** « À moins de », arrondi au-dessus du pire relevé des deux départs.

| Jusqu'à | Mercure à Mars | Jupiter, Saturne, Uranus | Neptune | Pluton | Lune autour de la Terre | Cérès, Pallas, Vesta |
|---|---|---|---|---|---|---|
| 100 ans | 200 km | 200 km | 1 500 km | 1 500 km | 500 km | 1 000 km |
| 300 ans | 1 000 km | 1 000 km | 5 000 km | 8 000 km | 2 000 km | 10 000 km |
| 1 000 ans | 2 500 km | 3 000 km | 20 000 km | 25 000 km | 10 000 km | non vérifié |
| 3 000 ans | 10 000 km | 8 000 km | 40 000 km | 200 000 km | 50 000 km | non vérifié |
| 10 000 ans | 50 000 km | 25 000 km | 50 000 km | 1 million de km | **position non prédite** | non vérifié |

- Jusqu'à 300 ans : « Positions calculées. » Jusqu'à 3 000 ans : « Positions approchées. »
- Au-delà : « Planètes : approchées. Lune : place sur son orbite non prédite. » Le seuil de 3 000 ans pour la Lune est un choix : elle a alors 5° d'avance, ~9 h.
- Éclipses : dès + 1 000 ans, l'erreur de la Lune vaut ~1 h 40 (calcul, 6 200 km à 1,02 km/s). Ne pas les dater au-delà de quelques siècles.
- Pour les futurs seuils de test, je propose un écart **rapporté au Soleil**, avec un contrôle séparé de la dérive du barycentre.

## Limites

- Deux dates de départ seulement, un relevé tous les 20 ans puis tous les 100 (200 pour le départ ancien) : un pic plus haut entre deux relevés est possible, d'où la marge des paliers.
- L'écart à DE441 n'est pas l'écart au ciel réel : l'incertitude propre de DE441 à 10 000 ans n'est pas comptée (**NON VÉRIFIÉE** ici).
- Lunes des autres planètes : précision non mesurée au-delà de 100 ans. Axes des planètes, heure et face de la Terre : non mesurés.
- Le pôle terrestre du moteur est un polynôme moderne, faux après des millénaires ; son effet sur la Lune n'a pas été isolé.
- Au-delà de + 524 ans, aucun chiffre pour les astéroïdes.

## Rejouer

Depuis la racine, en Bash. Il faut `.cache/sb441-n16.bsp` (voir `crates/world/tests/reference27/mod.rs`). Horizons n'est interrogé que si `.cache/horizons` est vide.

```bash
python measurements/e22-entree/e22_long_horizon.py prepare
W=$(pwd -W)/.cache/e22
run() { PANDORA_E22_SCENE=$W/$2.txt PANDORA_E22_OUT=$W/out-$1.csv cargo test -p pandora-sim --release --locked \
  --test e22_long_horizon -- --ignored --nocapture --exact e22_run_scene; }
run base base; run ancien ancien; run ast16 ast16; run sans-ast sans-asteroides
PANDORA_E22_EPS=1e-10 run eps base
python measurements/e22-entree/e22_long_horizon.py analyse > measurements/e22-entree/tableaux.txt
cargo test -p pandora-sim --release --locked --test e22_long_horizon -- --ignored --nocapture --exact e22_cost_with_moons
```

Environ 7 minutes en tout. Fichiers : `e22_long_horizon.py` (scènes, références, analyse), `tableaux.txt` (sortie de l'analyse), `ecarts.csv`
(tous les relevés), `crates/sim/tests/e22_long_horizon.rs` (tests `#[ignore]`). Les états bruts restent dans `.cache/e22/`.
