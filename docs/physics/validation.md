# Validation — protocoles

_Version : 2026-10-11, complété le 2026-10-23 (notes TOL-16/17 et TOL-20, lot P1) et le 2026-11-04 (domaine intra-jour des masses-tests, `TOL-48` ; exactitude et fermeture des masses-tests après D59), puis le 2026-11-11 (lot P6 : cas des réponses A1 à A5, `TOL-54`), le 2026-11-23 (E1.2 : extraction Horizons des sous-systèmes, bancs des lunes, `TOL-60` à `TOL-79`) et le 2026-11-13 (relecture du lot Q4 ; amendement des cellules du banc ENF-06 **proposé, en attente d'accord owner**), puis le 2026-12-02 (lot 1f d'E1.2, passes 2 et 3 : contacts internes d'un système, oracle indépendant de la chute de Titan, Roche des membres, contact massif–massif sur l'ellipsoïde ; passe 4 : contact interne avant un contact massif en attente, rechargement avec une masse-test dans la couronne d'un système) et le 2026-12-03 (passe 5 : Roche des pas couverts et du pas coupé au contact en attente, R-2 (b) sur les membres, tir massif après le limiteur au rayon équatorial) et le 2026-12-03 (lot 2b d'E1.2 : contrôles des ombres Saturne–anneaux). 2026-12-18 (revue du lot 4b d'E1.2 : T0 opposable de `TOL-63`, GM des points B du global) ; 2026-12-19 (banc 4b rejoué après le correctif des points B : chiffres « après », référence à un bloc). Les seuils chiffrés sont dans [tolerances.md](tolerances.md) (identifiants `TOL-xx`) ; ce fichier
décrit les configurations et la façon de mesurer. Format de rapport : une ligne par contrôle — contrôle, configuration,
valeur mesurée, tolérance (`TOL-xx`), PASS/FAIL (skill `physics-validation`)._

## Plage de T0

| Élément | Valeur | Justification |
|---|---|---|
| Première date | **1976-01-01 00:00:00 TDB** (JD 2442778,5 TDB) | Après 1972 (UTC à secondes intercalaires, table ΔAT simple) ; ~50 ans avant aujourd'hui (2026-10-11) |
| Dernière date | **2076-12-31 00:00:00 TDB** (JD 2479668,5 TDB) | ~50 ans après aujourd'hui ; T0 + 100 ans = 2176 reste dans DE440 |
| Pas de la grille | 1 jour, à 00:00 TDB | Q1 (perimetre.md) |
| Nombre de dates | 36 891 | Calcul du 2026-10-11 |
| Validité de l'éphéméride | DE440 : 1549-12-21 à 2650-01-25 (en-tête `header.440`, GROUP 1010) ; DE441 : −13200 à +17191 ; planètes DE440/DE441 en accord à < 1 m sur la plage de DE440 (https://ssd.jpl.nasa.gov/planets/eph_export.html) | Toute la grille et tous les points de comparaison (jusqu'en 2176) sont dans la plage |

- Volume (point ouvert P5) : 36 891 × 14 corps × 6 float64 ≈ 24,8 Mo en binaire (≈ 245 ko par année), environ
  2,5 fois plus en JSON texte (estimation). Recommandation : un fichier par année, chargé à la demande ; seule l'année
  de T0 par défaut est chargée au démarrage (ENF-03).
