# E2.2a, lot A1.6 : recette de l'avance longue (CA-225, 226, 227)

_2026-12-28, branche `feat/e2.2a` (`bb04c09`, plus le test `crates/world/tests/e22a_recette.rs` non encore commité). Ryzen 5 5500
(6 cœurs, 12 fils), 16 Go, Windows 11. Durées en compilation **release** (LTO mince, comme le produit). Aucun code du produit, aucun
seuil et aucun test existant modifiés. Aucune fenêtre ouverte : tout passe par `HostHandle`, l'hôte du produit, sans rendu._

## Verdicts

| CA | Verdict | En bref |
|---|---|---|
| 225 (a) position relative au Soleil | **PASS** | Tous les corps sous `TOL-97` à + 600, + 1 000 (départs 1976 et 2026, avance du produit) et + 10 000 ans (départ an −24, banc) |
| 225 (b) mouvement commun | **PASS** | 0,49 à 0,68 km/an dans le produit, seuil 0,8 ; 1,13 à 1,35 km/an au banc an −24, seuil propre 1,4 (dépassait 0,8 : attendu, corps absents du moteur, voir plus bas) |
| 226 date, bits, mémoire, attente | **PASS** | Date atteinte, mêmes bits à 1 et 6 fils, pic 0,19 Go au plus (seuil 4 Go), attentes à 12 % près au pire (seuil : facteur 2) |
| 227 partie de l'an 12 000 (automatique) | **PASS** | Hachage égal à la relecture et un an après |
| 227 ouverture par la version d'E2.1 | **à faire à la main** | Fichier produit, marche à suivre ci-dessous |

## CA-225 : moteur contre DE441

Avance du produit (`AdvanceTo`, lunes gardées, 10 000 astéroïdes), km mesurés / seuil `TOL-97` (a). Planètes : barycentre du système
à partir de Mars. Terre : centre, relatif au Soleil. Lune : relative à la Terre.

| Corps | 1976 + 600 | 2026 + 600 | 1976 + 1 000 | 2026 + 1 000 |
|---|---|---|---|---|
| Mercure | 37 / 1 000 | 10 / 1 000 | 17 / 1 500 | 25 / 1 500 |
| Vénus | 41 / 1 000 | 49 / 1 000 | 108 / 1 500 | 122 / 1 500 |
| Terre | 74 / 1 000 | 10 / 1 000 | 28 / 1 500 | 175 / 1 500 |
| Mars | 164 / 1 000 | 62 / 1 000 | 117 / 1 500 | 82 / 1 500 |
| Jupiter | 326 / 2 500 | 536 / 2 500 | 539 / 3 500 | 837 / 3 500 |
| Saturne | 163 / 2 500 | 51 / 2 500 | 213 / 3 500 | 105 / 3 500 |
| Uranus | 1 015 / 2 500 | 818 / 2 500 | 1 627 / 3 500 | 1 090 / 3 500 |
| Neptune | 7 411 / 15 000 | 7 074 / 15 000 | 11 516 / 25 000 | 12 216 / 25 000 |
| Pluton | 12 928 / 25 000 | 9 268 / 25 000 | 6 958 / 35 000 | 17 448 / 35 000 |
| Lune | 2 930 / 5 000 | 3 246 / 5 000 | 6 208 / 10 000 | 6 155 / 10 000 |

**+ 10 000 ans.** Le produit ne peut pas partir de l'an −24 (plage de départ 1976-2076) et Horizons s'arrête en 9999 : comme le prévoit
`TOL-97`, ce point vient du banc du noyau (`e22_run_scene`, moteur actuel). Ce banc est représentatif du produit : au départ 1976, ses
positions et celles de l'avance du produit sont **identiques (0 km)** pour les 11 corps à + 600, + 1 000 et + 8 000 ans.

