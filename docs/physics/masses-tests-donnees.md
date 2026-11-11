# Masses-tests réelles : liste, sources, politique d'époques (EF-03, P-3, K5)

_Version : 2026-10-20 (lot A1 de la spec 003), corrigée le 2026-10-21 après revue adverse (rencontres proches, exclusion des
sources non JPL#, fermeture au build, grille des comètes), puis le 2026-11-04 après revue physique du lot P4b (domaine intra-jour, ancre de grille, provenance, 2P `K273/26`) et après l'arbitrage CA-26 ([arbitrage-ca26-fermeture.md](arbitrage-ca26-fermeture.md), décision D59). Propriétaire : `astrophysicist`. Utilisateur : P2 (physics-dev, données
initiales des masses-tests). Le schéma d'intégration des masses-tests est celui de
[masses-tests-pas-decouples.md](masses-tests-pas-decouples.md) ; ce fichier ne traite que des **données**._

## 1. Sources

| Réf. | Source | Usage | Vérifié |
|---|---|---|---|
| [SBQ] | JPL SBDB Query API, https://ssd-api.jpl.nasa.gov/sbdb_query.api (champs `full_name`, `pdes`, `prefix`, `H`, `condition_code`, filtres `sb-kind`, `sb-ns`, `sb-group`, `sb-class`) | Sélection de la liste (§ 2) | Requêtes du 2026-10-20 (`signature.version` 1.0) |
| [SBDB] | JPL SBDB API, https://ssd-api.jpl.nasa.gov/sbdb.api?sstr=… | Paramètres non gravitationnels (`orbit.model_pars` : A1, A2, A3, AMRAT…), données physiques (GM, diamètre) | 2026-10-20 |
| [HZ] | JPL Horizons API, https://ssd.jpl.nasa.gov/api/horizons.api, mêmes paramètres que les corps massifs ([validation.md § Extraction Horizons](validation.md#extraction-horizons)) ; `COMMAND='<numéro>;'` pour un astéroïde numéroté, `COMMAND='DES=<désignation>;CAP;'` pour une comète | Vecteurs d'état aux époques de référence (§ 3) | 2026-10-20 : en-têtes « source: JPL#… », « Small perturbers: Yes {source: SB441-N16} » |

Licence : données du JPL SSD (gouvernement des États-Unis), sans condition d'usage affichée sur les pages des API
consultées ; à citer comme source (« JPL Small-Body Database, JPL Horizons »). Statut juridique hors États-Unis
**NON VÉRIFIÉ** (même réserve que pour les éphémérides des corps massifs).

## 2. Liste des 10⁴ masses-tests (P-3)

Principe : des objets **réels, numérotés** (orbites bien déterminées sur plusieurs oppositions), répartis par
populations pour que la scène montre toutes les structures du système solaire (géocroiseurs, ceinture principale,
Troyens, Centaures, objets transneptuniens, comètes), les plus gros (H le plus petit) d'abord dans chaque population.

| Population | Critère [SBQ] (`sb-kind=a`, `sb-ns=n` sauf comètes) | Effectif disponible (2026-10-20) | Retenu | Seuil H observé |
|---|---|---|---|---|
| Géocroiseurs potentiellement dangereux (PHA) | `sb-group=pha` | 976 | **976 (tous)** | — |
| Autres géocroiseurs | `sb-group=neo`, `pha = N`, tri H croissant | 2 898 | **1 024** | H ≤ 18,29 |
| Aréocroiseurs | `sb-class=MCA`, tri H | 9 196 | **300** | H ≤ 14,76 |
| Ceinture principale | `sb-class=IMB,MBA,OMB`, tri H, **hors 1 Cérès, 2 Pallas, 4 Vesta** (corps massifs EF-02) | 870 924 | **5 337** | H ≤ 12,88 |
| Troyens de Jupiter | `sb-class=TJN`, tri H | 10 633 | **500** | H ≤ 11,94 |
| Centaures | `sb-class=CEN` | 214 | **214 (tous)** | — |
| Objets transneptuniens | `sb-class=TNO`, **hors 134340 Pluton** (barycentre massif EF-02) | 1 049 | **1 048 (tous)** | — |
| Comètes périodiques numérotées | `sb-kind=c`, `sb-ns=n`, `prefix = P` (les 9 comètes `D/`, disparues, sont exclues) | 610 (601 P + 9 D) | **601 (toutes)** | — |
| **Total** | | | **10 000** | |