- Saut à une date (EF-07) : date valide si `1976-01-01 00:00 TDB ≤ t ≤ 2076-12-31 00:00 TDB` ; voir
  [modele-dynamique.md](modele-dynamique.md#snapshots-et-reprise).

## Extraction Horizons

Requête par corps (API https://ssd.jpl.nasa.gov/api/horizons.api, testée le 2026-10-11) :

| Paramètre | Valeur |
|---|---|
| `COMMAND` | `'10'`, `'199'`, `'299'`, `'399'`, `'301'`, `'4'`, `'5'`, `'6'`, `'7'`, `'8'`, `'9'`, `'1;'` (Cérès), `'2;'` (Pallas), `'4;'` (Vesta) |
| `EPHEM_TYPE` | `'VECTORS'` |
| `CENTER` | `'500@0'` (barycentre du système solaire) |
| `REF_SYSTEM` / `REF_PLANE` | `'ICRF'` / `'FRAME'` (axes ICRF, pas l'écliptique) |
| `VEC_TABLE` | `'2'` (position + vitesse) |
| `VEC_CORR` | `'NONE'` (états géométriques, sans temps de lumière ni aberration) |
| `OUT_UNITS` | `'KM-S'` (convertir en m et m s⁻¹ par × 1000, une seule multiplication, exacte à l'arrondi près) |
| `TIME_TYPE` | `'TDB'` |
| `CSV_FORMAT` | `'YES'` ; époques par `TLIST` en JD TDB, ou `START_TIME`/`STOP_TIME`/`STEP_SIZE='1 d'` |

À stocker dans chaque fichier (ADR-0004, EF-01) : URL et paramètres de la requête, date d'extraction, **source déclarée
par Horizons pour chaque corps** (le 2026-10-11 : `DE441` pour le Soleil, les planètes et la Lune ; `JPL#48` Cérès,
`JPL#74` Pallas, `JPL#36` Vesta), époque TDB, repère, unités. Les fixtures de test vont dans `tests/fixtures/horizons/`
avec ces paramètres en en-tête ; elles ne sont **jamais** régénérées à partir du simulateur.

**Étendue de la requête (mesuré le 2026-10-28, lot P2)** : pour les petits corps (`JPL#…` : Cérès, Pallas, Vesta, masses-tests),
Horizons calcule l'état à partir de la requête : deux requêtes d'étendues différentes diffèrent de 45 à 295 m (Cérès,
Pallas, Vesta, 2026 et 2076) ; les corps DE441 sont identiques au bit près. Règle : **une seule requête par corps pour toute
la plage** (`START_TIME=JD 2442778.5`, `STOP_TIME=JD 2479668.5`, `STEP_SIZE='1 d'`), jamais de raccords entre périodes.

**Mécanisme (astrophysicist, 2026-10-28)** : le manuel Horizons (https://ssd.jpl.nasa.gov/horizons/manual.html) indique que
l'intégrateur d'un petit corps « starts at the epoch of the osculating elements », intègre jusqu'au **début** de la table
demandée, puis peut repartir dans l'autre sens pour produire la table. Les dates sont triées en ordre croissant (un `TLIST`
décroissant est réordonné) et un `START_TIME` postérieur à `STOP_TIME` est refusé. Le chemin d'intégration d'une date `t`
vaut donc `|E_sol − t_début| + (t − t_début)` (`E_sol` : époque de la solution, en en-tête : Vesta 2020-01-01, Apophis
2021-01-01, 2P 2024-06-01, 1P 1968-01-20). Une requête qui commence à 1976 fait un aller-retour `E_sol → 1976 → t` :
l'écart avec la requête directe `E_sol → t` est l'erreur d'intégration de cet aller-retour, pas une différence de modèle.
Mesures (requêtes directes d'une date contre les données P2) : Vesta 121 m (2029), 295 m (2076) ; 15 Eunomia 192 m (2076) ;
65803 Didymos 90 m (2026), 218 m (2076) ; 2P 1,95 km (2076) ; 1P 0 m (époque antérieure à 1976, chemin monotone). Toute
requête dont la première date est postérieure à `E_sol` donne **au bit près** l'état de la requête directe (Apophis :
`TLIST` 2028 + 2029 contre 2029 seul, identiques).

Conséquences :

- **Cérès, Pallas, Vesta (corps massifs)** : la règle d'une requête unique est **acceptée**. Elle donne une grille
  cohérente (une seule trajectoire intégrée), au prix d'un biais ≤ 0,3 km contre une requête directe, soit 10 % de
  `TOL-05` à + 1 an (3 km) et < 1 % au-delà ; aucune rencontre proche n'amplifie ce biais pour ces trois corps. **Le banc
  ENF-06 prend ses références Horizons avec la même recette** (requête unique commençant le 1976-01-01) ou ajoute 0,3 km
  au seuil `TOL-05` de la colonne + 1 an ; sinon un écart de référence de 0,3 km est attribué à tort à l'intégrateur.
- **Masses-tests** : la règle d'une requête unique **ne suffit pas** : une rencontre proche traversée **en avant après
  l'aller-retour** amplifie le biais. Apophis (grille annuelle P2 commençant en 1976) : 0,52 km le 2028-07-02, puis
  222 km le 2029-07-02, 2 972 km le 2030-07-02, 50 046 km le 2076-07-02 contre Horizons direct ; les jours de fenêtre
  (autre requête, `TLIST` commençant en 1990) sont à 40–60 m du direct, donc incohérents de ~222 km avec `E_2029`. Règle
  d'extraction : [masses-tests-donnees.md § 3.6](masses-tests-donnees.md#36-chemin-dintégration-horizons-mesuré-le-2026-10-28).

**Écart avec le cadrage** : EF-01 mentionne « DE440 » ; Horizons sert aujourd'hui DE441. Les constantes (GM, au, c)
des deux éphémérides sont identiques et les planètes concordent à < 1 m sur la plage ; le champ source du JSON doit
porter ce qu'Horizons déclare (DE441), les GM restent ceux de l'en-tête (identiques).

## Banc de précision contre Horizons (ENF-06)

| Élément | Valeur |
|---|---|
| Modèle | Newton + 1PN du Soleil, 14 corps R1, IAS15 ε = 10⁻⁹ (critère PRS23) |
| Époques T0 | 1976-01-01, 2026-01-01, 2076-01-01 00:00 TDB |
| Comparaisons | T0 + 1, + 10, + 100 années juliennes (365,25 j) |
| Mesure | `|r_sim − r_Horizons|` par corps, barycentrique, en km |
| Référence | Vecteurs Horizons aux mêmes époques (mêmes paramètres que l'extraction) |
| Seuils | `TOL-01` à `TOL-06` (provisoires) |
| CI | T0 = 2026-01-01, + 1 an seulement (coût) ; le banc complet tourne avant chaque release |

### Cellules exigées et lecture des horizons (amendement du 2026-11-13, **accepté par l'owner le 2026-11-13, D70**)

Proposé par l'astrophysicist à la relecture du lot Q4. Il change la couverture de CA-21 (ENF-06) : tant que l'owner ne
l'a pas accepté, le tableau ci-dessus fait foi et les cellules hors plage restent « non mesurées ».

1. **Cellules exigées.** Une cellule (T0, horizon h) est exigée si et seulement si `T0 + h ≤ 2076-12-31 00:00 TDB`, fin
   de la plage de simulation du produit (D42, EF-07, [README](README.md)) : le produit ne présente jamais d'état
   au-delà, donc un écart à `T0 + h` hors plage ne mesure aucune précision du produit. T0 du banc : 1976-01-01,
   **1976-07-01** (second tirage de phase initiale, ajouté), 2026-01-01, 2076-01-01. Cellules exigées : + 1 an aux quatre
   T0 ; + 10 ans à 1976-01-01, 1976-07-01 et 2026-01-01 ; + 100 ans à 1976-01-01 et 1976-07-01. La colonne « + 100 ans »
   de `TOL-01` à `TOL-06` se lit « départ en 1976 », seul cas où le produit avance de 100 ans.
2. **Horizon hors nœud.** La référence est la grille quotidienne de `data/ephemeris` (00:00 TDB). Un horizon non entier
   en jours (+ 1 an = 365,25 j ; + 10 ans = 3 652,5 j) est mesuré aux deux nœuds qui l'encadrent, le pire est retenu ;
   si un seul nœud est dans la plage (2076-01-01 + 1 an), ce nœud seul. + 100 ans = 36 525 j est un nœud. Écart entre
   les deux nœuds mesuré au lot Q4 : ≤ 3,3 % de l'écart sur les cellules à seuil (sans effet sur un verdict).
3. **Cellules exclues** (2026 + 100 ans, 2076 + 10 et + 100 ans) : information seulement. Pour mémoire, le maximum de la
   colonne + 100 ans du banc préliminaire ci-dessous provient, d'après les valeurs, du départ 2026-01-01 (Lune
   1 640 km, contre 1 518 km mesurés par Pandora depuis 1976-01-01 ; détail par T0 non archivé, **déduit**), et CA-24
   relie Pandora à cet oracle à ≤ 5 m depuis ce départ.
4. Pour couvrir quand même ces cellules (si l'owner le préfère) : fixture de test par `TLIST`, 5 époques (JD TDB
   2479669,5 ; 2482955,5 ; 2482956,5 ; 2497566,5 ; 2515828,5), 14 requêtes, 70 états, ~10 ko, sur le modèle de
   `tools/data/make_fixture.py` ; jamais dans `data/ephemeris` (plage du produit inchangée). Petits corps : première
   date postérieure à `E_sol`, donc état de la requête directe ; biais du départ (grille 1976) ≤ 0,3 km, déjà accepté.

### Résultats du banc préliminaire (2026-10-11)

Obtenus avec l'oracle REBOUND 5.2.2 (IAS15, ε = 10⁻⁹, PRS23), GM de DE440, terme 1PN ci-dessus ajouté en Python, états
Horizons du 2026-10-11. Écart de position max sur les deux T0 testés (1976-01-01 et 2026-01-01), en km :

| Corps | + 1 an | + 10 ans | + 100 ans | Newton seul, + 10 ans (pour comparaison, T0 2026) |
|---|---|---|---|---|
| Soleil | 0,04 | 0,73 | 24 | 0,76 |
| Mercure | 0,18 | 1,6 | 27 | 1 830 |
| Vénus | 0,05 | 0,84 | 25 | 872 |
| Terre | 0,23 | 2,6 | 42 | 607 |
| Lune | 19 | 173 | 1 640 | 763 |
| Mars (B) | 0,15 | 1,8 | 22 | 374 |
| Jupiter (B) | 0,12 | 11 | 105 | 48 |
| Saturne (B) | 0,01 | 1,5 | 31 | 14 |
| Uranus (B) | 0,03 | 3,0 | 117 | 4,3 |
| Neptune (B) | 0,07 | 7,4 | 877 | 7,8 |
| Pluton (B) | 0,13 | 14 | 942 | 14 |
| Cérès | 0,70 | 13 | 2 000 | 118 |
| Pallas | 0,03 | 2,2 | 1 440 | 56 |
| Vesta | 0,08 | 18 | 227 | 239 |

Lecture :

- La correction 1PN réduit l'écart des planètes telluriques d'un facteur ~10² à 10³. La cible indicative d'ENF-06
  (< 1000 km pour les planètes sur ± 10 ans) est atteinte avec une large marge (max 14 km).
- L'erreur d'intégration (variation de ε de 10⁻⁷ à 10⁻¹¹) est ~1 m sur 100 ans : les écarts ci-dessus sont des
  **erreurs de modèle**. Causes identifiées : Lune — pas de J2 terrestre ni de marées (DE440 les modélise) ;
  Neptune, Pluton, Cérès, Pallas — astéroïdes et objets transneptuniens absents ; Soleil — dérive du barycentre des
  14 corps (~53 km/siècle, [README](README.md#repère)).
- L'implémentation Rust (`pandora-sim`) doit reproduire REBOUND à `TOL-20` près ; les seuils `TOL-01` à `TOL-06` en découlent
  (valeurs mesurées × ~3, arrondies).

## E1.2 : lunes et sous-systèmes

Modèles : [lunes-et-aplatissement.md](lunes-et-aplatissement.md), [ombres-eclipses.md](ombres-eclipses.md). Seuils : `TOL-60` à
`TOL-79`.

### Extraction Horizons des sous-systèmes

Mêmes paramètres que le [§ Extraction Horizons](#extraction-horizons) (`EPHEM_TYPE='VECTORS'`, `REF_SYSTEM='ICRF'`,
`REF_PLANE='FRAME'`, `VEC_TABLE='2'`, `VEC_CORR='NONE'`, `OUT_UNITS='KM-S'`, `TIME_TYPE='TDB'`, `CSV_FORMAT='YES'`), une requête
par corps pour toute la plage (`START_TIME=JD 2442778.5`, `STOP_TIME=JD 2479668.5`, `STEP_SIZE='1 d'`) ; seuls `COMMAND` et
`CENTER` changent :

| Système | `CENTER` | `COMMAND` (membres) | `COMMAND` (repliées, pour la planète effective) | Source déclarée attendue (2026-11-23) |
|---|---|---|---|---|
| Barycentres | `'500@0'` | `'5'`, `'6'`, `'7'`, `'8'`, `'9'` (inchangé, DE441) | — | `DE441` |
| Jupiter | `'500@5'` | `'599'`, `'501'`, `'502'`, `'503'`, `'504'` | `'505'`, `'514'`, `'515'`, `'516'` | `jup365_merged` |
| Saturne | `'500@6'` | `'699'`, `'606'` | `'601'` à `'605'`, `'612'` | `sat441l` |
| Uranus | `'500@7'` | `'799'`, `'705'` (D112), `'701'` à `'704'` | `'715'` | `ura184_merged` |
| Neptune | `'500@8'` | `'899'`, `'801'` | `'803'` à `'808'` | `nep098_merged` |
| Pluton | `'500@9'` | `'999'`, `'901'` | — | `plu060_merged` |
| Mars | — (aucune requête de sous-système) | aucun : état de 499 = état DE441 de `4` (`w_P' = 0`, Phobos et Déimos repliés, [lunes § 4.1](lunes-et-aplatissement.md#41-construction-par-système-s-à-chaque-époque-de-la-grille)) ; contrôle seulement : `'499'` depuis `'500@0'`, écart < 1 m et < 10⁻⁴ m s⁻¹ (reflet de Phobos) | — | DE441 (`4`) |

- Couverture vérifiée le 2026-11-23 aux deux bornes (JD 2442778,5 et 2479668,5) pour 901, 801, 703, 715, 606, 504, 808, 499.
- **Interdit** : prendre l'état d'une planète ou d'une lune en `'500@0'` (`799@0`, `899@0` viennent de DE442 : 1 141 à 2 346 km
  et 336 à 540 km d'écart au barycentre DE441 entre 2026 et 2036, [lunes § 4.1](lunes-et-aplatissement.md#41-construction-par-système-s-à-chaque-époque-de-la-grille)).
- Stockage dans les fichiers par année : barycentres (inchangés), puis par système la planète effective et les membres (`ρ_k`
  déjà centrés, § 4.1 du modèle) ; les repliées ne sont pas stockées : leur GM entre dans `μ_P'`, leur état dans `w_P'` à chaque
  époque, et leurs `a_f`, `ΔJ_n` sont des **constantes figées sur les états du 2026-01-01** (décision de l'orchestrateur, revue CA-99 ;
  valeurs et contrôle du build : [constantes.md](constantes.md#lunes-repliées--a_f-et-δj_n-figés-états-du-2026-01-01)), quel que soit le T0. Taille ajoutée : 17 corps (5 planètes, 12 lunes) × 6 f64 par jour, ~0,30 Mo par an
  en binaire (calcul).
- En-tête des fichiers et des fixtures : requête, date d'extraction, source déclarée **par corps et par centre**, liste des
  repliées et GM utilisés (ADR-0004, EF-01, ENF-12).
- Mars : GM `GM4` (DE440) à l'état DE441 du barycentre `4`, sans vecteur `w` (EF-02, m1 ; revue du lot 1d, commit `4a006af`). Provenance
  `Real`, source DE441 : l'état est celui de `4` bit à bit (`TOL-31`), aucune construction.

### Bancs des lunes (ENF-06 (1) et (2), CA-101 à CA-103)

| Élément | Valeur |
|---|---|
| Modèle | Scène E1.2 : global (Newton + 1PN du Soleil + J2 terrestre ; point B de chaque système au GM système de DE440, [lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b)), sous-systèmes ([lunes § 3](lunes-et-aplatissement.md#3-repère-et-équations-du-mouvement-dun-sous-système)), IAS15 ε = 10⁻⁹ |
| T0 | 2026-01-01 et 1976-01-01 (cellules + 1 et + 10 ans) ; conditions initiales (`TOL-60`, `TOL-61`) aussi à 2076-12-30 (CA-101) |
| Mesures | Barycentres : `TOL-01` à `TOL-06`, inchangés. Planètes : décalage `ρ_P'` contre `w_P` (`500@b`), `TOL-62`. Lunes : `|(ρ_m − ρ_P')_sim − (w_m − w_P)_Horizons|`, `TOL-63` ; Lune : géocentrique, `TOL-74` |
| Lecture des horizons | Comme D70 (deux nœuds de la grille qui encadrent + 1 et + 10 ans, le pire retenu) |
| Rapport | Une ligne par corps et par cellule, avec la valeur d'oracle de [tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12) en regard |
| T0 opposable (`TOL-63`, 2026-12-18) | Les seuils d'alerte de `TOL-63` sont calés sur l'oracle à T0 2026-01-01 et ne sont opposables qu'à ce T0. Aux autres T0 (1976-01-01, 1976-07-01, 2076-01-01), l'écart est rapporté en regard de l'alerte, à titre d'information. La colonne « exigence » (D103) est opposable à tout T0 ; `TOL-74` (Lune) a un oracle à 1976 et s'applique aux deux T0. Un seuil d'alerte à un autre T0 demande un oracle à ce T0 |
| Résultat du banc 4b, global (2026-12-19, après le correctif `bdfc2fb` du GM des points B ; `measurements/4b/cell-*-optA.txt` contre `cell-*.txt`) | Soleil (`TOL-06`) à + 10 ans : **0,390 km** (T0 1976-01-01, était 3,037, FAIL), 0,314 (1976-07-01, était 2,796), 0,731 (2026-01-01, était 1,990) ; à + 100 ans : 10,39 et 11,25 km (étaient 28,91 et 27,18). Aucune ligne au-delà de son seuil. Hors Terre et Lune, les 180 lignes communes avec la Q4 d'E1.1 (`measurements/4a/q4-ignored-sim.log`) sont reproduites à 0,27 m près. Les hausses sous seuil (Mars à + 100 ans 21,79 km, Mercure à + 10 ans 1,97 km depuis 1976-07-01, barycentre d'Uranus 2,97 km et de Jupiter 10,66 km à + 10 ans depuis 2026, Pallas 2,19 km) sont les valeurs d'E1.1 : le mode commun de l'ancien point B trop léger en compensait une partie. Analyse : [lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b), « Résultat » |
| Référence à un bloc (tests de régression) | Une référence intégrée sans point B ajoute `δ_B` au GM de la planète ([lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b), règle 8) |

### Événements de contrôle D103 (CA-104)

Liste et T0 : [ombres-eclipses.md § 5](ombres-eclipses.md#5-événements-de-contrôle-d103-ef-04-2-ca-104). Méthode : un seul module de
détection, appliqué à deux trajectoires : (1) Pandora depuis T0 ; (2) Horizons, vecteurs `500@b` et barycentres DE441, pas de
1 min autour de chaque événement (fixture `tests/fixtures/horizons/`, ~30 h de données par événement), interpolés de la même
façon. Racine par bissection sur la fonction géométrique (distance de l'axe de l'ombre au limbe), à 0,1 s. Les deux premiers transits
d'ombre de Callisto de paramètre d'impact ≤ 0,95 tombent en 2037 (2037-05-27 et 2037-06-12/13, [ombres § 5.1](ombres-eclipses.md#51-transits-galiléens--instants-attendus-et-saison-de-callisto-revue-ca-99-2026-11-25)) :
l'intégration depuis T0 = 2026-01-01 va jusqu'au 2037-06-14 (T0 + 11,45 ans). Temps de lumière du
§ 2 d'ombres-eclipses.md dans les deux cas. Seuils `TOL-64`, `TOL-65`. Contrôle de l'algorithme : éclipses de 2026 contre NASA,
`TOL-75`.

### Banc B0-3 (sous-systèmes contre bloc, CA-92)

Même scène, même état initial, deux schémas : sous-systèmes et un seul bloc (toutes les lunes dans le global, mêmes forces
supplémentaires appliquées aux couples planète–lune). Écarts à + 1 et + 10 ans : barycentres, lunes planétocentriques, autres
corps (`TOL-66`). Oracle : Jupiter 0,042 / 3,6 km, Saturne 0,55 km à 10 ans (barycentres).

### Dissolution (CA-95, CA-106)

Cas : Callisto portée à 1,02 `v_esc` (non liée) ; corps massif créé à 0,2 `R_H` de Jupiter (intrusion). À `t_d` : `TOL-69` ; puis
comparaison bit à bit à une intégration d'un bloc démarrée de l'état exporté à `t_d` (`TOL-68` (a)) ; hachages 1, 2, 3, 6 fils ; contre
la référence indépendante B0-3 (`BlockIntegrator`), Io lancée à 2 × sa vitesse relative, écarts à + 1 / + 30 / + 100 / + 365 j (`TOL-68` (b)).

### Ombres (CA-120 à CA-122)

Points d'essai de `TOL-70` : géométrie Soleil–Lune–Terre synthétique, récepteur placé (1) hors de toute ombre ; (2) sur l'axe dans
l'ombre ; (3), (4) à 25 % et 75 % de la pénombre ; (5) éclipse annulaire centrale (occultant de rayon apparent 0,9 R☉), puis les
mêmes points avec Saturne (ellipsoïde) comme occultant, axe incliné de 30°. Temps de lumière (`TOL-71`) : Soleil et Galiléennes vus
de la surface de Jupiter, puis les 650 paires de la scène à 26 corps, contre la solution itérée à convergence (40 applications) ;
contrôle négatif sans retard, décalages attendus dépendant de la phase ([ombres § 2](ombres-eclipses.md#2-temps-de-lumière-ef-04b-3)).

Lot 2b d'E1.2 (Saturne aplatie, ombres Saturne–anneaux ; `measurements/e12-2b/README.md`, revue astrophysicist du 2026-12-03) :

| Contrôle | Configuration | Mesuré | Seuil | Résultat |
|---|---|---|---|---|
| Rayons du disque de Saturne (CA-112) | capture 1 280², pôle vertical et horizontal | 603 / 544 px contre 603,35 / 544,25 | `TOL-78` (c) ±1 px | PASS ; `a`, `c` exacts depuis `c755c7e` |
| `F` derrière l'ellipsoïde, CPU contre quadrature | 7 pénombres, 4 annulaires, 6 bornes | 3,0 × 10⁻⁵ ; 9,2 × 10⁻⁶ ; exact | `TOL-70` (a) | PASS |
| `F`, GPU contre CPU, 5 points | CA-120 | 1,5 × 10⁻⁵ | `TOL-70` (b) 10⁻⁴ | PASS |
| `F`, GPU contre CPU, balayage | 55 pénombres (3 élévations, 4 distances, 5 `F`) | 9,94 × 10⁻⁵ | `TOL-70` (b) 10⁻⁴ | PASS (domaine ≤ 9,5 au) |
| Transmission | 30 couples τ, μ₀ | GPU 7,2 × 10⁻⁷ | `TOL-77` (a) 10⁻³ | PASS |
| Rayon d'intersection | 72 rayons | 76 m | `TOL-77` (b) 1 km | PASS |
| Classification ombre de Saturne | 4 798 points hors bande de 10 km | 0 différence | `TOL-77` (c) | PASS |
| Ombre des anneaux sur le globe, GPU contre CPU | 55 points, bande de test ; bande livrée | 4,6 × 10⁻⁵ ; 3,7 × 10⁻⁶ | `TOL-77` (d) 10⁻⁴ | PASS |
| Ombre des anneaux sur le globe, bout en bout, bande de 10 km (CA-121) | 2 464 pixels, enveloppe du modèle CPU à 50 m (`2e4b953`) | 0 dépassement (l'écart point à point de 5,8 × 10⁻² venait de la base du tournesol qui tournait de 90° entre repère vue et repère monde, corrigée par `70d6464`) | `TOL-77` (enveloppe ± 10⁻⁴) | PASS |
| 48 rayons contre quadrature 2 048² | bande livrée, méridien subsolaire, 111 points | 7,7 × 10⁻³ dans la bande (10) ; 1,05 × 10⁻³ hors bande (101) | `TOL-77` (e) 6 × 10⁻² ; 2,5 × 10⁻³ | PASS |
| Latitude de texture planétocentrique | repère à 44,91° | rangée 211 contre 211,1 (230 en latitude réduite) | [constantes, Formes et rayons](constantes.md#formes-et-rayons) | PASS |

### Orientation des corps (CA-128, D136)

Protocole : [orientation-corps.md § 8](orientation-corps.md#8-validation-contre-horizons). Rejouer la référence :
`python -I tools/physics-lab/orientation_vs_horizons.py` (réseau nécessaire au premier passage).

| Contrôle | Configuration | Mesuré (script, 2026-12-15) | Seuil | Résultat |
|---|---|---|---|---|
| Axe et point sous l'observateur, modèle contre Horizons | 21 corps `IAU_*`, 4 dates | axe ≤ 0,00001° ; longitude ≤ 0,0024° ; latitude < 0,00001° | `TOL-80` (a) | PASS |
| Idem, Lune contre `MOON_ME` | 4 dates | 0,0027° ; 0,0020° ; 0,0015° | `TOL-80` (a) 0,01° | PASS |
| Idem, Terre contre `ITRF93` | 4 dates | 0,0025° ; 0,2018° (0,0855° en 2026) ; 0,0023° | `TOL-80` (a) | PASS |
| Produit Pandora, 12 cas contre Horizons (`World::publish`, `e12_3g_orientation`) | lot 3g, 2026-12-16 | Terre : axe ≤ 0,0025°, longitude ≤ 0,0855° ; Lune : axe 0,0004°, longitude 0,0020° ; 9 autres : axe ≤ 5 × 10⁻⁶°, longitude ≤ 0,0024° | `TOL-80` (a) | PASS |
| Produit contre le modèle de référence, 12 cas | lot 3g | ≤ 7 × 10⁻⁶° | `TOL-80` (b) 3 × 10⁻⁵° | PASS |
| Axe dessiné contre pôle du zonal | 26 corps, 3 dates | ≤ 10⁻¹² rad | `TOL-80` (c) | PASS |
| Contrôle négatif (orientation identité) | 12 cas | 12 échecs, axe ≥ 85,8° | `TOL-80` (d) | PASS |

### Contact sur l'ellipsoïde et tir visé sur une lune (CA-107, CA-113, lot 1f)

| Contrôle | Configuration | Mesuré | Seuil | Résultat |
|---|---|---|---|---|
| Distance point–ellipsoïde | 40 points (Saturne, Jupiter ; dedans, dehors, axe, équateur, centre), référence `decimal` 60 chiffres sur le multiplicateur de Lagrange, recoupée par minimisation sur l'angle (`tools/physics-lab/e12_1f_ellipsoid_bruteforce.py`) | 1,9 × 10⁻⁸ m | `TOL-78` (b) `10⁻⁶ m` | PASS |
| Distance point–ellipsoïde, passe 2 | 70 points, dont 30 intérieurs près du plan équatorial (`|z|` de 10⁻¹² à 0,1 m) | 1,86 × 10⁻⁸ m | `TOL-78` (b) | PASS |
| Contact au pôle de Saturne | météore 1 mm, 60 km/s, `b` = 0 | `|F − 1|` 3,25 × 10⁻¹⁰ ; `t_c − t_i` 0,906 s | `TOL-78` (a) `10⁻⁹` ; `TOL-24` 10 s | PASS |
| Contact à l'équateur de Saturne | idem | 1,37 × 10⁻¹⁰ ; 1,004 s | idem | PASS |
| Tir visé, Titan | 20 tirs, 10 j à 1 an, 1,5 à 12 `v_lib` | 20 confirmés, 0 manqué, pire 0,853 s | `TOL-24` ; ≥ 10 confirmés | PASS |
| Tir visé, Io | 20 tirs, 10 à 60 j, 1,5 à 20 `v_lib` | 20 confirmés, 0 refusé, pire 0,316 s | `TOL-24` | PASS |
| Tir visé, Io sur un an | 20 tirs (`#[ignore]`, joué une fois, passe 2) | 20 confirmés sur 20, pire 0,500 s | `TOL-24` | PASS (condition levée) |
| Astéroïde massif visé, pôle de Saturne | `e12_1f_massive_ellipsoid.rs` : 2 × 10¹⁶ kg, rayon 1 mm, `frame: aimed` ; le système se dissout à l'intrusion, contact massif–massif sur l'ellipsoïde | `t_c − t_i` 0,905984 s ; `|F − 1|` 1,5 × 10⁻¹¹ (passe 3) ; **3,49 × 10⁻¹⁰** après le limiteur au rayon équatorial (`8db41cc`, passe 5, rejoué le 2026-12-03 sur `283e312`) | `TOL-24` ; `TOL-78` (a) | PASS (refus du tir massif levé) |
| Idem, équateur | idem | 1,004377 s ; 4,0 × 10⁻¹⁰ (passe 3) ; **1,88 × 10⁻¹⁰** (passe 5) | idem | PASS |
| Titan tombant sur Saturne (contact interne) | 3 km/s vers Saturne à `t_e` = T0 + 5 j ; contact sur l'ellipsoïde ; écart de surface lu un ulp avant `t_c` | 1,10 × 10⁻³ m | `10⁻⁹ R_Titan` = 2,57 × 10⁻³ m (`TOL-78` (a)) | PASS |
| Idem, instant contre oracle indépendant | `tools/physics-lab/e12_1f_ca113_oracle.py` (ci-dessous) : `t_ref − t_e` = 162 963,16823019 s ± 10⁻⁸ s ; monde 162 963,16823030 s | `|t_c − t_ref|` = 1,05 × 10⁻⁷ s | `TOL-24` 10 s | PASS |
| Idem, fusion | GM, position et vitesse du corps fusionné contre le barycentre du couple un ulp avant `t_c` | `ΔGM` = 0 ; 1,2 mm ; 7,7 × 10⁻¹² m/s | `10⁻⁹` relatif ; 1 m ; 10⁻⁴ m/s (test) | PASS |
| Io contre Europe (sphères) | Io posée à 10 000 km d'Europe, 2 km/s vers elle | écart à `R_Io + R_Europe` −1,9 × 10⁻³ m | arrêt `STANDARD` 10⁻⁹ (R_Io + R_Europe) = 3,4 × 10⁻³ m | PASS |
| Roche, masse-test sous Io | météore poussé sous `a_fluide` d'Io | `d − a_fluide` = −0,0045 m | `TOL-37` 1 m | PASS |
| Roche, Titan sous Saturne | périapse 85 000 km, sans contact prévu (R-3) | −0,075 m ; un avertissement | `TOL-37` 1 m | PASS |
| Contact interne avant un contact massif en attente (passe 4, m-A) | `e12_1f_pending_cover.rs` : chute de Titan de CA-113 ; astéroïde de 2 × 10¹⁶ kg (rayon 10 km, 20 km/s) visé sur la Terre à `t_ref` + 20 s et + 50 s | Titan : `t_c − t_ref` = 1,19 × 10⁻⁷ s (1 ulp de `t`) aux deux décalages ; Terre : `t − t_ref − décalage` = 0,319 s (= `Δt₀` 0,3190 s) ; Titan avant la Terre | `TOL-24` 10 s (les deux impacts) | PASS (avant le correctif, sur `d21a085` : Titan à + 20,319 et + 50,319 s, FAIL) |
| Idem, déterminisme et rejeu | décalage 50 s ; 1, 2 et 6 fils ; retours à T0 + 4 j, `t_e` + 1 s, un ulp avant et à chaque impact, 600 s après celui de la Terre ; annulation de l'événement de Titan | même hachage et mêmes instants au bit près ; après annulation, monde identique à celui sans la chute (un seul impact) | identité | PASS |
| Rechargement, masse-test dans la couronne de Jupiter (passe 4) | `e12_1f_reload_corona.rs` : météore de 10⁶ kg à 2 × 10⁷ m d'Io (côté extérieur), vitesse d'Io, `t_e` = T0 + 5 j ; sauvegarde à `t_e` + 5 × 10³ s, + 0,5 j et + 1,5 j, rechargement à 1 et 6 fils, suite jusqu'à `t_e` + 2 j | même hachage que le monde jamais rechargé ; état du météore identique au bit près | identité | PASS (défaut préexistant à `437981a`, corrigé par `bfe1dc5`) |
| Rechargement, Roche masse-test sous Io | `e12_1f_roche_members.rs`, rechargement réactivé | même hachage, un avertissement | identité | PASS |
| Roche d'une lune franchie pendant la couverture (passe 5, M1, `fd03970`) | `e12_1f_roche_cover.rs` : Titan à 3 km/s à T0 + 5 j, périastre 8,5 × 10⁷ m (sous `a_fluide`, sans contact) ; astéroïde de 2 × 10¹⁶ kg visé sur la Terre à `t_w` + 400, 800, 1 600 et 3 200 s (`t_w` : franchissement du monde sans astéroïde) | un avertissement `(Saturne, Titan)` par décalage, écart à `t_w` 0 (mêmes bits) | un avertissement ; test 1 s | PASS |
| Roche dans le pas coupé au contact en attente (passe 5, M1b, `283e312`) | idem, décalages 2, 5, 100, 200, 300 et 340 s | un avertissement par décalage ; écarts + 1,5 ; − 6,9 ; − 1,5 ; − 4,5 ; − 3,7 ; − 3,8 µs (≈ 0,07 m sur `d` au pire, vitesse radiale ≈ 10,4 km/s) | `TOL-37` 1 m sur `d` (≈ 96 µs) ; test 1 s | PASS (avant le correctif : aucun avertissement, FAIL) |
| Idem, déterminisme et rejeu | décalages 400 s (M1) et pas coupé (M1b) ; 1, 2 et 6 fils ; retours à T0 + 4 j, `t_e` + 1 s, un ulp avant et à l'avertissement, à l'impact | même hachage et même instant au bit près | identité | PASS |
| R-2 (b) sur un membre (passe 5, M2, `fb852f4`) | `e12_1f_member_edit_roche.rs` : météore de 10⁶ kg, 10 m, à 1,4 `a_fluide` d'Io ; GM d'Io × 8 à `t_e` | `a_fluide` 10 977 577 → 21 955 154 m ; `d` = 15 375 376 m ; une entrée `(Io, météore)` à `t_e` exactement | une entrée à `t_e` | PASS (avant le correctif : aucune entrée, FAIL) |
| Idem, entrée d'un autre membre gardée | GM d'Europe × 8 puis d'Io × 8 au même `t_e` | `a_fluide` d'Europe 17 849 624 m, `d` = 12 501 100 m ; l'entrée `(Europe, météore)` de `t_e` reste | une entrée, `≤ 10⁻³ s` de `t_e` | PASS |
| Idem, déterminisme et rejeu | 1, 2 et 6 fils ; retours avant, à et après `t_e` ; annulation de l'édition | même hachage, même instant au bit près ; aucune entrée après annulation | identité | PASS |

Contrôle de cohérence : le pire `|t_c − t_i|` de chaque série est l'écart de départ `Δt₀` du pire tir du générateur, à 2 × 10⁻³ s
près ([modele-dynamique.md](modele-dynamique.md#tir-visé-sur-une-planète-aplatie-ou-sur-une-lune-lot-1f-de12-2026-12-02)).

**Oracle de la chute de Titan** (CA-113, `TOL-24` probant). Le contrôle du test (`e12_1f_ca113_members.rs`) cherche la racine de
la distance signée sur la sortie dense du monde : il ne mesure que la recherche de racine. L'oracle la remplace par une référence
indépendante :

1. état exact à `t_e` (Saturne, Titan après l'événement, 24 autres corps, constantes du système, pôle) imprimé en hexadécimal par
   `crates/world/tests/e12_1f_ca113_oracle_extract.rs` (`#[ignore]`), copié dans `tools/physics-lab/e12_1f_ca113_state.txt` ;
2. intégration RK4 à pas fixe (Python, bibliothèque standard ; 8, 4, 2 et 1 s) de `r = Titan − Saturne`, modèle de
   `SubsystemIntegrator` réécrit : Newton `μ_P' + μ_T`, zonal J2 + ΔJ2, J4 + ΔJ4 depuis le potentiel (amplitude `μ_P`, pôle IAU du
   système), réaction `1 + μ_T/μ_P'`, 1PN de la planète, marée différentielle des 13 corps du global (barycentres des systèmes,
   Taylor d'ordre 2 en temps, erreur relative ≤ 2 × 10⁻¹⁰ sur la marée) ;
3. racine de `d_signée − R_Titan` par bissection sur un pas RK4 recoupé, distance par minimisation directe sur l'angle de l'ellipse.

Résultat : dispersion des quatre pas 9 × 10⁻⁹ s (l'arrondi domine la troncature) ; écart de trajectoire au monde ≤ 0,8 mm sur toute
la chute ; `|t_c − t_ref|` = 1,05 × 10⁻⁷ s, sous un ulp de `t` (1,19 × 10⁻⁷ s à 8,2 × 10⁸ s). Écarts de modèle chiffrés (effet sur
`t_c`, avec moins sans) : marée − 0,058 s ; 1PN + 0,0002 s ; J4 + ΔJ4 − 1,44 s ; ΔJ2 + ΔJ4 − 1,50 s. Les `ΔJ_n` des repliées, hors
de leur domaine (`r < a_f`) pendant la chute, avancent le contact de 1,43 s par rapport à des anneaux physiques : erreur de modèle
du monde, sous `TOL-24`, consignée ([lunes § 3.5](lunes-et-aplatissement.md#35-lunes-repliées--j_n-équivalents-membres-seulement)).

**Couverture naturelle avant la coupe** (m-A ; règle et limite résiduelle :
[modele-dynamique.md](modele-dynamique.md#limiteur-de-rencontre-dun-sous-système-lot-1f-de12)). Les décalages de 20 et 50 s placent
l'impact de la Terre dans le dernier pas du sous-système de Saturne ; à 100 et 500 s, ce pas finit avant et le défaut n'apparaît
pas (selon le test, non rejoué ici). Le contrôle de la Terre compare à l'instant visé, pas à un oracle : il vérifie que la couverture ne déplace pas le contact
massif. Mesures relevées le 2026-12-02 sur `bfe1dc5` (construction `--release`).

**Rechargement avec une masse-test dans la couronne** (`bfe1dc5`). Après restauration, la masse-test est un événement à rejouer.
La région, sans masse-test dans l'état commun, ne produisait les sous-systèmes que jusqu'à la cible, alors que le rejeu propage la
masse-test jusqu'à la fin du bloc : il lisait l'anneau annexe au-delà de sa fin. La couverture du bloc est désormais requise dès
qu'un événement attend son rejeu. Défaut de couverture, sans effet sur le modèle physique.

**Date d'une entrée de Roche sur le pas coupé** (passe 5). Le pas naturel qui dépasse le contact en attente n'est pas refait : la
résolution recoupe à `t_c`, et l'entrée est datée sur ce polynôme coupé. Pire écart mesuré 6,9 µs à la date naturelle, soit
≈ 0,07 m sur `d` : l'ordre de la bande d'arrêt de la racine (`d − a_fluide` = − 0,075 m ci-dessus), 14 fois sous `TOL-37`.
Justification : [modele-dynamique.md](modele-dynamique.md#limiteur-de-rencontre-dun-sous-système-lot-1f-de12). Mesures relevées le
2026-12-03 sur `283e312` (construction `--release`).

Non couvert : Roche lune–lune éligible (Miranda face aux autres lunes d'Uranus, R-1), aucune mesure. Limite résiduelle de la
couverture naturelle (pas non dépisté qui dépasse l'anneau, contact à moins de 1 ms de sa fin) : aucun test. Deux événements au même
instant dont un retrait de membre après l'armement d'un examen virtuel (R-2 (b)) : non géré, aucun test.

## Domaine intra-jour des masses-tests

Cas : T0 dans un jour de fenêtre de rencontre, état de départ à 00:00 TDB, la région intègre moins d'un jour vers l'avant,
éventuellement à travers le périgée. Exclu de `TOL-38` et `TOL-39`. Seuil et mesure (0,58 km) : `TOL-48`,
[tolerances.md](tolerances.md#corps-étoiles-repères-temps) ; définition :
[masses-tests-donnees.md § 4](masses-tests-donnees.md#4-tolérances).

| Élément | Valeur |
|---|---|
| Configuration | `propagate_test_masses`, corps massifs depuis leur état Horizons au nœud de départ, ε = 10⁻⁹ |
| Mesure | Pour chaque paire de jours consécutifs d'une fenêtre : propager le premier état stocké d'un jour vers l'avant, `|Δr|` contre le second. Sens arrière non contrôlé ([§ 3.4 point 3](masses-tests-donnees.md#34-contrôles-au-build-obligatoires)) |
| Couverture | Toutes les paires de jours de fenêtre, tous les objets du jeu |
| Rapport | Objet, paire, écart, `TOL-48`, PASS/FAIL ; un échec signale l'objet |

## Exactitude et fermeture des masses-tests (D59)

Décision D59, [arbitrage-ca26-fermeture.md § 6](arbitrage-ca26-fermeture.md#6-conséquences-pour-ca-26-retenu-d59). Deux questions distinctes : la donnée est-elle
juste (modèle de référence), et quel écart a le produit (modèle de production, chiffres annoncés dans
[precision-annoncee.md](precision-annoncee.md)).

**Modèle de référence à 27 corps.** Outil de test, hors produit, en `--ignored` : 14 corps + les 13 perturbateurs manquants de SB441-N16
(états de `sb441-n16.bsp`, GM de la table 1 du mémo IOM 392R-21-005, [arbitrage § 2.1](arbitrage-ca26-fermeture.md#21-liste-réelle-des-perturbateurs-de-jpl)), massif recalé sur la
grille Horizons tous les 16 j (**réservé à ce modèle, D60** : le produit ne recale pas). Données hors git : `.cache/sb441-n16.bsp` (`/.cache/` est ignoré ; autre chemin : `PANDORA_SB441_N16`), **à reprendre sur un autre poste** depuis l'entrée 22 de `data/sources.json` (répertoire JPL de cette entrée, 645 727 232 octets, SHA-256 `919d612c…`, empreinte constatée, le test contrôle la taille et l'empreinte). Les 13 objets concernés sont dans le champ : ils sortent des masses-tests contrôlées
et sont listés au rapport.

| Contrôle | Modèle | Mesure | Couverture | Seuil |
|---|---|---|---|---|
| Fermeture des données | Référence | État stocké propagé à l'époque suivante contre l'état stocké, avant et arrière | Tous les objets, toutes les paires hors fenêtre | `TOL-40` ; `TOL-39` (a). Avec paramètres, `r_min` tient compte de `DT` |
| Cohérence des fenêtres | Production | [Domaine intra-jour](#domaine-intra-jour-des-masses-tests) | Toutes les paires | `TOL-48` |
| Exactitude à T0, recensement | Production (sans recalage) contre référence (avec recalage) depuis le même état | Milieu de chaque paire (astéroïdes ≈ 183 j, comètes 16 j), pire des deux sens | Tout le jeu ; centiles sur l'ensemble des milieux | `TOL-38` ; `TOL-39` (b) |
| Écart à + 1 an depuis un état JPL, information | Production | Fermeture 14 corps sur 365 j, avant et arrière | Astéroïdes, toutes les paires hors fenêtre | `TOL-40b`, non bloquant |
| Écart à + 1 an depuis un T0 dérivé, information | Production contre référence, chacun depuis son état de milieu | Milieu de paire puis + 365 j, vers l'avant | Astéroïdes sans paramètre, 1 milieu sur 10 | `TOL-40b`, non bloquant |
| Exactitude contre Horizons, fixture | Production | Lignes de la fixture Horizons, requêtes directes | Lignes ci-dessous | Ci-dessous |

**Fixture Horizons** : une fixture ne donne pas de centile fiable. Les seuils se lisent donc ainsi :

- Lignes **tirées sans regard à l'écart** (graine fixe, ou échantillon) : p99 ≤ 1 km se lit « aucune ligne au-dessus » : 1 km (`TOL-38`), `1 km + B` (`TOL-39` (a)). Une telle ligne au-dessus
  du seuil reste un échec, sans quoi la fixture perdrait son pouvoir de détection.
- **Pires objets** ajoutés exprès à leurs dates de rencontre (2005, 3946, 8330, 5433…) : maximum de `TOL-38` (100 km), et l'écart doit redonner celui du
  recensement (2005, T0 = 2064-01-01 : 64,10 km).

Rapport : une ligne par contrôle, modèle, couverture, valeurs mesurées (médiane, p99, p99,9, max), seuil, PASS/FAIL. Les objets signalés sont listés (137052, une paire, plafond 1,4 km, `TOL-39`).

## Conservation (ENF-07)

| Configuration | Mesure | Seuil |
|---|---|---|
| 14 corps R1, **1PN désactivé** (Newton pur), T0 = 2026-01-01, 100 ans, échantillon tous les 0,1 an | `max_t |E(t) − E_0| / |E_0|`, E = énergie newtonienne totale | `TOL-10` |
| Idem | `max_t |L(t) − L_0| / |L_0|`, L = moment cinétique total (vecteur) | `TOL-11` |
| Idem | `|P(t) − P_0| / Σ_i |μ_i v_i|` (quantité de mouvement, poids GM) | `TOL-12` |
| Idem | écart du barycentre au mouvement uniforme `|R(t) − R_0 − V_0 t|` | `TOL-13` |
| 14 corps, **1PN activé**, 100 ans | `max_t |E(t) − E_0| / |E_0|` : la correction 1PN fait osciller l'énergie newtonienne (elle ne dérive pas de façon séculaire) | `TOL-14` |
| CI (scénario court) | Newton pur, 10 ans | `TOL-15` |

Précision pour ENF-07 : le terme 1PN choisi (Sun-only avec réaction) ne dérive pas d'un lagrangien ; il n'y a donc pas
d'invariant exact quand il est actif. Le test strict se fait 1PN désactivé ; avec 1PN, on vérifie une oscillation bornée.

Mesuré le 2026-10-11 (REBOUND, Newton pur, 100 ans) : `ΔE/E` = 3,7 × 10⁻¹⁵, `ΔL/L` = 2 × 10⁻¹⁶,
`|ΔP|/Σ|μv|` = 2,9 × 10⁻¹⁷, barycentre 4 × 10⁻⁶ m ; avec 1PN : `|ΔE/E|` ≤ 2,1 × 10⁻⁹ aux points échantillonnés.

## Kepler à deux corps

| Cas | Configuration | Mesure | Seuil |
|---|---|---|---|
| Circulaire | Soleil (GM DE440) fixe à l'origine en début, masse-test, a = 1 au, e = 0 ; 1000 périodes `P = 2π √(a³/μ☉)` | `|r(NP) − r(0)|` relatif au Soleil, divisé par a | `TOL-16` |
| Excentrique | idem, e = 0,9 ; 1000 périodes | idem | `TOL-17` |
| Temps intermédiaire | e = 0,9, t = 10,37 P : position analytique par l'équation de Kepler `E − e sin E = M` (Newton, arrêt à |ΔE| < 10⁻¹⁵) | `|r_sim − r_kep| / a` | `TOL-17` |
| Réversibilité | e = 0,9, 10 périodes en avant puis retour à t = 0 | `|r − r_0| / a` | `TOL-18` |
| Précession 1PN | Soleil + Mercure seuls (états Horizons barycentriques du 2026-01-01 ; vecteurs relatifs Mercure − Soleil), 1PN activé, ε = 10⁻⁹, 100 années juliennes ; vecteur de Laplace–Runge–Lenz `(v × h)/μ☉ − r/|r|` (μ☉ = GM du Soleil de la scène), projeté sur la base (direction du périhélie initial, ĥ₀ × cette direction) ; 4001 échantillons à `t_k = k · 100 a / 4000` par sortie dense ; angle déroulé ; pente par moindres carrés ordinaires | taux mesuré vs `6π μ☉ / (c² a (1−e²) P)`, a (vis-viva) et e osculateurs initiaux avec le même μ☉, `P = 2π √(a³/μ☉)` | `TOL-19` |

Note TOL-19 (astrophysicist, 2026-10-16) : la pente par moindres carrés simple capte une partie des termes périodiques de l'angle ; plancher de méthode ~10⁻⁵ (+8,4 × 10⁻⁶ avec μ☉, −2,1 × 10⁻⁶ avec μ☉ + μ_Mercure, ≈ 2 × 10⁻⁶ avec harmoniques de l'anomalie vraie ; DOP853 indépendant). Ne pas resserrer TOL-19 sous 10⁻⁴. Une erreur d'une unité sur un coefficient du terme 1PN change le taux d'au moins 17 %. Mesure des portages natifs Rust/C++ : 6,475 × 10⁻⁶.

Note TOL-16/17 (astrophysicist, 2026-10-23, revue du lot P1, `crates/sim` non commité, état exact à `t_int`, 1000 P) :
avec départ au périastre, l'écart est dominé par l'arrondi. Expérience : GM☉ décalé de −3, −1, 0, +1, +3 ulp (tout le
reste identique), 6 orientations (celle du test et les 5 ci-dessus), 30 intégrations par cas :

| Cas | Configuration du test (5 décalages) | 30 intégrations |
|---|---|---|
| e = 0 (`TOL-16`) | 3,0 × 10⁻¹² à 2,2 × 10⁻¹¹ | 2,5 × 10⁻¹³ à 3,2 × 10⁻¹¹ |
| e = 0,9, périastre (`TOL-17`) | 3,9 à 5,8 × 10⁻⁹ | 3,8 × 10⁻¹⁰ à 6,2 × 10⁻⁹ |
| e = 0,9, apoastre (`TOL-17`) | 7,2 à 7,9 × 10⁻¹⁰ | 6,6 à 8,2 × 10⁻¹⁰ (stable : composante systématique) |

Un décalage de 1 ulp de GM☉ change donc la mesure du test d'un facteur jusqu'à 7 (e = 0) et 1,5 (e = 0,9) : ce sont
des tirages de l'arrondi, pas des propriétés du code. Les anciennes valeurs (1,135 × 10⁻¹¹ et 4,0 × 10⁻⁹) sont
retrouvées à −3 ulp, l'écart de GM☉ entre les prototypes (note GM☉ de [constantes.md](constantes.md)). Le point
d'arrivée au périastre amplifie l'erreur de phase d'un facteur `√((1+e)/(1−e))` ≈ 4,4. Un défaut réel (coefficient
ou nœud faux, terme oublié) donne ≥ 10⁻⁶. Marge de `TOL-17` au pire des 30 intégrations : 1,6. Règle : seuil inchangé ;
si une modification qui ne change que l'ordre ou l'arrondi des opérations fait dépasser `TOL-17` (périastre) sans
dépasser 2 × 10⁻⁸, alors que l'apoastre reste à ~8 × 10⁻¹⁰ et 10,37 P à ~10⁻¹³, refaire cette expérience et la mesure
appariée REBOUND SI avant toute conclusion ; l'astrophysicist propose alors la révision du seuil.

Note TOL-20 (2026-10-23) : `crates/sim/tests/ts_reference.rs` réutilise les seuils de `TOL-20` contre la référence TS
du prototype (même algorithme), pas contre REBOUND : c'est un test de fidélité du portage, pas un oracle indépendant.
Mesuré au lot P1 : écart nul (identité bit à bit, 101/101 hachages D7) ; toute divergence non nulle est donc un
changement d'arithmétique à expliquer, même sous le seuil.

Mesures de l'oracle REBOUND 5.2.2 (IAS15, ε = 10⁻⁹). Le résultat dépend de l'arrondi, donc des unités et de
l'orientation : toujours consigner la configuration.

- 2026-10-11, **unités G = 1** (a = 1, M☉ = 1, plan et anomalie de départ non consignés) : circulaire 3,4 × 10⁻¹² ;
  e = 0,9 : 2,6 × 10⁻¹⁰ ; réversibilité 6,7 × 10⁻¹³ ; précession 42,9808 ″/siècle vs formule 42,9809 (écart
  4 × 10⁻⁶ relatif).
- 2026-10-12, mesures appariées, mêmes conditions initiales que les tests (a = 1 au, GM☉ DE440, sonde de GM 1, plan
  Rz(0,7) Rx(0,3) Rz(0,4), 1000 P, état exact à t_int ; Pandora au commit 4c09c1f ; scripts `tools/rebound-oracle/`) :

| Cas | Pandora (SI) | REBOUND SI | REBOUND G = 1 | Plage sur 5 orientations (Pandora / REBOUND SI) |
|---|---|---|---|---|
| e = 0 | 1,15 × 10⁻¹¹ | 6,8 × 10⁻¹² | 5,5 × 10⁻¹¹ | 1,2 × 10⁻¹² à 1,25 × 10⁻¹¹ / 1,7 × 10⁻¹¹ à 6,4 × 10⁻¹¹ |
| e = 0,9, départ au périastre | 4,0 × 10⁻⁹ | 5,8 × 10⁻⁹ | 4,3 × 10⁻⁹ | 0,9 × 10⁻⁹ à 5,2 × 10⁻⁹ / 1,6 × 10⁻⁹ à 6,3 × 10⁻⁹ |
| e = 0,9, départ à l'apoastre | 7,8 × 10⁻¹⁰ | 8,1 × 10⁻¹⁰ | 8,0 × 10⁻¹⁰ | — |

En modes B/C, la sonde de ces tests est une masse-test : avec les pas découplés, CA-10 à CA-12 passent par le chemin
masse-test à pas naturels. Mesures de ce chemin et adaptation du test D4 : [masses-tests-pas-decouples.md § 7](masses-tests-pas-decouples.md#7-tolérances-et-validation-du-schéma-découplé).

Nombre de pas identique à ± 1 (35 895 en circulaire ; 97 160 contre 97 161 pour e = 0,9 au périastre) : ~36 pas par
orbite circulaire, ~97 pour e = 0,9. Les orientations testées sont (Ω, i, ω) = (0, 0, 0), (0,1, 0,2, 0,3),
(1,1, 0,5, 2,0), (2,5, 1,2, 0,9), (4,0, 0,05, 5,5) rad. Marge de `TOL-17` sur e = 0,9 au périastre : ~2,5 × pour la
configuration du test, ~1,6 × au pire de l'oracle : à surveiller.

## Collisions et impacts

| Exigence | Protocole | Seuil |
|---|---|---|
| EF-24 | 100 tirs générés par le tir visé (EF-23) : météore R = 10 m, ρ = 3000 kg m⁻³, `v_imp` = 20 km s⁻¹ relatif à la Lune, `b_vis` uniforme sur [0 ; 0,9], direction uniforme sur la sphère, création 10 jours avant l'impact, graine enregistrée. Exécuté deux fois : avancement par pas libres, et avancement par tranches d'1 an simulé (vitesse 1 an/s) | 100 % détectés ; `t_c` identiques bit à bit entre les deux exécutions |
| EF-23 | 20 tirs visés (cibles Lune, Terre, Mars, Jupiter ; 5 chacune), même générateur | 100 % de collisions avec la cible ; `|t_c − t_i|` ≤ `TOL-24` |
| EF-25 | Pour chaque fusion : comparer masse, quantité de mouvement, barycentre avant/après | `TOL-21` |
| EF-26 | `Q_diss` affiché vs `½ μ_red V_i²` recalculé indépendamment (somme compensée) | `TOL-22` |
| Bilan N-corps | Fusion massif–massif : `|E_après − E_avant + Q_diss − G m_t m_p/(R_t+R_p)| / Q_diss` | `TOL-23` |
| EF-27 | Cas Collins et al. 2005 Table 6 ([impacts.md](impacts.md#cratère-ef-27)) | `TOL-25` |
| EF-28 | Cas L&S 2012 Table 1 ([impacts.md](impacts.md#régime-de-collision-ef-28)) | `TOL-32`, `TOL-33`, `TOL-34` |
| EF-27/28/29 | Cas de référence A, B, C, C' ([impacts.md](impacts.md#cas-de-référence-chiffrés)) | `TOL-26` ; régime identique |
| EF-29b | Masse-test R = 1 km, ρ = 3000 kg m⁻³, survol de la Terre au péricentre 0,9 × `a_fluide` (`a_fluide` = 19 166 km pour ρ_s = 3000, ρ_Terre = 5513) → avertissement ; au péricentre 1,1 × `a_fluide` → aucun | Exact |

### Lot P6 : réponses A1 à A5 (2026-11-11)

Règles : [modele-dynamique.md § Confirmation](modele-dynamique.md#confirmation-dun-contact-après-la-coupe-lot-p6-question-a1-2026-11-11) (A1),
[impacts.md § Règle sans état](impacts.md#règle-sans-état-lot-p6-question-a2-2026-11-11--confirmé-avec-modification) (A2),
[impacts.md § Rôles et masse d'impact](impacts.md#rôles-et-masse-dimpact-lot-p6-questions-a3-et-a5) (A3, A5),
[modele-dynamique.md § Domaine du tir visé](modele-dynamique.md#domaine-du-tir-visé-et-tenue-de-tol-24-lot-p6-question-a4-2026-11-11) (A4).

| Question | Cas | Attendu | Seuil |
|---|---|---|---|
| A1 | Masse-test sur la Lune (`b` = 0 ; 0,5 ; 0,9), chute dans le Soleil, paire massive (GM 0,1 GM_Terre sur la Terre) ; `t_c` sur la sortie dense, puis `resolve_contact` | contact confirmé en une itération ; `|d_coupe − d_dense|` | `TOL-54` |
| A1 | Même paire massive, scène translatée de 6 000 au | confirmé (écart ≈ 1 ulp = 0,125 m < 1 m) | `TOL-54` |
| A1 | Bissection à `t` ≈ 9 × 10⁹ s (ulp de `t` = 1,9 × 10⁻⁶ s) | se termine (`mid == lo` ou `mid == hi`) | Exact |
| A2 | Masse-test (R = 1 km, ρ = 3000) créée à 0,9 `a_fluide` de la Terre en **s'éloignant** (`r·v > 0`), périastre osculateur passé sous `R_Terre + R_S` | un avertissement à `t_e` | Exact |
| A2 | Masse-test créée à 0,9 `a_fluide` en approche, périastre sous la surface | aucun avertissement ; rapport d'impact avec `impact-tidal-disruption-not-simulated` | Exact |
| A2 | Masse-test à 0,9 `a_fluide`, orbite sans contact, sans rayon ; puis `set_particle_props` rayon 1 km et masse connue à `t_e` | aucun avertissement avant `t_e`, un à `t_e` | Exact |
| A2 | Masse-test de `μ_S` = 0,2 μ_Terre (D55), rayon 1 km, survol à 0,5 `a_fluide` | aucun avertissement (non éligible) | Exact |
| A2 | Périastre prédit avec `μ_rel` = `μ_P` (masse-test) contre `μ_P + μ_S` (paire massive de même état) | valeurs différentes, chacune égale à la conique à deux corps correspondante | 10⁻¹² relatif |
| A2 | Valeurs de `a_fluide` (forme en GM) : Lune/Terre, Terre/Soleil, masse-test R = 1 km ρ = 3000 / Terre | 18 485,28 km ; 1 084 495,7 km ; 19 166,19 km | précision affichée |
| A3 | Masse-test de 10²⁴ kg (D55, plus lourde que la Lune), R = 500 km, sur la Lune | survivant = Lune (identité, catégorie) ; `μ` = somme ; lois avec `t` = masse-test ; mention `impact-survivor-lighter` | `TOL-21` ; mentions exactes |
| A3 | Étoile créée de 2 M☉ qui percute le Soleil (primaire) | survivant = Soleil (indice 0, identité, 1PN) ; lois avec `t` = étoile créée ; régime « hors domaine (corps gazeux) » | Exact |
| A3 | Deux corps massifs de même μ | survivant = plus petit `ObjectId` | Exact |
| A3 | Échange des rôles dans `Q_diss`, potentiel mutuel et `ΔL` | valeurs inchangées (produits et sommes commutatifs, négations exactes) | Bits égaux |
| A4 | `sim::aim`, Soleil–Terre–Lune : Lune à 1,5 ; 2 ; 8,4 `v_lib`, Terre à 1,0001 ; 2 ; 5 `v_lib`, `b` ∈ {0 ; 0,5 ; 0,9}, durées 10 j, 100 j, 1 an | contact sur la cible ; `|t_c − t_i − Δt₀|` ≤ 0,01 s (mesuré < 10⁻³ s) | `TOL-24` ; 0,01 s |
| A4 | Lune, `û` = unit(r_Lune − r_Terre) à `t_i` (arrivée depuis la Terre), 20 km s⁻¹, `b` = 0, 10 j | la rétropropagation traverse la Terre : `AimFailed` | Exact |
| A4 | `û = ẑ` exactement et `û` = unit(10⁻⁴, 0, 1) | `|ê| = 1`, `|ê·û|` ≤ 4 ε, `|n̂| = 1` à 4 ε près | 4 ε |
| A4 | `v_imp` = 0,999 `v_lib` (masse-test) ; projectile massif `μ_p` = 10⁻² μ_T à 1,0001 × √(2 μ_T/(R_T + R_p)) | refus (vitesse sous `v_lib` mutuelle) | Exact |
| A4 | Projectile massif `μ_p` = 10⁻² μ_T à 2 `v_lib` | tir accepté, avertissement `spawn-aim-massive-projectile-approximate` | Exact |
| A5 | Masse-test `gm` = 446 300 m³ s⁻² (Eros) ; `gm` = 0 et `mass` = 10¹² kg ; ni l'un ni l'autre | `μ_p` = 446 300 ; `G × 10¹²` ; inconnue (absorption, Q1) | Exact |
| A5 | `modify-body` `mass` = 10²⁰ kg sur la masse-test Eros | `gm` réécrit à `G × 10²⁰` ; impact suivant avec cette masse | `|gm − G m|` ≤ 4 ε gm |
| A5 | `modify-body` `mass` et `gm` ensemble sur une masse-test | refus | Exact |
| EF-14 | Événement planifié à `t_e` arbitraire (non aligné sur un pas) : l'état passé à la fonction d'événement a `t == t_e` (égalité float64) | Exact |

## Événements sur un corps massif (EF-16, EF-20, CA-41, CA-42)

Protocoles et critères complets : [evenements-corps-massifs.md § 10](evenements-corps-massifs.md#10-tests-dacceptation). Synthèse :

| Contrôle | Protocole | Seuil |
|---|---|---|
| Identité EF-20 | Retrait contre `NBodyRegion::new` à `t_e` sans le corps, massifs et masses-tests | Égalité bit à bit |
| Continuité | État des corps restants à `t_e`, avant et après application | Égalité bit à bit |
| Bilan | `E`, `L`, `P` avant et après contre la formule | `TOL-49` |
| Conservation après `t_e` | Nouvelles valeurs, 1PN coupé, 100 ans | `TOL-10` à `TOL-13` |
| Coupe neutre | Coupe sans changement contre continu | `TOL-50` |
| Conique après GM | `t_e + 100,37 P'`, `t_e + 1000,37 P'`, jamais un nombre entier de périodes | `TOL-51` |
| Retrait de l'attracteur | Mouvement rectiligne uniforme | `TOL-52` |
| Oracle | REBOUND après retrait de Jupiter, retrait du Soleil, Jupiter × 2 | `TOL-20` |
| Masses-tests après événement | Règle `dt_max` contre 1 j | `TOL-53` |
| Annulation | EF-15 sur retrait et GM, champ complet restauré | Égalité bit à bit |

La comparaison à Horizons (`TOL-01` à `TOL-06`) ne s'applique qu'à un journal sans événement.

## Déterminisme (ENF-08)

| Test | Protocole | Critère |
|---|---|---|
| Rejeu | Scénario de 10 ans avec 4 événements (modification de masse, apparition d'un météore massif, impact, suppression), deux exécutions dans le même navigateur | Hachage des `Float64Array` d'état (positions, vitesses, GM, rayons, t) identique à chaque année |
| Indépendance au rendu | Même scénario, avancé en tranches de 1/60 s réelle à 1 s/s puis à 1 an/s, puis sans rendu | États identiques bit à bit aux mêmes instants de journal |
| Snapshot | Restaurer un snapshot au milieu, rejouer jusqu'à la fin | État final identique bit à bit à l'exécution continue |
| Export / import (EF-31) | Exporter, réimporter, rejouer | Identique bit à bit |

## Conversion UTC → TDB (ENF-11)

10 dates UTC entre 1976 et 2026, dont les deux côtés de deux secondes intercalaires et une fraction de seconde
(`crates/world/tests/fixtures/horizons_utc_tdb.txt`, test `ca29_utc_to_tdb_matches_horizons_on_ten_dates`) :
1976-01-01 00:00:00, 1981-06-30 23:59:59, 1981-07-01 00:00:01, 1990-07-01 00:00:00, 1999-01-01 00:00:00,
2000-01-01 12:00:00, 2012-06-30 23:59:59,5, 2016-12-31 23:59:59, 2017-01-01 00:00:01, 2026-01-01 00:00:00.
Référence : Horizons, `EPHEM_TYPE='OBSERVER'`, `QUANTITIES='30'` (colonne `TDB-UT`), `TIME_TYPE='UT'`,
`TIME_DIGITS='FRACSEC'`, `TLIST_TYPE=CAL`, dates entre apostrophes dans `TLIST` (requête du 2026-11-03). Seuil `TOL-30`.
Les dates futures ne sont pas testées (secondes intercalaires inconnues).

**Particularité d'Horizons** (constatée le 2026-11-03, cause précisée par l'astrophysicist le même jour) : à l'instant
exact `00:00:00.000` d'un jour de saut, la valeur rendue **dépend de la liste `TLIST`**, pas seulement de l'instant.
Requête d'une seule date, ou pas fixe `START_TIME`/`STOP_TIME`/`STEP_SIZE` traversant le saut : le NOUVEAU ΔAT
(conforme à l'IERS ; 1976-01-01 47,183902 s, 1981-07-01 52,184077 s, 1999-01-01 64,183888 s, 2017-01-01 69,183955 s).
Même instant précédé dans la liste par un instant de la veille (par exemple `1981-06-30 23:59:59` ou
`1981-06-30 12:00`), ou répété deux fois : l'ANCIEN ΔAT (51,184077 s). C'est un artefact de la requête par liste
d'Horizons, pas une convention. La définition IERS (nouveau ΔAT dès 00:00:00 UTC) est celle du code ; les dates de la
fixture qui suivent un instant de la veille sont donc décalées de + 1 s (1981-07-01, 2017-01-01). Les deux lignes
restées à l'instant exact (1976-01-01, 1999-01-01) ont la valeur IERS et se reproduisent avec la liste de la fixture
dans son ordre ou en requête unitaire ; ne pas les re-télécharger dans une liste où elles suivent un instant de la veille.
Mesure du lot P4 : pire écart sur les 10 dates 4,1 × 10⁻⁶ s (1999-01-01), reproduit par l'astrophysicist. **Contrôle
dense** (astrophysicist, 2026-11-03, `tools/physics-lab/p4_kaplan_vs_horizons.py`, même chaîne que `time.rs`) : 3 699
dates à 12:00 UTC tous les 10 jours de 1976-01-01 à 2076-12-30 contre Horizons (pas fixe) : pire écart **8,5 µs**
(2023-02-13), 5,4 à 8,5 µs par décennie ; marge 2,4 sur `TOL-30`. Horizons arrondit à 1 µs et ignore lui-même les termes
périodiques de TDB − TT inférieurs à 1 µs (en-tête de la quantité 30) ; l'écart est donc dominé par la troncature de la
série de Kaplan (annoncée ≈ 10 µs). Au-delà de 2027-06-28 (expiration de `Leap_Second.dat`, Bulletin C 72), Pandora et
Horizons extrapolent tous deux ΔAT = 37 s : l'accord avec Horizons reste dans `TOL-30`, mais l'écart à l'UTC réel sera de
N s si N secondes intercalaires sont introduites (voir `TOL-30`).

## Snapshots du monde (EF-08, CA-30, ADR-0015)

Test `ca30_snapshot_memory_fits_the_budget_with_ten_thousand_test_masses` (`crates/world/tests/p4_time.rs`) : 14 corps
massifs réels et 10 000 masses-tests synthétiques (orbites circulaires de 1,5 à 4 au), politique par défaut saturée
(1 ancre + 10 événements + 40 récents + 30 historiques). Octets comptés tas compris (`PropagatorSnapshot::bytes`,
`Integrator::snapshot_bytes`), snapshots partagés comptés une fois. Mesure du 2026-11-03 : 364 831 544 o (347,9 Mio) pour 81 places, dont 77 snapshots distincts (4 des 30 historiques
sont des récents promus, partagés), soit **≈ 4,74 Mo par snapshot distinct** (≈ 56 `f64` par masse-test, en accord avec
les ≈ 52 `f64` de l'ADR-0015 plus le massif et les indices locaux) ; 68 % du plafond de 512 Mio et 9,1 % de
4 × 10⁹ o (ENF-04). Avec un plafond bas,
l'historique puis le récent cèdent, l'ancre et les 10 événements restent, et un retour arrière retombe sur un snapshot
antérieur avec un état bit-identique à une avance directe.

## Banc B6 : atmosphère (R2)

Test `crates/render/tests/b6_atmosphere.rs`, seuils `TOL-43` à `TOL-45`. Modèle et verdict sur la référence :
[rendu-photometrie.md § 1](rendu-photometrie.md#1-atmosphère--ce-que-b6-valide-et-ce-quil-ne-valide-pas).
Contrôle hors dépôt de la référence : `tools/physics-lab/r2_b6_reference_noise.py` (portage Python, accord 0,8 à 0,9 %
avec la référence Rust, dans le bruit).

Règles communes :

- Atmosphère `atmosphere::EARTH`, Soleil à 1 au, champ 90°, 256 × 256 px, lecture du tampon HDR avant tonemapping,
  divisée par `sun_illuminance_lux(1 au) × HDR_PRE_EXPOSURE` (luminance par unité d'éclairement solaire, sr⁻¹).
- La direction de référence est celle du **centre du pixel lu** (ligne arrondie), pas l'angle visé ; le libellé du cas
  donne l'angle réellement évalué. Pas de MSAA ni de filtrage temporel sur le tampon lu.
- La référence renvoie la moyenne **et** l'erreur-type par canal (variance des chemins / N) ; le test l'imprime et
  refuse un cas où `σ_MC(Y) > 1 %` ou `σ_MC(canal) > 2 %`. Graine fixe : résultat déterministe.
- Rapport : une ligne par cas : géométrie réelle, Y rendu, Y référence, écart Y et RVB, `σ_MC`, seuil, PASS/FAIL.

| Cas | Géométrie | Chemins | Seuil |
|---|---|---|---|
| Ciel depuis le sol | Caméra à 0,5 km ; Soleil à z = 30°, 75°, 88° dans le plan de visée ; sites 5°, 30°, 45° (pour un site > 45°, incliner la caméra : le champ de 90° borne le site à 45°) | 60 000 suffisent (`σ_MC(Y)` ≤ 0,8 %) | `TOL-43` |
| Limbe | Caméra à 400 km ; Soleil à z = 60° ; hauteurs tangentes ~ 10, 25, 55 km | 60 000 pour 10 et 25 km ; **≥ 10⁶** pour 55 km | `TOL-44` |
| Sol à travers l'atmosphère | Caméra à 400 km ; corps de rayon `ground_radius_km` avec un matériau de test **uniforme** (albédo `ground_albedo` sur les trois canaux, pas de lumières nocturnes), Soleil à z = 30°, 60°, 80° au point visé ; visée au sol (angle entre la normale locale et la direction vers la caméra) 0° et 60°, dans le plan Soleil–caméra–centre ; même référence (`reference::radiance`, qui suit les rebonds au sol) | 10 000 (`σ_MC(Y)` 0,5 à 1,6 % à 6 000 chemins, mesuré) | `TOL-45` |

Cas `TOL-45` : le pixel lu doit tomber sur le sol (vérifier `t_geom < t_top` et `|r − R_sol| < 5 × 10⁻⁴ R_sol`, la
condition de `atmosphere.part.wgsl`), et le matériau uniforme doit passer par le même chemin de rendu que la Terre
(planète éclairée, puis passe atmosphère). Contrôle de cohérence à imprimer : avec `ground_albedo = 0`, l'écart redevient
celui de la diffusion du trajet seule (même ordre que `TOL-44`) ; l'écart propre au sol est la différence des deux.

## Anneaux de Saturne (R2)

Test `crates/render/tests/r2_rings.rs`, seuils `TOL-46` et `TOL-47`, modèle : [rendu-photometrie.md § 2.2](rendu-photometrie.md#22-loi-recommandée--couche-classique-à-diffusion-simple).

- `TOL-47` (shader contre formule) : bande uniforme par zone, comme aujourd'hui ; I/F rendu contre `ring_i_over_f` en f64
  avec les ϖP et τ effectifs (quantification 8 bits comprise).
- `TOL-46` (produit contre mesure) : **bande livrée** (celle que charge le produit), Soleil et caméra à la même élévation
  B_eff (μ = μ₀), α = 6°, caméra lointaine ; I/F = luminance / (E P / π) **moyenné sur tous les pixels** dont le rayon
  tombe dans la région de [SF10] Table 5 (C 78-83 Mm, B 100-107 Mm, A 127-129 Mm ; moyenne simple, pas de pixel unique),
  aux **6** élévations de la Table 5 (26,1°, 23,6°, 20,1°, 15,4°, 10,2°, 4,5°). Aucune marge ajoutée dans le test : le
  seuil de `TOL-46` contient déjà `TOL-47` et le réencodage BC7. Contrôle hors dépôt : `tools/physics-lab/r2_rings_texture_fit.py`.

## Oracle REBOUND (ENF-15)

- Aucun code de REBOUND dans le dépôt ni dans le bundle (REBOUND est GPL). Depuis D71 (owner, 2026-11-13), les scripts
  qui **importent** REBOUND sans en contenir le code sont admis dans le seul dossier `tools/oracle/`, avec un en-tête
  SPDX compatible GPL, hors crates, hors bundle, jamais lancés par la CI ni par la commande de test. Version consignée dans
  le rapport (2026-10-11 : REBOUND 5.2.2, `pip install rebound`, réglages par défaut IAS15 : ε = 10⁻⁹, PRS23).
- Configurations : (a) 14 corps Newton ; (b) 14 corps Newton + 1PN (même formule, ajoutée par `additional_forces`) ;
  (c) Kepler e = 0,9. Mêmes états initiaux, mêmes GM que le simulateur.
- Mesure : écart de position simulateur – REBOUND à + 1 an et + 100 ans. Seuil `TOL-20`.
- Rapport archivé par release dans `docs/specs/` (qa-engineer).

### Relecture du lot Q4 (astrophysicist, 2026-11-13)

Rapport relu : `measurements/q4/` (commit des mesures `df5de2d`), script local `q4_rebound.py` (lu, hors dépôt).
Nombres recalculés à partir des fichiers bruts (Python, bibliothèque standard).

- **CA-24, `TOL-20` : TENU.** Oracle valide : G = 1 avec « masse » = GM (accélération `G m_j r/r³` = `GM_j r/r³`),
  c = 299 792 458 m/s, temps en s TDB, positions ICRF barycentriques, aucun `move_to_com`, 1PN par
  `additional_forces` avec `force_is_velocity_dependent = 1`, réaction `−Σ (μ_i/μ_0) Δa_i` sur le corps 0 : identique à
  la formule ci-dessus. Indépendance d'implémentation, modèle commun (seul objet de `TOL-20`).
  **Le 5,0 m de la Lune (1PN, + 100 ans) n'est pas une différence de formule** : l'effet 1PN lui-même (Pandora 1PN −
  Pandora Newton) vaut, sur le vecteur Terre–Lune, 89,8 m à + 1 an et 9,73 km à + 100 ans (croissance × 108, linéaire) ;
  un écart proportionnel au terme, borné par 1,47 mm à + 1 an, donnerait ≤ 0,16 m à + 100 ans. L'écart observé croît
  × 3 400 (Newton : × 924), comme le bruit d'arrondi de la phase lunaire (coordonnée relative Terre–Lune arrondie à
  l'échelle barycentrique : ulp 3,05 × 10⁻⁵ m sur 3,6 × 10⁸ m). Planètes : écart / effet 1PN ≤ 1,2 × 10⁻⁷ à + 100 ans
  (Mercure 0,75 m pour 6,28 × 10³ km) ; une erreur de coefficient (≥ 17 % du taux), une vitesse non prédite
  dans le pas (~10⁻² de l'effet) ou barycentrique au lieu d'héliocentrique (~5 × 10⁻⁴ : 2 v☉/v, v☉ ≈ 12 m/s) serait
  vue à ≥ 4 000 fois cette borne. Un seul T0 et une orientation suffisent pour
  `TOL-20` (équivalence de code, indépendante de T0 ; le cas (c) couvre le péricentre, rotation générique).
- **CA-22 : TENU.** `TOL-10` est quantifié par `q = ulp(E_0)/|E_0|` = 1,62449 × 10⁻¹⁶ (recalculé, |E_0/G| =
  1,32194 × 10²⁵ en unités GM-SI) : 6,498 × 10⁻¹⁶ = 4 q, 8,122 × 10⁻¹⁶ = 5 q. C'est le plancher de représentation de
  l'état f64 et des termes de E (chaque terme `μ_i μ_j / r_ij` est arrondi avant la somme compensée), pas un défaut :
  la mesure borne la dérive à ~10⁻¹⁵, 10³ fois sous le seuil, mais ne la résout pas. ENF-07 (a) et (b) sont mesurés
  1PN désactivé puis activé (`solar_1pn` = false / true).
- **CA-21 : tenu sur les cellules mesurées** (pire rapport 0,388 : Lune, 1976-07-01 + 366 j, 23,26 km pour 60 km),
  **TENU** : l'amendement du § « Cellules exigées » est accepté (D70, 2026-11-13) ; PARTIEL au sens du tableau d'origine.

## Mesures de coût pour ENF-05

Données d'entrée pour le prototype (pas des tolérances) : nombre de pas IAS15 par année simulée et nombre moyen
d'itérations du prédicteur–correcteur, à consigner pour la scène de référence. Repère mesuré le 2026-10-11 avec REBOUND
sur les 14 corps seuls : ~286 pas par an (ε = 10⁻⁹), 148 (ε = 10⁻⁷), 398 (ε = 10⁻¹⁰) ; 8 évaluations de force par
itération, ~2 itérations par pas d'après Rein & Spiegel 2015 §2.2. Avec 10⁴ masses-tests partageant le pas, ordre de
grandeur : 10⁴ × 14 paires × ~16 évaluations × ~290 pas ≈ 6 × 10⁸ interactions par année simulée, hors rencontres
proches (estimation ; voir point ouvert P4).

Mise à jour du 2026-10-12 (D21, pas découplés) : ~12,7 sous-pas par an et par masse-test sur `r1`, ~25 évaluations
par sous-pas, projection ~0,73 s de calcul par an simulé en mode B ; détail et pistes de réduction :
[masses-tests-pas-decouples.md § 4](masses-tests-pas-decouples.md#4-réponse-à-la-question-de-lowner-et-pistes-de-réduction).