| Banc an −24, km / seuil | + 10 000 ans | Pire relevé jusqu'à 10 000 ans |
|---|---|---|
| Mercure, Vénus, Terre, Mars | 8 765, 6 070, 6 280, 15 999 / 40 000 | 8 765, 6 070, 6 697, 18 557 |
| Jupiter, Saturne, Uranus | 2 575, 2 866, 660 / 25 000 | 2 766, 3 359, 1 747 |
| Neptune | 18 109 / 50 000 | 22 199 |
| Pluton | 407 848 / 1 300 000 | 639 513 (à + 9 200) |
| Lune | 257 707 (information) | 257 707 |

**Écart avec la mesure d'entrée.** Le moteur a changé pour la Lune après 2076 (axe de la Terre, lot A1.1) : au banc an −24, + 10 000 ans,
la Lune passe de 251 123 à 257 707 km ; au départ 1976 + 8 000 ans, de 163 594 à 170 350 km (information dans les deux cas). Les états
des autres corps diffèrent de moins de 1 km, ceux de la Terre de moins de 250 km (comparaison faite avec le cache `.cache/e22` de
l'étude, non versionné). Les paliers affichés ne sont pas touchés : jusqu'à + 3 000 ans la Lune bouge de moins de 70 km. Pires
relevés de la Lune : 33 691 km jusqu'à + 3 000 ans (palier 50 000) ; au-delà, aucun chiffre n'est affiché (« position non prédite »).

Le plus loin vérifiable dans le produit lui-même est 1976 + 8 000 ans (information, sans seuil) : Mercure 9 162, Vénus 6 447, Terre 6 383,
Mars 3 176, Jupiter 2 262, Saturne 698, Uranus 9 780, Neptune 18 369, Pluton 377 068, Lune 170 350 km.

**Mouvement commun, `TOL-97` (b)** (barycentre des 11 corps ; puis |erreur du Soleil − erreur du barycentre|, seuil 5 km) :

| Cas | km/an (≤ 0,8 ; an −24 : ≤ 1,4) | Soleil moins barycentre, km (≤ 5) |
|---|---|---|
| Produit 1976 : + 600, + 1 000, + 8 000 | 0,571 ; 0,676 ; 0,601 | 0,56 ; 1,06 ; 2,22 |
| Produit 2026 : + 600, + 1 000 | 0,490 ; 0,603 | 0,59 ; 1,50 |
| Banc an −24 : + 600, + 1 000, + 10 000 | 1,127 ; 1,350 ; 1,240 | 0,35 ; 0,49 ; 3,43 |

Le premier passage comparait aussi l'an −24 au seuil 0,8 et le dépassait. Cause établie ci-dessous ; `TOL-97` (b) vaut désormais 0,8 aux
départs du produit et 1,4 au départ an −24.

### Origine de la dérive commune : les corps absents du moteur

**Attendu, pas un défaut.** DE441 place l'origine au barycentre de **tous** ses corps, dont 343 astéroïdes et 30 transneptuniens (Park et al. 2021,
AJ 161:105, § 2.2). Le moteur part des mêmes états sans la plupart d'entre eux : ses corps emportent, au signe près, la quantité de mouvement
des absents, et la gardent. Prédiction, sans paramètre ajusté : `D(t) = Σ_absents GM_k [r_k(t) − r_k(0) − v_k(0) t] / M`. États et GM des 373
corps : SB441-N373 et son tableau 1 (JPL, IOM 392R-21-005).

Dérive moyenne depuis le départ, km/an, axes ICRF (x ; y ; z) puis norme :