**Composition effective de `data/testmasses/full/`** (2026-11-04) : 975 PHA, 1 024 autres géocroiseurs, 300 aréocroiseurs, **5 356** objets de ceinture, 500 Troyens, 214 Centaures, 1 048 transneptuniens, **583** comètes. Le tableau ci-dessus décrit la sélection ; 19 objets ont ensuite été exclus (`full/exclusions.txt` : 101955 Bennu ; 18 comètes, 2 par la source, 16 sans tableau d'états) et remplacés par les suivants de la ceinture, selon la règle des populations « toutes » ci-dessous.

Règles :

- Ordre de tri déterministe : H croissant, puis numéro croissant à H égal. Les seuils H ci-dessus sont ceux observés le
  2026-10-20 ; la base évolue (nouvelles numérotations) : **la liste est figée au build** avec la date de requête et
  `signature.version` de [SBQ], puis versionnée avec les données.
- Les PHA incluent les objets d'intérêt pour les scénarios d'impact (p. ex. 99942 Apophis, 65803 Didymos, vérifiés
  présents dans [SBQ] le 2026-10-20). **101955 Bennu est exclu** (source Horizons non JPL#, § 3.4) et remplacé selon la règle des
  populations « toutes » ci-dessous ; le nombre de PHA retenus est donc 975. Un objet non numéroté (désignation provisoire) n'entre pas dans la
  liste ; s'il est souhaité, il s'ajoute à la main en remplacement du dernier objet de la ceinture principale.
- Les planètes naines transneptuniennes (Éris, Hauméa, Makémaké…) sont des masses-tests : leur attraction est ignorée,
  comme pour les ~340 astéroïdes de DE440 absents du modèle ; l'effet est déjà dans `TOL-03` à `TOL-05`.
- Contrôle de qualité au build : `condition_code` ≤ 5 pour les astéroïdes (orbites numérotées, en pratique 0 à 2 dans
  les échantillons consultés) ; tout objet exclu par les contrôles du § 3.4 (source non JPL#, fermeture en échec) est
  remplacé par le suivant de sa population, et le remplacement est consigné. Les populations « toutes » (PHA, Centaures,
  transneptuniens, comètes) n'ont pas de suivant : un objet exclu y est remplacé par le suivant de la ceinture
  principale, pour garder le total de 10 000.
- Composition : proposition de l'astrophysicist (critère « structures visibles, objets les plus gros ») ; elle peut
  être changée sans effet sur la physique, tant que le total reste 10⁴ (scène de référence E1).

### 2.1 Comètes : forces non gravitationnelles (P-3)

- Les orbites JPL des comètes actives incluent des accélérations non gravitationnelles (dégazage), paramètres A1, A2,
  A3 de [SBDB] (p. ex. 67P : A1 = 1,043 × 10⁻⁹, A2 = −6,734 × 10⁻¹¹, A3 = 2,96 × 10⁻¹⁰ au j⁻² ; 46P : A1 = 4,097 × 10⁻⁹ ;
  1P/Halley : A1 = 4,887 × 10⁻¹⁰, consultés le 2026-10-20). **Pandora ne les modélise pas** (modèle : Newton + 1PN,
  [modele-dynamique.md](modele-dynamique.md#masses-tests)).
- Ordre de grandeur de l'écart ainsi créé : `Δr ≈ ½ |A| g(r) Δt²`. Vérifié sur 67P au périhélie de 1976 : borne
  ~1 600 km en 182 j (formule de `TOL-39`), mesuré 1 390 km (§ 3.3). Une comète active diverge donc de plusieurs milliers de km par passage au
  périhélie ; loin du Soleil (g(r) → 0) l'écart reste au niveau des astéroïdes (mesuré : 0,001 à 0,08 km en 6 mois pour
  1P, 9P, 19P, 29P, 46P, 103P hors périhélie).
- Quelques astéroïdes ont aussi des paramètres non gravitationnels (effet Yarkovsky A2, pression de radiation AMRAT) :
  99942 Apophis (A1 = 5 × 10⁻¹³, A2 = −2,902 × 10⁻¹⁴), 4179 Toutatis, 3200 Phaethon, 1566 Icarus (et 101955 Bennu,
  exclu).
- **Mention affichée** (EF-44, panneau de l'objet) pour tout objet dont [SBDB] donne A1, A2, A3 ou AMRAT non nuls :
  « Forces non gravitationnelles (dégazage, effet Yarkovsky, pression de radiation) non modélisées : trajectoire
  approchée, écart croissant avec le temps. » La présence de ces paramètres est stockée par objet au build.
- Comètes : avec `CAP`, Horizons choisit une solution d'orbite liée à une apparition (sens exact : apparition la plus
  proche de la date courante, **NON VÉRIFIÉ** dans la documentation Horizons ; en 2026 pour 67P, solution `K284/1`
  d'époque 2015). Loin de cette apparition, la « vérité » Horizons est elle-même approchée (point ouvert O-2, § 6).

### 2.2 Masse d'une masse-test (impacts seulement, EF-25)

La masse ne sert qu'à la fusion d'un impact ([modele-dynamique.md](modele-dynamique.md#masses-tests)). Ordre de
priorité : (1) GM de [SBDB] s'il est publié ; (2) diamètre et densité de [SBDB] s'ils sont publiés ; (3) sinon masse
« estimée » à partir de H, d'un albédo et d'une densité par défaut. Le cas (3) concerne la grande majorité des objets ;
la relation diamètre–H–albédo et les valeurs par défaut (albédo, densité) **ne sont pas encore sourcées ici (NON
VÉRIFIÉ)** : point ouvert O-3. Toute masse du cas (3) est affichée comme estimation (règle « estimation » du
[README](README.md#conventions)). État des données et conduite de P6 sans GM :
[modele-dynamique.md § Masses-tests](modele-dynamique.md#masses-tests).

Règle d'exécution (lot P6, A5, 2026-11-11) : masse d'impact = `gm` s'il est > 0, sinon `G × mass`, sinon inconnue ;
`mass` et `gm` d'une masse-test restent couplés par `modify-body`. Détail et justification :
[impacts.md § Masse d'impact d'une masse-test](impacts.md#masse-dimpact-dune-masse-test-a5--confirmé-avec-modification).

## 3. Politique d'époques (K5)

### 3.1 Problème

Une grille journalière comme celle des corps massifs coûterait 36 891 dates × 10⁴ objets × 6 float64 = **17,7 Go**
(spec 003, K5). On stocke donc des états à quelques époques de référence et on calcule l'état à T0 par propagation avec
le modèle de Pandora (provenance « dérivé »).

### 3.2 Règle recommandée

| Élément | Règle |
|---|---|
| Époques des astéroïdes | **Une par an, le 2 juillet à 00:00 TDB** (milieu d'année), de 1976 à 2076 : 101 époques `E_Y`. Toute date T0 de l'année Y (EF-01 : 1976-01-01 à 2076-12-31) est à `|T0 − E_Y| ≤ 183 j` de l'époque de son année |
| Époques des comètes | **Tous les 32 j** (= `dt_max` des masses-tests), origine fixée : `t_k = 1976-01-17 00:00 TDB + 32 k j` (JD 2442794,5 + 32 k), k = 0 … 1152 (dernière : 2076-12-21). La première est à 16 j du début de plage, la dernière à 10 j de la fin : `|T0 − t_k| ≤ 16 j` partout |
| **Fenêtres de rencontre** (tous les objets) | Pour chaque rencontre de l'objet à moins de **0,05 au** d'une planète, de la Lune ou d'un astéroïde, listée par l'API de rencontres proches du JPL (`cad.api`, `body=ALL`, `neo=false`, 1976-01-01 à 2077-01-01) : états Horizons **journaliers** de `⌊t_ca⌋ − 1 j` à `⌈t_ca⌉ + 1 j` (00:00 TDB). Rencontres à moins de 2 j l'une de l'autre : une seule fenêtre (p. ex. Apophis, Terre le 2029-04-13 puis Lune le 2029-04-14) |
| Choix de l'époque de départ | Si T0 est un jour d'une fenêtre : état Horizons de ce jour, à 00:00 TDB (l'ancre de grille, dernier nœud ≤ T0), **sans propagation jusqu'à l'ancre** ; la région intègre ensuite de l'ancre à T0, moins d'un jour vers l'avant. Ce trajet peut traverser la rencontre : p. ex. Apophis, T0 = 2029-04-13 après le périgée (21:46, 0,000 254 au, `cad.api`), l'état part de 00:00 et passe le périgée. Cas exclu de `TOL-38` et `TOL-39`, couvert par `TOL-48`, domaine **intra-jour, sens avant** (§ 4 ; mesuré 0,58 km, § 3.3). Sinon : l'époque stockée la plus proche de T0 **située du même côté que T0 de toute fenêtre** (aucune propagation ne traverse une rencontre) ; les bords de fenêtre sont des époques stockées. L'écart reste ≤ 183 j (astéroïdes) ou ≤ 16 j (comètes) |
| Fichiers annuels | Le fichier de l'année Y contient tout ce qu'une date T0 de Y peut demander : `E_Y` ; pour les comètes, les époques `t_k` de Y **plus l'époque précédant le 1er janvier et celle suivant le 31 décembre** (époques de bord) ; les fenêtres qui touchent Y ; `E_{Y−1}` ou `E_{Y+1}` pour un objet dont une fenêtre de Y impose de partir de l'année voisine |
| Contenu | Vecteurs Horizons [HZ] (barycentriques, ICRF, géométriques, TDB, km et km s⁻¹ convertis en SI), source déclarée par objet (« JPL#… ») et date d'extraction, comme pour les corps massifs (EF-01) |
| Propagation à T0 | Au démarrage ou au saut de date : intégrer les corps massifs depuis leur état Horizons à l'époque de départ (c'est un jour de leur grille journalière) et les masses-tests depuis cette époque, avec le schéma de production ([masses-tests-pas-decouples.md](masses-tests-pas-decouples.md)), en avant ou en arrière jusqu'à T0. Puis démarrer la scène avec l'état Horizons des corps massifs à T0 (EF-01, `TOL-31`) et l'état dérivé des masses-tests. Les masses-tests de départs différents sont propagées par groupes d'époque de départ. **Mise en œuvre (lot P3, `world::region::testmass_start`)** : les corps massifs sont intégrés vers l'avant depuis leur état Horizons au nœud le plus ancien de l'intervalle (l'IAS15 massif n'a pas de temps négatif) ; pour une époque de départ postérieure à la cible, les masses-tests sont rétropropagées sur les polynômes de ce massif (pas négatifs sur la grille prolongée vers le passé, CA-12) ; l'état dérivé est donné à l'ancre `grid_epoch` (nœud ≤ T0), puis la région l'intègre jusqu'à T0 avec le massif. Fermeture § 3.4 mesurée sur l'échantillon (3 années, 188 propagations avant et arrière) : sans force non gravitationnelle 0,80 km au pire (3122, arrière, 365 j) pour `TOL-40` = 3 km ; avec paramètres non gravitationnels `TOL-39` vérifié (index version 3, recette 2 : A1, A2, A3, AMRAT, DT, ALN, NK, NM, NN, R0 d'Horizons ; `r_min` sur la sortie dense) : Apophis 3,27 km pour 19,7 km, 1P 127,6 km pour 372,5 km, 2P 66,3 km pour 247,7 km. Pour une époque antérieure à l'ancre, le massif de la propagation diffère à l'ancre de celui de la scène par l'erreur de propagation massive du § 3.3 (planètes ≤ 0,16 km, Lune ≤ 12,2 km sur 183 j) : effet négligeable hors fenêtre (revue astrophysicist 2026-10-29, [masses-tests-pas-decouples.md § 8.1](masses-tests-pas-decouples.md#81-revue-de-lastrophysicist-2026-10-29)). |
| Provenance | Provenance de l'**état** (`state_provenance`, [ADR-0012](../adr/0012-provenance-par-grandeur.md)) : « Horizons (époque E, source JPL#…) » (`Real`) si l'ancre de grille = E ; sinon « dérivé de Horizons (époque E) par propagation Pandora sur ancre − E » (`Derived`). Le test porte sur l'ancre, pas sur T0 (`DerivedTestMass::exact`, `StartEpoch::is_exact`) : un `Real` peut donc accompagner un T0 hors nœud ; l'intégration de l'ancre à T0 est couverte par le badge de modèle (`SelectedState.model`, badge « dérivé », ADR-0012). L'**objet** du catalogue reste `Real` à tout instant (`provenance`, `solar_build.rs`) : seul son état peut être `Derived`. L'époque E et la source sont portées par `DerivedInput::SourceState` (ADR-0020) ; l'ancre du libellé est `SelectedState.state_anchor_tdb_s`, et `ancre − E` est signé (E postérieur à l'ancre en rétropropagation). |
| Volume (option B) | Astéroïdes : 9 399 × 101 × 48 o = 45,6 Mo ; comètes : 601 × 1 153 × 48 o = 33,3 Mo, plus les époques de bord dupliquées (≤ 2 par comète et par fichier : ≤ 5,8 Mo) ; fenêtres : ≤ 3 737 rencontres × ~4 états × 48 o ≤ 0,7 Mo, et `E_{Y±1}` dupliquées ≤ 0,4 Mo. **Total ≤ 86 Mo** (contre 17,7 Go) |

Comptage des rencontres (requête `cad.api` du 2026-10-21, version 1.5) : **3 737 rencontres à moins de 0,05 au pour
1 433 astéroïdes numérotés** de 1976 à 2077 (Terre 1 294, Vénus 905, Mercure 790, Mars 676, Lune 57, Vesta 5, Hygiea 3,
Cérès 2, Eunomia 2, Jupiter 2, Thisbe 1) ; 30 rencontres pour 24 comètes P numérotées. C'est une borne haute : seule
une partie de ces objets est dans la liste du § 2 (le build compte les siennes). `cad.api` ne liste pas toutes les
paires astéroïde–astéroïde : le contrôle de fermeture du § 3.4 couvre les rencontres qu'elle omet.

### 3.3 Mesure de l'erreur de la propagation (2026-10-20 et 2026-10-21)

Configuration : REBOUND 5.2.2, IAS15 ε = 10⁻⁹, SI, Newton des 14 corps EF-02 (GM de [constantes.md](constantes.md#gm-dynamique--source-de440--astro))
+ 1PN du Soleil avec réaction sur le Soleil (formule de [modele-dynamique.md](modele-dynamique.md#correction-post-newtonienne-1pn-du-soleil)),
masses-tests sans masse. État initial Horizons à l'époque E (corps massifs et masses-tests), propagation vers
E − 182 j et E + 183 j (pire cas du § 3.2), ± 45 j, ± 16 j, et + 365 j / + 32 j (fermeture, § 3.4) ; écart de position
à l'état Horizons de la date d'arrivée. Échantillon : 31 objets (7 géocroiseurs, 8 de la ceinture principale,
2 Troyens, 2 Centaures, 4 transneptuniens, 8 comètes). Époques E : 1976-07-02, 2026-07-02, 2076-07-02. Scripts de
session (non versionnés, consigne d'écriture limitée à `docs/physics/` ; à verser dans `tools/physics-lab/`).

Écart maximal `|Δr|` (km) sur les trois époques et les deux sens :

| Classe | Objets | Δt ≤ 183 j | Δt ≤ 46 j | Δt ≤ 16 j | Fermeture 365 j | Fermeture 32 j |
|---|---|---|---|---|---|---|
| Astéroïdes sans paramètre non gravitationnel | 433, 65803, 1036, 3, 10, 15, 52, 87, 511, 704, 588, 624, 2060, 10199, 50000, 90377, 136108, 136199 | **0,213** (10 Hygiea, 2026) | 0,007 | 0,0007 | **0,71** (Hygiea, 2026) | — |
| Astéroïdes avec A1/A2 (Yarkovsky) | 99942 Apophis, 4179 Toutatis, 3200 Phaethon, 1566 Icarus | **1,91** (Apophis, 1976) | 0,10 | 0,010 | 1,68 (Apophis) | — |
| 101955 Bennu (Horizons : SPK de mission `ORX_merged_DE424`, **exclu**, § 3.4) | — | 1,73 (1976), **776 (2026)**, 2,24 (2076) | 44 (2026) | 5,0 (2026) | — | — |
| Comètes loin du périhélie | 1P, 9P, 29P, 46P, 103P | 0,077 (9P) | 0,005 | 0,001 | — | 0,003 |
| Comètes au voisinage du périhélie | 67P (1976), 2P (2076), 19P (2076), 2P (2026) | **1 390** (67P, 1976) ; 626 (19P) ; 460 (2P) | 86 (2P) | **8,97** (67P) | — | **37,0** (2P, 2076) ; 34,3 (67P, 1976) |
| Corps massifs, pour mémoire | Lune (pire) ; planètes ≤ 0,16 ; Soleil ≤ 0,011 | 12,2 | 3,3 | 1,3 | 17,9 | — |

**Rencontre proche : 99942 Apophis, survol de la Terre du 2029-04-13 à 0,000 254 au** (`cad.api`), mesuré le
2026-10-21 avec la même configuration :

| Propagation | Traverse la rencontre ? | `|Δr|` |
|---|---|---|
| `E_2029` (2029-07-02) → 2029-01-01 (− 182 j) | Oui | **794 km** |
| `E_2028` (2028-07-02) → `E_2029` (+ 365 j, fermeture) | Oui | **910 km** |
| 2029-04-21 → 2029-01-01 (− 111 j) | Oui | 539 km |
| Bord de fenêtre 2029-04-12 → 2029-01-01 (− 101 j) | Non | 0,44 km |
| Bord de fenêtre 2029-04-16 → `E_2029` (+ 77 j) | Non | 0,30 km |
| Bord de fenêtre → jour voisin dans la fenêtre (± 1 j) | Non | 0,25 m (04-12 → 04-13) ; 0,65 m (04-13 → 04-12) ; 0,38 m (04-15 → 04-16) ; 0,18 m (04-16 → 04-15) |
| 2029-04-05 → 2029-01-01 (− 95 j) ; 2029-04-21 → `E_2029` (+ 71 j) | Non | 0,37 km ; 0,25 km |
| Jours de fenêtre 04-13 → 04-14, 00:00 TDB (2026-11-04) | Oui, périgée Terre 04-13 21:46 | **avant 580 m** ; arrière 4 437 m |
| Jours de fenêtre 04-14 → 04-15, 00:00 TDB (2026-11-04) | Oui, passage Lune 04-14 14:32 (0,000 642 au, `cad.api`) ; 2 h après le périgée au départ | avant 397 m ; arrière 26 m |

Lecture :

- L'erreur des astéroïdes sans force non gravitationnelle vient des perturbateurs absents (Hygiea, 87 Sylvia, 52 Europa
  font partie des 16 perturbateurs SB441-N16 d'Horizons, ou en subissent le plus) ; elle croît comme ~Δt³ (0,0007 → 0,007
  → 0,21 km). **Marge contre le seuil d'alors de `TOL-38` (1 km) : 4,7.** Fermeture sur 365 j : 0,71 km, **marge de `TOL-40` (3 km) : 4,2** (échantillon, 14 corps ; jeu complet : § 4).
- Une rencontre proche traversée amplifie l'écart d'un facteur ~2 000 (Apophis : 794 km au lieu de 0,44 km). Sans les
  fenêtres, `TOL-38` et `TOL-39` ne sont pas garanties pour les 976 PHA ; avec elles, Apophis 2029 revient à 0,44 km,
  dans la classe Yarkovsky, hors jours de fenêtre (lignes suivantes).
- **Jour à jour dans les fenêtres** (2026-11-04, revue P4b, reproduit par l'astrophysicist : `propagate_test_masses` du
  commit `615bbc8`, sonde Rust hors dépôt, entre états stockés de l'échantillon, 31 paires d'un jour : Apophis 13,
  65803 Didymos 9, 3122 Florence 6, 2P 3). Hors des deux paires d'Apophis du tableau, astéroïdes ≤ 0,65 m (le « 0,25 m »
  ne vaut que hors périgée). 2P, 2013-11-17 à 20 (Mercure à 0,025 au, `cad.api`) : 73 à 80 m dans les deux sens, cohérent
  avec le dégazage non modélisé (`½ |A| g(r) Δt²` ≈ 80 m pour 1 j à r ≈ 0,34 au, données de `TOL-39`).
- Asymétrie de la paire du périgée : l'écart naît près du périgée puis croît avec la durée parcourue ensuite, 21,8 h en
  arrière contre 2,2 h en avant (écart de vitesse apparent 5,7 et 7,2 cm/s : 4 437 m / 21,8 h ; 580 m / 2,2 h). Cause
  supposée : l'aplatissement terrestre, absent du modèle ; hypothèse **NON VÉRIFIÉE**, aucune mesure dédiée.
- Comètes : l'erreur est dominée par le dégazage non modélisé au périhélie. La borne `½ |A| g(r_min) Δt²` de `TOL-39`
  vaut 1 600 km pour 67P sur 182 j (mesuré 1 390 km) et 49 km sur 32 j (mesuré 34 km) : l'ordre de grandeur est juste,
  la marge 3 couvre le reste.
- Bennu : la trajectoire servie par Horizons en 2026 n'est pas cohérente avec DE441 sur l'intervalle (1,7 km en 1976,
  2,2 km en 2076 par le même calcul) ; c'est un défaut de la donnée, d'où la règle d'exclusion du § 3.4.

### 3.4 Contrôles au build (obligatoires)

1. **Source** : tout objet dont Horizons ne déclare pas une source « JPL#… » est **exclu** et remplacé par le suivant
   de sa population (§ 2), remplacement consigné. Vérifié le 2026-10-21 sur les cibles de mission : seul **101955 Bennu**
   est concerné (`ORX_merged_DE424`) ; il est remplacé par le PHA suivant dans l'ordre du § 2. Sources JPL# relevées :
   65803 Didymos JPL#240, 25143 Itokawa JPL#237, 162173 Ryugu JPL#270, 433 Eros JPL#659, 152830 Dinkinesh JPL#23,
   486958 Arrokoth JPL#3, 52246 Donaldjohanson JPL#22, 2867 Steins JPL#97, 21 Lutetia JPL#146, 951 Gaspra JPL#162,
   243 Ida JPL#191, 253 Mathilde JPL#250, 5535 Annefrank JPL#150, 9969 Braille JPL#87, 4179 Toutatis JPL#726,
   99942 Apophis JPL#220, 3200 Phaethon JPL#1023 ; comètes 1P JPL#75, 9P JPL#K284/2, 19P JPL#K283/1, 21P JPL#K253/4,
   26P JPL#K234/25, 46P JPL#K243/4, 67P JPL#K284/1, 81P JPL#K222/37, 103P JPL#K233/5 (requêtes Horizons à l'époque
   2026-07-02 ; la source peut changer avec la date, d'où le contrôle à chaque extraction).
2. **Fermeture sur le modèle de référence à 27 corps** (D59, sans requête Horizons supplémentaire ; [validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59)) : pour **chaque** objet et **chaque** paire d'époques stockées
   consécutives qui ne sont pas séparées par une fenêtre de rencontre (astéroïdes : `E_Y → E_{Y+1}` ou bord de fenêtre ;
   comètes : `t_k → t_{k+1}`), propager l'état de la première époque jusqu'à la seconde et comparer à l'état stocké.
   Seuils : `TOL-40` (sans paramètre non gravitationnel), `TOL-39` avec `Δt` = longueur de l'intervalle (avec). Une
   fermeture qui échoue signale une rencontre non listée ou une donnée incohérente : l'intervalle est **coupé en deux**
   par une époque Horizons supplémentaire (au plus 4 coupes, soit ≥ ~23 j) ; si l'échec persiste, l'objet est remplacé
   (sans paramètre non gravitationnel) ou signalé (avec). **Depuis D59, seule la fermeture de référence déclenche cette règle.** Sur le modèle de production à 14 corps, 2 863 propagations dépassent sur 1 506 objets, à 97 % à cause des 13 perturbateurs SB441-N16 absents ([arbitrage-ca26-fermeture.md](arbitrage-ca26-fermeture.md)) : ce n'est pas un défaut de la donnée, cet écart est rapporté par `TOL-40b`, sans coupe ni remplacement. Coût : ~10⁴ objets × 100 ans propagés, soit l'équivalent de
   100 années simulées de la scène de référence (minutes, pas d'appel réseau).
3. Contrôle de cohérence des fenêtres, **sens avant seulement** : pour chaque paire de jours consécutifs d'une fenêtre,
   l'état du second jour doit être retrouvé par propagation d'un jour vers l'avant depuis le premier, à mieux que le seuil
   `TOL-48` (domaine intra-jour, § 4). Mesuré sur Apophis 2029 : 580 m (04-13 → 04-14, périgée), 397 m (04-14 → 04-15) ; autres
   paires de la fenêtre ≤ 0,38 m en avant (§ 3.3 ; le « 0,25 m » antérieur ne vaut que hors périgée). **Choix** : le
   contrôle est limité au sens avant et la paire du périgée reste contrôlée. Raisons : (a) le sens avant est le seul que
   le produit emploie dans une fenêtre (de l'ancre 00:00 à T0, § 3.2 ; une propagation arrière ne part d'un bord que vers
   l'extérieur) ; (b) exclure la paire retirerait le seul cas qui exerce ce domaine ; (c) le sens arrière (4 437 m, au-delà
   des 3 km de `TOL-40`) mesure 21,8 h de dérive après le périgée, pas un défaut de la donnée. Tout jour d'une fenêtre
   reste vérifié, comme départ ou comme arrivée d'une paire. Un échec est signalé : pas de coupe possible, la maille est
   déjà le jour.

### 3.5 Options (décision owner : compromis réalisme / volume)

Toutes les options B à D incluent les fenêtres de rencontre et les contrôles du § 3.4 (sans eux, l'erreur près d'une
rencontre traversée atteint ~800 km, mesuré sur Apophis 2029). Volumes calculés à 48 o par état.

| Option | Volume | Erreur maximale à T0 (mesurée, § 3.3) | Coût de propagation au démarrage | Recommandation |
|---|---|---|---|---|
| A. Grille journalière pour tous | 17,7 Go | 0 (Horizons) | Nul | Rejeter (K5) |
| **B. Annuelle (astéroïdes) + 32 j (comètes) + fenêtres** | **≤ 86 Mo** | Échantillon de 31 objets : astéroïdes sans force non gravitationnelle 0,21 km ; Yarkovsky 1,9 km ; Apophis 2029 0,44 km (T0 dans un jour de fenêtre : 0,58 km, `TOL-48`, § 4) ; comètes 9,0 km. **Jeu complet, mesuré le 2026-11-04 : astéroïdes médiane 0,017 km, p99,9 1,53 km, max 64,1 km ; comètes jusqu'à ~14 000 km (205P-B)**, [arbitrage-ca26-fermeture.md § 3.1](arbitrage-ca26-fermeture.md#31-écart-réel-en-production-sur-full) | 10⁴ masses-tests sur ≤ 183 j (comètes ≤ 16 j) ; ordre de grandeur ≤ 0,5 s d'après le prototype TS (~1 s par an simulé en mode B), **à mesurer en P3** contre ENF-03 (≤ 5 s) | **Recommandée** |
| C. Annuelle pour tous + fenêtres | ≤ 50 Mo (48,5 + 1,1) | Comètes jusqu'à 1 390 km (67P, périhélie de 1976) ; astéroïdes comme B | Comme B, comètes ≤ 183 j | Si ~36 Mo comptent plus que l'exactitude des comètes au périhélie |
| D. Mensuelle (30,4 j) pour tous + fenêtres | ~592 Mo (582 + bords 9,7 + fenêtres) | Astéroïdes ≤ 0,01 km (Apophis, ≤ 16 j) ; comètes 9,0 km | ≤ 16 j, ~12 fois moins qu'en B | Seulement si le démarrage mesuré en B dépasse ENF-03 |

Ce que la règle ignore : l'état dérivé hérite de l'erreur de modèle de Pandora (perturbateurs absents : Horizons
utilise 16 astéroïdes perturbateurs SB441-N16, Pandora 3 ; forces non gravitationnelles ; aplatissement des planètes)
sur au plus 183 j (astéroïdes) ou 16 j (comètes). Au-delà de T0, la simulation diverge de la réalité au même rythme que
toute simulation Pandora (`TOL-05` pour les petits corps) ; en particulier, la simulation elle-même traverse les
rencontres proches avec l'erreur de modèle mesurée ci-dessus (Apophis 2029 : ~800 km après le survol).

### 3.6 Chemin d'intégration Horizons (mesuré le 2026-10-28)

Mécanisme et mesures : [validation.md § Extraction Horizons](validation.md#extraction-horizons) (paragraphe
« Mécanisme »). Horizons intègre un petit corps depuis l'époque de sa solution `E_sol` jusqu'à la **première** date de la
requête, puis en avant. Une requête qui commence avant `E_sol` ajoute un aller-retour, et une rencontre traversée en avant
après cet aller-retour l'amplifie (Apophis : 222 km le 2029-07-02, 50 046 km en 2076 dans les données P2, contre
Horizons direct). L'état stocké doit être celui de la requête directe à `±` quelques dizaines de mètres.

**Règle d'extraction** (lire `E_sol` dans l'en-tête Horizons, ligne `EPOCH=`) :

1. **Jambe avant** : toutes les dates `≥ E_sol` (grille, jours de fenêtre) dans des requêtes dont la première date est
   `≥ E_sol` ; résultat identique au bit près à la requête directe.
2. **Jambe arrière** : les dates `< E_sol` découpées en **segments qui ne contiennent aucune rencontre** (bornes : les
   fenêtres) ; une requête par segment et une par fenêtre, chacune commençant à sa première date. Le chemin
   `E_sol → début du segment` est la trajectoire directe ; l'aller-retour restant ne traverse aucune rencontre (biais
   attendu ≤ ~0,5 km, mesuré 0,52 km sur 45 ans pour Apophis 2028 et 0,09 km pour Didymos ; jours de fenêtre 40–60 m). **Sous-estimé : jusqu'à 8,8 km mesurés sur `full/` (244P), [arbitrage-ca26-fermeture.md § 2.3](arbitrage-ca26-fermeture.md#23-les-cas-restés-inexpliqués).** **Exception (D59, R3)** : 6 objets, 244P, 345P, 360P, 321P, 5786 et 242643, ont leurs dates antérieures à `E_sol` re-requêtées **une par requête**, jours de fenêtre compris, ce qui retire l'aller-retour ; solutions inchangées. Mécanisme : `DIRECT_BACK_LEG` dans `tools/data/testmasses.py`, qui arrête l'extraction si la solution d'un de ces objets change. 137052, re-résolu par JPL, n'en fait pas partie (`TOL-39`).
3. Coût (mesuré le 2026-10-28 avec `tools/data/`, [ADR-0019](../adr/0019-masses-tests-binaire-f64-hors-git.md)) : 3 requêtes par objet sans rencontre (une requête d'une date qui lit `E_sol` et le drapeau dans l'en-tête, jambe avant, jambe arrière), 2 pour une comète dont `E_sol` précède 1976, +1 par fenêtre ; un objet avec fenêtre n'a pas de requête de sonde (l'en-tête vient de sa première requête de fenêtre). Échantillon : 50 requêtes pour 16 des 18 objets, soit 3,1 par objet. Latence mesurée : 1,16 à 2,41 s par requête (moyenne 1,67 s sur 8 requêtes séquentielles de 1 à 653 dates), donc au-dessus de la cadence de 1 s : le débit est celui du serveur. Extraction des 10 000 objets : ≈ 31 000 requêtes (29 000 à 35 000, selon la part d'objets à rencontres), soit **≈ 14 h** (9 à 23 h avec 1,2 à 2,4 s par requête). Prédire `E_sol` pour supprimer aussi la sonde des autres objets est impossible : l'époque de l'orbite dans SBDB (2461200.5 le 2026-10-28 pour 99942, 433, 15 et 911) n'est pas celle de la solution qu'utilise Horizons (2459215.5, 2453311.5, 2457933.5, 2458516.5).
4. Le contrôle de fermeture (§ 3.4 point 2) détecte une violation : sur Apophis P2, `bord de fenêtre 2029-04-16 → E_2029`
   s'écarte de ~222 km de l'état stocké. Un objet sans paramètre non gravitationnel remplacé pour cette cause serait une
   perte injustifiée : la règle 1–2 doit précéder la fermeture.

**Drapeau non gravitationnel** : la source du drapeau est l'**en-tête Horizons** de la solution utilisée (bloc
« Asteroid non-gravitational force model » : `AMRAT`, `A1`, `A2`, `A3` ; bloc des comètes), déjà reçu à chaque requête :
drapeau vrai si l'un est non nul. [SBQ] ne connaît pas `AMRAT` (« invalid field specified: 'AMRAT' », 2026-10-28) ; un
objet à `AMRAT` seul serait étiqueté sans force non gravitationnelle (`TOL-38`/`TOL-40` au lieu de `TOL-39`, mention
EF-44 absente). Ordre de grandeur : pression de radiation `a = AMRAT × 1361 W m⁻² / c × (1 au / r)²`, soit
`4,5 × 10⁻¹⁰ m s⁻²` pour `AMRAT = 10⁻⁴ m² kg⁻¹` à 1 au, `½ a Δt²` = 56 km à 183 j (coefficient de réflexion de la
convention Horizons **NON VÉRIFIÉ**). Ces objets sont de petits NEA (H élevé) peu probables dans une liste triée par H
croissant ; la fermeture les détecterait. `TOL-39` ne couvre pas encore `AMRAT` (à étendre si un tel objet entre dans la
liste).

## 4. Tolérances

`TOL-38`, `TOL-39`, `TOL-40`, `TOL-40b` et `TOL-48` sont définis dans [tolerances.md](tolerances.md#corps-étoiles-repères-temps), version D59 ; protocole :
[validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59) ; texte produit : [precision-annoncee.md](precision-annoncee.md). Le domaine de
`TOL-38` et `TOL-39` exclut toute rencontre traversée ; le cas suivant relève de `TOL-48`.

**`TOL-48` : domaine intra-jour, sens avant** (astrophysicist, 2026-11-04 ; protocole :
[validation.md](validation.md#domaine-intra-jour-des-masses-tests)) :

| Élément | Valeur |
|---|---|
| Objet du contrôle | Masse-test dont T0 tombe dans un jour de fenêtre : intégration de moins d'un jour depuis l'état Horizons de 00:00, vers l'avant, à travers la rencontre le cas échéant |
| Grandeur | `|Δr|` entre l'état stocké du jour suivant et la propagation d'un jour vers l'avant depuis le jour de T0 |
| Seuil `TOL-48` | **1 km** ; avec paramètres non gravitationnels, le terme de `TOL-39` s'ajoute (`1 km + 3 × ½ |A| g(r_min) Δt²`, `Δt` = 1 j) |
| Mesuré | **0,58 km** au pire (Apophis, 04-13 → 04-14, 2026-11-04), marge 1,7 ; les 7 181 paires de `full/` ([arbitrage § 1](arbitrage-ca26-fermeture.md#1-constat)), à l'origine 31 paires de l'échantillon (§ 3.3) |
| Hors domaine | Le sens arrière (4 437 m, aucun usage produit). L'instant T0 lui-même : seuls les nœuds de 00:00 sont stockés, l'écart à une heure intermédiaire n'est pas mesuré |

## 5. Exigences et tests

| Test | Contrôle | Seuil |
|---|---|---|
| CA-25 (volet masses-tests) | Liste figée : 10 000 objets, composition du § 2, date de requête et version [SBQ] consignées ; source Horizons et date d'extraction par objet | Égalité |
| Source des états | § 3.4 point 1 : aucune source autre que « JPL#… » dans les données ; 101955 Bennu absent | Égalité |
| Fermeture | § 3.4 point 2 : tous les objets, toutes les paires d'époques consécutives hors fenêtre | `TOL-40`, `TOL-39` sur le modèle de référence (D59) ; écart de production rapporté par `TOL-40b` |
| Fenêtres de rencontre | Chaque rencontre `cad.api` < 0,05 au d'un objet de la liste a sa fenêtre ; Apophis : T0 = 2029-01-01, état dérivé depuis le bord 2029-04-12 et non depuis `E_2029` | Présence ; `TOL-39` |
| Cohérence des fenêtres | § 3.4 point 3 : toutes les paires de jours de fenêtre, sens avant | `TOL-48` |
| Exactitude des états dérivés (découpage retenu le 2026-11-04) | Comme § 3.3, contre Horizons, 3 époques, dont Apophis 2029. **Deux niveaux** : les 18 objets de l'échantillon dans `nextest` (2P par fermeture contre l'état stocké, O-2) ; au moins 30 objets sur `full/` en test `--ignored`. La **fermeture § 3.4 sur tous les objets et toutes les paires** (ligne Fermeture) et le **recensement de `TOL-38`** ([validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59)) sont obligatoires avant de déclarer CA-26 ; les deux niveaux ne les remplacent pas | `TOL-38`, `TOL-39` |
| Déterminisme de l'état dérivé | Deux chargements de la même date T0 : états des masses-tests identiques | Bit à bit (ENF-08) |
| Mention non gravitationnelle | Panneau d'une comète (p. ex. 1P) et d'Apophis : mention du § 2.1 présente ; absente pour 433 Eros | Revue |

## 6. Points ouverts

| # | Sujet | Proposition |
|---|---|---|
| O-1 | ~~Bennu, sources non JPL#~~ | **Tranché le 2026-10-21** : exclusion au build et remplacement (§ 3.4 point 1). Pour mémoire, `DES=2101955;`, `2101955` et `Bennu;` renvoient tous `ORX_merged_DE424` |
| O-5 | Rencontres plus lointaines que 0,05 au avec Jupiter (sphère de Hill ~0,35 au ; 672 passages à moins de 1 au pour 359 comètes numérotées et 425 pour 261 astéroïdes numérotés, `cad.api`, 1976–2077) | Non mesuré. Les comètes ont des époques tous les 32 j ; pour les astéroïdes, la fermeture (§ 3.4) détecte un écart et coupe l'intervalle. Mesure sur un Hilda ou un Troyen proche de Jupiter à faire en P2 |
| O-2 | ~~Comètes loin de l'apparition de leur solution `CAP`~~ | **Fermé le 2026-10-28 (lot P2)** : `CAP;` renvoie la même solution pour toute date demandée (67P : `JPL#K284/1` à 1976 et à 2026, 1P : `JPL#75`) ; la solution est celle de l'apparition retenue par Horizons à la date de la requête, pas à la date de l'éphéméride. `CAP<AAAA;` est accepté (documenté par le manuel Horizons : « return last apparition before given integer year », vérifié par l'astrophysicist le 2026-10-28) mais rend la source `DASTCOM`, exclue par le § 3.4 point 1 (67P 1976 : 18 000 km d'écart entre `CAP;` et `CAP<1980;`). **Règle : `DES=<désignation>;CAP;`, une seule solution par comète pour toutes les époques, source « JPL#K… » consignée par objet**. Limite (astrophysicist) : `TOL-39` borne la propagation Pandora contre l'état stocké, **pas** l'écart entre l'état stocké et la comète réelle ; loin de l'apparition de la solution, l'état stocké extrapole un modèle non gravitationnel ajusté sur une autre apparition et peut s'écarter de la réalité de ~10⁴ km (ordre de grandeur donné par l'écart `CAP;` / `CAP<1980;` sur 67P en 1976, borne de l'incertitude et non mesure de l'erreur). **Mesure (2026-11-04)** : 2P, jeu stocké `JPL#K273/24` (extrait le 2026-10-28) contre Horizons `JPL#K273/26` (re-solution JPL du 2026-11-03, `soln_date` de [SBDB], `E_sol` JD 2460540,5) : 199 km le 2026-06-03, 21 732 km le 2076-12-21 ; sur les 1 153 nœuds de la grille 32 j : 22 km au mieux (2017-01-17), médiane 2 986 km, 71 678 km au pire (2073-04-17). Une re-solution déplace donc l'état de 2P de bien plus que la borne `TOL-39` (247,7 km, § 3.2) : **`TOL-39` ne borne pas la distance à la comète réelle**, et l'écart entre solutions n'est qu'un indicateur de cette distance, pas sa mesure. **Conduite retenue** : 2P est exclue de la fixture Horizons directe ; elle est contrôlée par fermeture contre l'état stocké, tant que le jeu reste en `K273/24`. Le panneau d'une comète porte la mention EF-44 ; la date de la solution est consignée |
| O-3 | Masse estimée (relation diamètre–H–albédo, albédo et densité par défaut) | À sourcer par l'astrophysicist avant P2 (sans effet sur les trajectoires) |
| O-4 | Limites de l'API Horizons | **Mesuré le 2026-10-28 (lot P2)** sur ~250 requêtes séquentielles à 1 s d'intervalle (aucune réponse 429 ni 5xx) : une requête `START/STOP/STEP` de 36 891 lignes dure ~7 s ; `TLIST` est **tronqué sans erreur à 80 époques** (101 demandées, 80 renvoyées, malgré les 10 000 annoncés par la documentation) et une URL de 11,8 ko est refusée (HTTP 414). **Règles** : `TLIST` ≤ 80 époques avec vérification des lignes reçues ; grille régulière par `STEP_SIZE` (`1 y` donne exactement les 2 juillet, `32 d` la grille des comètes) ; requêtes séquentielles ≤ 1/s. Coût estimé de la liste complète : ~11 500 requêtes, 3,5 à 6 h |