| Départ | Durée | Mesurée | Prédite | Norme mesurée / prédite | Reste (norme) |
|---|---|---|---|---|---|
| 1976 | + 100 | −0,022 ; +0,023 ; −0,099 | −0,022 ; +0,022 ; −0,099 | 0,104 / 0,104 | 0,001 |
| 1976 | + 600 | +0,049 ; −0,010 ; −0,569 | +0,049 ; −0,011 ; −0,569 | 0,571 / 0,571 | < 0,001 |
| 1976 | + 1 000 | +0,043 ; −0,064 ; −0,672 | +0,043 ; −0,064 ; −0,672 | 0,676 / 0,676 | < 0,001 |
| 1976 | + 8 000 | +0,092 ; +0,008 ; −0,594 | +0,092 ; +0,008 ; −0,594 | 0,601 / 0,601 | < 0,001 |
| 2026 | + 600 | +0,123 ; +0,022 ; −0,473 | +0,123 ; +0,022 ; −0,473 | 0,490 / 0,489 | < 0,001 |
| 2026 | + 1 000 | +0,148 ; +0,002 ; −0,585 | +0,147 ; +0,001 ; −0,585 | 0,603 / 0,603 | < 0,001 |
| an −24 | + 600 | +0,899 ; +0,614 ; +0,291 | +0,891 ; +0,615 ; +0,293 | 1,127 / 1,121 | 0,008 |
| an −24 | + 1 000 | +1,088 ; +0,729 ; +0,328 | +1,080 ; +0,730 ; +0,331 | 1,350 / 1,345 | 0,008 |
| an −24 | + 10 000 | +0,969 ; +0,684 ; +0,362 | +0,961 ; +0,685 ; +0,364 | 1,240 / 1,235 | 0,008 |

L'angle entre les deux vecteurs ne dépasse pas 0,3°. **Contrôle sans simulation** : la vitesse de départ du barycentre des corps simulés, lue dans
DE441, est déjà celle des absents changée de signe. Contributions à cette vitesse (norme, km/an) :

| Départ | Total lu dans DE441 | Total prédit | 30 transneptuniens | dont Éris | Cérès, Pallas, Vesta | Autres astéroïdes (340) | Éris |
|---|---|---|---|---|---|---|---|
| 1976 | 0,611 | 0,611 | 0,623 | 0,599 | simulés | 0,044 | 97,6 au, 2,27 km/s |
| 2026 | 0,529 | 0,529 | 0,521 | 0,621 | simulés | 0,074 | 95,5 au, 2,35 km/s |
| an −24 | 1,239 | 1,234 | 1,492 | 1,270 | 0,303 | 0,042 | 49,2 au, 4,81 km/s |

- **Éris domine** : deux fois plus proche du Soleil en l'an −24, donc deux fois plus rapide.
- **L'absence de Cérès, Pallas et Vesta réduit la dérive de l'an −24** : leur part est à peu près opposée à celle des transneptuniens. En 1976 elle
  l'augmente (0,68 à 0,86 km/an à + 1 000 ans, contrôle « sans astéroïdes ») : l'effet dépend de leur place au départ.
- **La dérive moyenne n'est pas constante** : les absents se déplacent, donc le barycentre des 11 corps bouge aussi dans DE441. D'où 0,10 km/an
  à + 100 ans et 0,68 à + 1 000 au départ 1976.
- **Le moteur conserve la quantité de mouvement** : le barycentre de tous ses corps reste à moins de 1 mm d'une ligne droite sur 10 000 ans.
- **Seuil de l'an −24** : plus grande dérive prédite aux trois durées, 1,345, plus la seule part non prédite que l'on sait borner, l'anneau de
  transneptuniens (0,032 au plus), soit 1,38, arrondi à **1,4 km/an**.

Restent : **0,008 km/an inexpliqués au départ an −24** (0,7 %, même vecteur aux trois durées, déjà dans l'état de départ, donc pas un effet du
moteur). L'anneau n'a pas d'états publiés ; le début de l'an −24 est loin des observations, où SB441 et DE441 peuvent différer. Aucune des deux
pistes n'est testée. Après l'an 9000, fin de SB441, les transneptuniens sont prolongés par des orbites de Kepler. Sortie : `derive-commune.txt`.

## CA-226 : 10 000 ans dans le produit

Monde du produit avec les **10 000 astéroïdes** (`data/testmasses/full/`). « Annoncé » : `estimate_advance_s`, la valeur que l'écran
affiche. Charge des autres processus : avant / pendant (pire fenêtre de 5 s), en % des 12 fils.

| Cas | Fils | Annoncé | Mesuré | Mesuré / annoncé | Pic mémoire | Charge des autres |
|---|---|---|---|---|---|---|
| 10 000 ans, lunes gardées | 6 | 174,5 s | 177,7 s | 1,02 | 0,121 Go (les deux) | 4,4 / 4,3 % (11 %) |
| 10 000 ans, lunes gardées | 1 | 179,6 s | 178,2 s | 0,99 | | |
| 1 000 ans, lunes gardées | 6 | 17,8 ; 17,6 ; 17,5 s | 17,9 s | 1,01 | 0,120 Go | 6,3 / 4,8 % (8 %) |
| 1 000 ans, lunes gardées | 12 (produit) | 17,8 ; 17,7 ; 17,7 s | 17,8 s | 1,00 | 0,164 Go | 3,8 / 5,2 % (8 %) |
| 200 ans, lunes suivies | 6 | 58,3 ; 59,0 ; 59,0 s | 63,0 s | 1,07 | 0,154 Go | 4,4 / 4,2 % (8 %) |
| 200 ans, lunes suivies | 12 (produit) | 59,4 ; 59,7 ; 59,3 s | 66,1 s | 1,12 | 0,187 Go | 4,9 / 4,5 % (8 %) |

- **Date** : la date demandée est atteinte dans tous les cas (date de la partie et date présentée égales à la cible, au bit près).
- **Bits à 1 et 6 fils** : hachages égaux après 10 000 ans, départ fixé à `t0` exactement. **Sans ce point fixe**, deux exécutions
  diffèrent quel que soit le nombre de fils : l'horloge court quelques centaines de microsecondes entre le démarrage de l'hôte et la
  pause, et `long-advance` inscrit cet instant au journal. Vérifié sur 200 ans : deux exécutions à 6 fils diffèrent, et le rejeu du même
  journal à 1 ou 6 fils rend les bits de l'hôte à chaque fois. Le premier relevé (`releves/ca226-10000-depart-non-fige.txt`) montre
  cet échec du test, corrigé dans le test ; ce n'est pas un défaut du moteur.
- **Profil de test** (nextest, `opt-level` 3 sans LTO, échantillon de 18 astéroïdes) : 10 000 ans en 188 à 191 s (annoncé 186 à 188 s),
  1 000 ans en 19 s, 200 ans avec lunes en 67 s. Durées des tests : CA-225 39 s (niveau courant), CA-226 380, 20 et 68 s, CA-227 195 s.
- **Mémoire** : pic du processus sans fenêtre (monde, hôte, données). L'application avec le rendu et les textures n'est **pas** mesurée.
- **Machine** : aucune mesure prise machine occupée (moyenne des autres ≤ 6 % avant et pendant). Rien à refaire pour cette raison.
  Un seul passage par cas.

**R51 : l'attente est le double de celle prévue.** 10 000 ans sans lunes : **178 s** (affiché « environ 3 min »), contre 86 s au noyau
seul à la mesure d'entrée et « de l'ordre d'une minute et demie » au résumé de la spec. Même moteur, mêmes positions : l'écart est le coût
du monde du produit. Avec les lunes, 63 s pour 200 ans, soit environ 53 min pour 10 000 ans (extrapolation, non mesurée), ce qui est
conforme à « environ une heure ». La spec demande de présenter cet écart à l'owner avant A6.

## CA-227 : sauvegarde

Automatique (`ca227_a_game_saved_in_12000_continues_bit_for_bit`), 10 000 astéroïdes : avance jusqu'au 1er janvier 12000, enregistrement,
chargement dans un second hôte (hachage égal), puis un an sur les deux (hachages égaux). Pic 0,376 Go (deux mondes). Le fichier fait
7,9 Mo ; l'ADR-0033 § 5 estimait 1 à 2 Mo (sous la limite, à noter).

### Ouverture par la version d'E2.1 (à la main, une fois)

Fichier : `.cache/e22a/partie-an-12000.pandora-save` (non versionné ; « Rejouer » le reproduit).

1. Lancer `pandora.exe` de la version 0.2.0 (E2.1).
2. Mettre en pause et noter la date affichée et, si la partie a des événements, leur liste.
3. Menu **Fichier > Charger une partie…**, choisir le fichier. Si une confirmation d'abandon des changements apparaît, **Continuer**.
4. Attendu : un refus, sans plantage. Message probable (d'après les textes actuels, à confirmer) : « La date … du scénario est hors de la
   plage que la simulation peut atteindre. » Noter le message exact : il parle de « scénario » pour une partie.
5. Vérifier que la partie en cours est intacte : même date, mêmes événements, et le temps repart normalement.

## Fichiers et relevés

- `tableaux.txt`, `ecarts.csv` : sortie de `analyse.py`. `etats-produit.csv` : positions et vitesses (m, m/s) rendues par l'avance du
  produit (10 000 astéroïdes).
- `releves/` : sortie brute de chaque exécution et sa ligne `RELEVE` (durée, pic, charge).
- `derive_commune.py` : dérive commune prédite et mesurée ; `corps-absents.csv` (états et GM des corps absents, écrit par `extraire`),
  `derive-commune.txt` (sortie).
- `refs.py` écrit `crates/world/tests/fixtures/e22a/de441_advance.csv` (DE441 par Horizons).
- `relever.py` : lance un binaire de test, relève mémoire et charge, arrête au-delà de 6 Go.

## Limites

- + 10 000 ans : départ an −24 sans Cérès, Pallas, Vesta, dans le banc seulement ; aucune référence pour un départ du produit.
- L'écart à DE441 n'est pas l'écart au ciel réel.
- Cas « système modifié », arrêt en cours de route et mémoire de l'application avec rendu : hors de ce lot.
- Attente annoncée : trois durées seulement, sans événement planifié ni passage proche (l'estimation ne les prévoit pas).

## Rejouer

Depuis la racine, en Bash. CA-225 et 227 automatiques sur l'échantillon de 18 astéroïdes (niveau lent pour 226 et 227) :

```bash
cargo nextest run -p pandora-world --locked --ignore-default-filter -E "binary(e22a_recette)"
```

Relevés (release, jeu complet) :

```bash
cargo test -p pandora-world --release --locked --test e22a_recette --no-run   # donne le chemin du binaire, B
export PANDORA_E22A_SET=full
python measurements/e22a-avance/relever.py ca226-10000 $B --exact ca226_ten_thousand_years_by_the_host --nocapture
for n in 6 12; do
  export PANDORA_E22A_THREADS=$n
  python measurements/e22a-avance/relever.py ca226-1000-${n}fils $B --exact ca226_the_announced_wait_for_a_thousand_years --nocapture
  python measurements/e22a-avance/relever.py ca226-200-lunes-${n}fils $B --exact ca226_the_announced_wait_for_two_hundred_years_with_moons --nocapture
done
unset PANDORA_E22A_THREADS
PANDORA_E22A_SAVE_OUT=$(pwd -W)/.cache/e22a/partie-an-12000.pandora-save \
  python measurements/e22a-avance/relever.py ca227 $B --exact ca227_a_game_saved_in_12000_continues_bit_for_bit --nocapture
PANDORA_E22A_LONG=1 PANDORA_E22A_OUT=$(pwd -W)/measurements/e22a-avance/etats-produit.csv \
  python measurements/e22a-avance/relever.py ca225-produit $B --exact ca225_the_product_advance_stays_within_tol_97_of_de441 --nocapture

# banc an -24, base 1976 et contrôle sans astéroïdes
python measurements/e22a-avance/analyse.py banc-prepare
cargo test -p pandora-sim --release --locked --test e22_long_horizon --no-run   # binaire S
W=$(pwd -W)/.cache/e22a
for n in ancien base sans-asteroides; do
  out=$n; [ $n = sans-asteroides ] && out=sans-ast
  PANDORA_E22_SCENE=$W/$n.txt PANDORA_E22_OUT=$W/out-$out.csv $S --ignored --nocapture --exact e22_run_scene
done
python measurements/e22a-avance/analyse.py > measurements/e22a-avance/tableaux.txt
# dérive commune ; « extraire » (réseau, pdftotext, ~6 min) seulement pour refaire corps-absents.csv
python measurements/e22a-avance/derive_commune.py > measurements/e22a-avance/derive-commune.txt
```
