# Arbitrage CA-26 : fermeture des masses-tests sur le jeu complet

_Version : 2026-11-04. Propriétaire : `astrophysicist`. Statut : **tranché par l'owner le 2026-11-04 (D59)** : R + E + D, ajout des 13
perturbateurs redemandé à CA-80. Les seuils du § 6 sont reportés dans [tolerances.md](tolerances.md) (version D59), le texte produit est
[precision-annoncee.md](precision-annoncee.md). **Mis à jour après le lot CA-26** : D60, R3 faite, remesure dans `measurements/p4b/ca26-d60-closure-full-travail-f6f77f6.log` ; sauf mention, les
mesures ci-dessous restent celles de l'arbitrage. Mesures faites sur le commit
`8e6481c`, dans une copie hors dépôt du code, jeu `data/testmasses/full/` (10 000 objets, 101 années), sur le PC de référence
(D18, Ryzen 5 5500). Scripts de session non versionnés (§ 9)._

## 1. Constat

La fermeture § 3.4 de [masses-tests-donnees.md](masses-tests-donnees.md#34-contrôles-au-build-obligatoires), exécutée pour la
première fois sur tout le jeu, dépasse ses seuils dans **2 863 propagations sur 3 238 549, pour 1 506 objets** (`TOL-40` :
2 632 propagations, 1 435 objets ; `TOL-39` : 231, 71 objets). `TOL-48` passe sur les 7 181 paires (0,58 km au pire).

Mesures de qa-engineer vérifiées : la sonde rejoue la fermeture et redonne **la même empreinte SHA-256** (`25921a5c…`). Les
effectifs par rapport sont exacts, tous seuils confondus : 834 propagations à rapport ≥ 2, 158 à ≥ 5, 40 à ≥ 10, 12 à ≥ 20.

**En une phrase** : le modèle est bon pour ce qu'il contient, mais il lui manque 13 gros astéroïdes que JPL utilise. Une
rencontre avec l'un d'eux décale un petit corps de quelques kilomètres à 150 km par an. Le seuil de 3 km avait été calibré sur
18 objets qui n'avaient pas fait de telle rencontre. Trois défauts mineurs indépendants s'y ajoutent.

## 2. Cause (mesurée, pas déduite)

### 2.1 Liste réelle des perturbateurs de JPL

**SB441-N16**, 16 corps : 1 Cérès, 2 Pallas, 3 Junon, 4 Vesta, 7 Iris, 10 Hygiea, 15 Eunomia, 16 Psyché, 31 Euphrosyne,
52 Europa, 65 Cybèle, 87 Sylvia, 88 Thisbé, 107 Camilla, 511 Davida, 704 Interamnia. Source double : le mémo JPL
[IOM 392R-21-005] (« the 16 most massive perturbers in the main asteroid belt », table 1 triée par GM) et les identifiants
SPICE lus directement dans `sb441-n16.bsp`. Pandora n'en attire que 3.

La liste « de mémoire » du test de diagnostic **était fausse d'un objet** : elle contenait 324 Bamberga et omettait 7 Iris.

### 2.2 Preuve causale : rejouer avec les 13 perturbateurs manquants

Les 13 corps sont ajoutés au massif (états de `sb441-n16.bsp`, GM de la table 1 du mémo), tout le reste à l'identique. Les 13
objets concernés sortent des masses-tests.

| Grandeur (astéroïdes, sans force non gravitationnelle sauf mention) | 14 corps | 27 corps |
|---|---|---|
| Propagations en dépassement | 2 863 | **88** |
| Objets en dépassement | 1 506 | **29** |
| Propagations à rapport ≥ 5 | 158 | **0** |
| Pire écart, ceinture principale | 151,2 km | **1,24 km** |
| 99,9ᵉ centile de l'écart (tous astéroïdes) | 3,66 km | **0,47 km** |
| Réduction médiane sur les paires qui dépassaient | | **÷ 409** |

Sur les 2 858 propagations comparables (5 concernaient les perturbateurs eux-mêmes), 2 781 repassent sous leur seuil. Exemples :
2005 136,6 → 0,008 km ; 3946 151,2 → 0,010 km ; 8330 108,9 → 0,004 km ; 184266 55,3 → 0,008 km ; 11054 33,7 → 0,034 km.

**Conclusion : oui, l'absence de perturbateurs est la cause principale**, à 97 % des dépassements.

Portée par perturbateur ajouté (par GM décroissant), tous dépassements confondus :

| Corps ajoutés au modèle | Dépassements | Objets | Pire écart astéroïde | p99,9 |
|---|---|---|---|---|
| Aucun (14 corps) | 2 863 | 1 506 | 151 km | 3,66 km |
| + Hygiea | 1 602 | 988 | 137 km | 2,65 km |
| + 3 (Hygiea, Davida, Interamnia) | 1 214 | 749 | 137 km | 2,26 km |
| + 5 (… Europa, Sylvia) | 833 | 514 | 137 km | 1,81 km |
| + 8 (… Eunomia, Junon, Psyché) | 356 | 227 | 52 km | 1,07 km |
| + 10 (… Camilla, Thisbé) | 209 | 125 | 52 km | 0,76 km |
| + 13 (… Iris, Euphrosyne, Cybèle) | 88 | 29 | 10 km | 0,47 km |

Une rencontre rare peut venir d'un petit perturbateur : il n'y a pas de coupe nette, les 13 comptent.

### 2.3 Les cas restés inexpliqués

**5433 (rapport 17,2) : expliqué.** C'était 7 Iris, justement absente de la liste du test : 0,00284 au le 2066-04-12
(`sb441-n16.bsp` contre Horizons). Avec Iris seule ajoutée, 51,7 km → 0,008 km et plus aucun dépassement ; avec 31 ou 65, rien
ne change.

**7P (42 dépassements) : expliquée, ce n'est pas un perturbateur, c'est un défaut de la formule de `TOL-39`.** L'écart ne change
pas à 27 corps. 7P a un dégazage retardé (`DT` = +149,75 j dans l'index, source Horizons) : l'accélération suit `g(r(t − DT))`,
alors que `TOL-39` évalue `g` à la distance actuelle. Quand 7P est à r = 2,07 au après son périhélie, son dégazage est celui de
r = 0,84 au. `½ |A| g Δt²` vaut 10,0 km avec le retard (médiane) contre 0,5 km sans, pour 9,4 km mesurés. Avec `r_min` retardé,
la borne monte à 19,6–41,9 km et **les 42 cas passent** (rapport ≤ 0,31). 29 comètes de l'index ont un `DT` non nul.

**Asymétrie « arrière » : le massif dérive (34 propagations à 27 corps).** Ces cas ne dépassent que dans le sens arrière, surtout
sur des géocroiseurs. Le schéma numérique est hors de cause : à `dt_max` = 2 j et η = 0,1, écarts identiques au
millionième de km. La cause est le massif, intégré depuis `lo` : quand la masse-test démarre de `hi`, la Lune a déjà dérivé de
quelques km (13,5 km à + 1 an, 14 corps, grille Horizons), et ce champ faux agit sur le long bras de levier. Avec le massif recalé
sur la grille Horizons tous les 16 j, 386454 passe de 10,0 à 0,96 km, 506491 de 7,7 à 0,26 km.

**Artefact d'extraction (7 objets, 12 propagations).** Les paires qui encadrent `E_sol` (ou une fenêtre sur la jambe arrière)
relient deux chemins Horizons : direct d'un côté, aller-retour depuis 1976 de l'autre (§ 3.6 de
[masses-tests-donnees.md](masses-tests-donnees.md#36-chemin-dintégration-horizons-mesuré-le-2026-10-28)). L'écart mesuré sur Horizons
entre requête depuis le début du segment et requête directe **reproduit la fermeture** :

| Objet | Aller-retour Horizons à `lo` | Fermeture |
|---|---|---|
| 244P | 8,80 km | 8,80 km |
| 345P | 5,29 km | 5,29 km |
| 360P | 3,37 km | 3,38 km |
| 321P | 1,87 km | 1,87 km |
| 5786 | 4,32 km | 3,90 km (arrière), 5,29 km (avant) |

242643 relève de la même classe d'après sa position (paire fermée par un bord de fenêtre), sans mesure Horizons dédiée. 137052 était classé de
même ; il n'a pas été réécrit (§ 7) et sa cause reste **non établie** (§ 9). Le biais « ≤ ~0,5 km » annoncé au § 3.6 était donc sous-estimé d'un facteur ~18.

### 2.4 Bilan complet

| Étape, cumulée | Dépassements | Objets |
|---|---|---|
| Modèle de production (14 corps) | 2 863 | 1 506 |
| + 13 perturbateurs | 88 | 29 |
| + massif recalé tous les 16 j | 54 | 8 |
| + `TOL-39` avec `DT` | 12 | 7 |
| + 6 objets réécrits (R3, fait) | 1 signalé | 1 (137052) |

Sur ce dernier modèle, hors ces 8 objets : **`TOL-40` 2,42 km au pire (322P), `TOL-39` rapport 0,81**, 2 627 780 propagations. Le
seuil de 3 km est donc **juste et tenu** dès lors que le modèle contient ce qu'Horizons contient.

Ordre de grandeur physique : une rencontre à distance `b` et vitesse relative `v` donne `Δv = 2 GM / (b v)` (impulsion), puis une
dérive le long de l'orbite `Δs ≈ 3 Δv t` (`Δa/a = 2 Δv/v`, `Δn/n = −3/2 Δa/a`). Pour 2005 et 15 Eunomia, `b` = 0,0055 au, `v` ~ 5 km/s
(hypothèse, non mesurée) : Δv ≈ 1 mm/s, Δs ≈ 90 km en un an ; mesuré 137 km.

## 3. Défaut réel ou tolérance mal calibrée ?

**Les deux.** Le modèle omet réellement ces corps, donc l'écart est un vrai écart à JPL. Mais le seuil de 3 km supposait un objet
sans rencontre, et il ne devait détecter que des données fausses. Il mesure en fait le modèle.

### 3.1 Écart réel en production, sur `full/`

Mesure sur le chemin de production (`propagate_test_masses`), au **milieu de chaque paire** (remesure après R3, sans recalage du produit, contre référence recalée : 920 091 milieux, médiane 0,0167, p99 0,353, p99,9 1,530, max 64,10 km, journal ci-dessus) : c'est le pire Δt du § 3.2, soit
≈ 183 j, autour du 1ᵉʳ janvier pour les astéroïdes. Deux sens, 918 435 milieux annuels, 9 186 astéroïdes sans force non
gravitationnelle. Référence : modèle à 27 corps depuis le même état. Contrôle de cette référence : **écart à Horizons ≤ 0,20 km**
sur 20 objets (14 pires + 6 témoins, requêtes directes du 2026-11-04), et chiffres de la sonde reproduits à mieux que 0,2 km.

| Pire des deux sens, 14 corps | Valeur |
|---|---|
| Médiane | **0,017 km** |
| 90ᵉ centile | 0,073 km |
| 99ᵉ centile | **0,35 km** |
| 99,9ᵉ centile | **1,53 km** |
| Maximum | **64,1 km** (2005, T0 = 2064-01-01 ; Horizons direct : 64,10 km) |
| Au-delà de `TOL-38` (1 km) | 1 798 milieux, **0,196 %** ; 1 253 objets au moins une fois en 101 ans |
| Au-delà de 3 km | 315 milieux ; 274 objets |
| Au-delà de 10 km | 31 objets |

**`TOL-38` (1 km) n'est donc pas tenue sur tout le domaine.** La fixture de 50 objets passe parce que ces 0,2 % sont rares, pas parce
que le cas est couvert : elle ne contient aucun objet à sa date de rencontre.

Autres populations : le modèle à 27 corps n'y est pas une référence, car le dégazage et l'effet Yarkovsky manquent. On donne donc
l'écart entre propagations avant et arrière, qui encadre l'erreur entre sa moitié et sa valeur :

| Population | Valeur | Contrôlé par |
|---|---|---|
| Astéroïdes avec paramètres non gravitationnels | Effet perturbateurs : 16,1 km au pire (11054). Écart total médian 0,17 km, p99 2,4 km, max 30 km | `TOL-39` |
| Comètes, milieu de 16 j | Effet perturbateurs ≤ 0,34 km. **Dégazage** : pire écart par comète médian 0,14 km, p90 10,7 km ; 59 comètes > 10 km, 13 > 100 km, 2 > 1 000 km (205P-B 14 044 km, 73P-BT 1 441 km) | `TOL-39` |

Le « comètes 9,0 km » du § 3.5 de [masses-tests-donnees.md](masses-tests-donnees.md#35-options-décision-owner--compromis-réalisme--volume)
venait de l'échantillon de 8 comètes : il est faux sur le jeu complet. Le problème des comètes est le dégazage, connu et affiché
(EF-44), sans lien avec cet arbitrage. `TOL-39` n'a pas de marge informative pour un fragment (borne 797 000 km pour 205P-B).

### 3.2 Ce que voit l'utilisateur

- **À l'écran : rien.** 151 km à 2 au valent 0,10″. Un objet n'a pas de référence visible à côté de lui.
- **Dans un panneau de valeurs** : l'état affiché est marqué « dérivé » (ADR-0012). Une comparaison à la main avec Horizons montrerait
  jusqu'à 64 km à T0.
- **En simulation** : le même effet joue au-delà de T0. Après un an simulé, l'écart à JPL atteint ~150 km sur les pires objets et
  ~1 km au 99ᵉ centile. **C'est la fermeture qui mesure cela**, pas la production à T0.
- **Pour un scénario** : une trajectoire réelle fine (rencontre astéroïde–astéroïde, passage à quelques dizaines de km) n'est pas
  crédible à cette précision pour ces 0,2 % de cas. Un impact sur une planète ne change pas (64 km contre 6 378 km de rayon terrestre).

### 3.3 Ce que vaut la référence

Le chiffre de 150 km est à comparer à l'incertitude réelle, qui est du même ordre pour certains cas :

| Élément | Valeur | Source |
|---|---|---|
| Incertitude formelle sur la distance à la Terre, 3σ | 2005 : 1,1 km (2026), 13 km (2075) ; 3946 : 4,5 / 24 km ; 8330 : 4,7 / 43 km ; 433 : 12 / 13 km | [HZ], quantité 39, 2026-11-04 |
| Idem, après rencontre : 99942 Apophis | 1,4 km (2026), **240 580 km** (2075) | [HZ] |
| Masses publiées des perturbateurs | Hygiea 5,63 km³ s⁻² (DE441) contre 7 (Scholl 1987) ; Interamnia 2,83 contre 5 (Landgraf 1992) ; Camilla 1,44 contre 0,7475 ± 0,0022 (Pajuelo 2018) ; Psyché 1,590 contre 1,601 ± 0,017 (Farnocchia 2024) | [IOM], [SBDB] |
| Déplacement d'un état par une simple re-solution JPL | Astéroïdes médiane 0,15 km, p90 5,1 km, max 187 km (2026) | § 7 |

L'erreur à T0 dépasse l'incertitude formelle 3σ sur les pires objets (64 km contre 13 km pour 2005) : **l'écart n'est pas du bruit**.
Mais la covariance formelle ne compte pas l'incertitude sur les GM. Celle-ci atteint plusieurs dizaines de % sur certaines valeurs
publiées, et l'impulsion d'une rencontre lui est proportionnelle : la « vérité » de ces cas n'est connue qu'à une fraction notable du
déplacement. L'incertitude propre des GM de DE441 est **NON VÉRIFIÉE** (Park et al. 2021 ne la donne pas par objet dans ce que j'ai consulté).

## 4. Options

Effets mesurés sauf mention. Calendrier : **estimation de l'astrophysicist, à confirmer par l'orchestrateur**.

### Socle R : corriger les trois défauts, utile dans toutes les options

| Élément | Effet | Coût |
|---|---|---|
| R1. `TOL-39` : `r_min` = plus petite de `r(t)` et `r(t − DT)` sur l'intervalle | Les 42 faux échecs de 7P retirés ; borne jamais plus serrée | Formule, 1 test |
| R2. Massif recalé sur la grille Horizons tous les 16 j pendant la propagation de départ. **Réservé au contrôle à 27 corps (D60)**, pas en production | Fermeture du modèle de production : 2 863 → 2 560, TOL-39 231 → 111 ; géocroiseurs surtout. Effet sur le produit : p99,9 de 0,08 km, max 2,77 km sur 3 cas sur 517 826, sens de l'effet non prouvé | Aucune donnée (grille déjà là). **Coût réel mesuré × 2,8 sur `Jump`** (l'estimation initiale ~×1,5 était fausse) |
| R3. Re-requête directe des dates biaisées de 6 objets. **Fait** | 244P, 345P, 360P, 321P, 5786, 242643 : **6 objets réécrits, solutions inchangées**. 137052 a été re-résolu : laissé tel quel et signalé, § 3.4 point 2 | Mécanisme `DIRECT_BACK_LEG` de `tools/data/testmasses.py`, manifeste régénéré |

### A. Ajouter les 13 perturbateurs au modèle dynamique (27 corps)

| Critère | Mesure |
|---|---|
| Lesquels, source | Les 13 du § 2.1 ; états `sb441-n16.bsp` (615,8 Mo, à l'extraction seulement), GM table 1 du mémo (DE441) ; rayons [SBDB] |
| Précision à T0 | Max 64 km → **≤ ~0,2 km** ; fermeture : voir § 2.4 |
| Précision en simulation | Pire écart à + 1 an 151 km → ~1 km pour la ceinture. **Seule option qui améliore l'après-T0** |
| Corps déjà massifs, écart à Horizons | Améliorés, voir ci-dessous. Aucun seuil `TOL-01` à `TOL-06` franchi |
| Débit (10 000 masses-tests, physique seule) | k = 6 : 0,47 → **0,73 s/an, soit 2,15 → 1,37 an/s** ; k = 1 : 1,18 → 1,88 s/an (0,85 → 0,53 an/s). Soit **−36 %** |
| Détail | Massif 0,012 → 0,025 s/an ; 29 149 pas massifs, inchangé ; sous-pas 19,13 → 19,23 /an/masse-test ; 24,3 évaluations/sous-pas, inchangé ; 250 → 399 ns/évaluation |
| Conservation, Newton pur, 100 ans, 27 corps | `TOL-10` 5,0 × 10⁻¹⁵ (seuil 10⁻¹²) ; `TOL-11` 7,2 × 10⁻¹⁶ ; `TOL-12` 2,2 × 10⁻¹⁶ ; `TOL-13` 1,9 × 10⁻⁶ m : **PASS** |
| Déterminisme | 1 fil = 12 fils = 2ᵉ passe, SHA-256 identique, 207 groupes, 59 979 propagations : **PASS** |
| Données | + 23,0 Mo (13 × 36 891 dates × 48 o) ; 13 objets remplacés dans la liste |
| Périmètre | **Modifie EF-02** (décision owner) ; 13 fiches de corps, sources, marqueurs ; 23 fichiers de `crates/` citent les 14 corps |
| Calendrier | 3 à 5 j |
| Risque | **ENF-05 n'est pas mesuré avec le rendu.** À 1 an/s, les 6 fils de physique passent de 47 % à 73 % d'occupation, ce qui peut gêner ENF-01. À mesurer en CA-80 |

Écart à Horizons des corps massifs, km, 14 → 27 corps :

| Corps | 2026, + 10 ans | 1976, + 100 ans |
|---|---|---|
| Cérès | 12,7 → **4,9** | 574 → **47** |
| Pallas | 1,75 → 1,11 | 138 → **13** |
| Vesta | 13,5 → **2,3** | 198 → **22** |
| Mars | 1,8 → 1,1 | 21,8 → 27,2 |
| Terre | 2,6 → 1,9 | 22,1 → 24,5 |
| Lune | 173 → 173 | 1 518 → 1 517 |
| Uranus | 3,0 → 3,1 | 117 → 128 |
| Neptune | 7,4 → 7,5 | 875 → 887 |

Une variante à 5 corps coûte moins (2,15 → 1,86 an/s au mieux) mais laisse 833 dépassements. Le coût à 8 corps n'est pas mesuré.

### B. Couper les intervalles autour des rencontres (§ 3.4)

Simulation complète sur les 2 278 paires hors comètes, 4 niveaux de dichotomie (≥ 23 j), vérité aux coupes par le modèle à 27 corps.

| Critère | Mesure |
|---|---|
| Époques ajoutées | **2 982** pour 1 499 objets : 78 % des paires à 1 coupe |
| Volume | + 143 ko, négligeable |
| Résultat | 12 paires restent au-dessus de leur seuil (≤ 5,3 km), dont 3 de l'artefact du § 2.3 |
| Précision à T0 | Fermeture ≤ 3 km pour le reste ; erreur à T0 sur les sous-intervalles **non mesurée** |
| Précision en simulation | **Inchangée** : 151 km à + 1 an |
| Débit | Inchangé |
| Extraction | ~2 300 requêtes, ~1 h. 18 objets en échec ont changé de solution : leur époque ajoutée viendrait d'une autre orbite, donc re-extraction complète de ces objets |
| Calendrier | 2 à 3 j : le format ne connaît que les époques annuelles et les fenêtres |

Limite de la règle : « au plus 4 coupes » s'entend ici en niveaux. En nombre de coupes, 12 paires en demandent 5 à 7.

### C. Remplacer les objets (règle du § 2)

| Critère | Mesure |
|---|---|
| Objets à remplacer | 1 506 ; 23 % de la ceinture échoue, donc environ 1 960 candidats à tester |
| Effet sur la liste | **Retire 25 des 100 objets les plus brillants de la ceinture**, dont 5 Astraea, 20 Massalia, 22 Kalliope, 44 Nysa ; 131 PHA |
| Physique | **Aucun gain, et un biais** : on retire des objets réels parce qu'ils rencontrent un gros astéroïde, et les suivants en rencontreront aussi |
| Extraction | ~6 000 requêtes, ~3 h, estimé |

**À rejeter.** La règle du § 2 visait une donnée fausse, pas un objet réel mal modélisé.

### D. Réviser `TOL-38`, `TOL-39`, `TOL-40`

| Critère | Mesure |
|---|---|
| Effet immédiat | CA-26 passe, sous réserve de R |
| Justification physique | Rencontres rares avec des corps absents : une distribution à queue lourde, sans borne dure possible (`b` peut être petit). Un maximum seul ne vaut rien, d'où des centiles |
| Seuils possibles | § 6 |
| Ce que le chiffre garantirait | « 99,9 % des cas à ≤ 3 km à T0, et jamais plus de 100 km », et non plus « tout objet à ≤ 1 km » |
| Point faible, si D est seule | Un seuil à 200 km ne voit plus une donnée fausse : **un biais de 8,8 km passerait**. Il faut donc E avec D |

### E. Fermeture des données sur un modèle de référence (outil seulement)

Le test de fermeture sert à détecter les données fausses. Il le fait mieux avec un modèle qui contient les perturbateurs, sans toucher
au produit : le contrôle se fait à 27 corps, le produit reste à 14.

| Critère | Mesure |
|---|---|
| Effet | `TOL-40` reste à **3 km** et devient tenu (2,42 km au pire, § 2.4) ; le contrôle regagne son pouvoir de détection |
| Produit | Inchangé : erreur réelle à documenter (D) |
| Débit produit | Inchangé ; test ~170 s au lieu de ~70 s |
| Données | Hors git, uniquement pour le test : `.cache/sb441-n16.bsp`, § 10 ; réutilisables pour A |
| Calendrier | ~1 j |

### F. 27 corps au départ seulement

Les perturbateurs servent à dériver l'état à T0, puis la simulation repart à 14 corps.

| Critère | Mesure |
|---|---|
| Précision à T0 | ≤ ~0,2 km sur les 20 objets contrôlés |
| Précision en simulation | **Inchangée** au-delà de T0 |
| Débit | Inchangé en simulation ; `Jump` ×~1,5 à ×2, **estimé** |
| Données | + 23,0 Mo livrés |
| Calendrier | ~2 j |

Coûte en données et en code presque autant que A pour un gain limité à T0.

### Comparaison

| Option | Écart max à T0 | Écart max à + 1 an | Débit (k = 6) | Données | Calendrier | Change EF-02 |
|---|---|---|---|---|---|---|
| Actuel | 64 km | 151 km | 2,15 an/s | — | — | Non |
| **R + E + D** | 64 km, annoncé | 151 km, annoncé | ~2,15 an/s | Test seulement | **~2 j** | Non |
| R + A | ~0,2 km | ~1 km ceinture, ~3 km géocroiseurs | **1,37 an/s** | + 23 Mo | 3 à 5 j | **Oui** |
| R + B | ~3 km, à confirmer | 151 km | ~2,15 an/s | + 0,1 Mo | 2 à 3 j | Non |
| R + F | ~0,2 km | 151 km | ~2,15 an/s | + 23 Mo | ~3 j | Non |
| C | Objets retirés | Idem | Inchangé | — | ~2 j | Non |

R2 ne touche pas ces valeurs : réservé au contrôle (D60).

## 5. Recommandation

**Maintenant : R + E + D**, pour fermer CA-26 sans toucher au périmètre ni au débit. **Ensuite : décider A sur mesure à CA-80**, quand
le débit avec rendu sera connu.

Pourquoi cet ordre :

1. R et E sont nécessaires dans tous les cas : ce sont de vrais défauts, et le contrôle des données doit rester sensible.
2. L'infrastructure d'E (états, GM, massif étendu) est celle d'A : rien n'est perdu.
3. A est physiquement la vraie correction : c'est la seule qui améliore la simulation après T0, et elle améliore Cérès, Pallas et Vesta
   d'un facteur 2 à 12. Mais elle consomme 36 % du débit, alors qu'ENF-05 et ENF-01 n'ont pas encore été mesurés ensemble.

Critère proposé pour A à CA-80 : débit ≥ 1,2 an/s **avec rendu** sur 27 corps, ENF-01 tenu.

Si l'owner veut trancher dès maintenant pour le réalisme, A peut remplacer D sans changer `TOL-40`, au risque d'avoir à la réduire
plus tard si CA-80 échoue. **Décisions owner demandées** : la séquence recommandée, ou A tout de suite ; et les seuils du § 6. **Tranché (D59) : séquence recommandée et seuils du § 6.**

## 6. Conséquences pour CA-26 (retenu, D59)

Valeurs reportées dans [tolerances.md](tolerances.md) (`TOL-38`, `TOL-39`, `TOL-40`, `TOL-40b`, `TOL-48`) ; protocole :
[validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59).

| Contrôle | Modèle | Seuil retenu | Mesuré | Remarque |
|---|---|---|---|---|
| Fermeture des données, `TOL-40` | Référence 27 corps, massif recalé | **3 km, inchangé** | 2,42 km | Tous objets, toutes paires ; détecte les données fausses |
| Fermeture des données, `TOL-39` | Idem | Formule avec `DT` (R1) ; exception 137052, plafond 1,4 km | Rapport 0,81 | 137052 signalé : 1,3268 km pour 1,2293 km, cause non établie |
| Cohérence des fenêtres, `TOL-48` | Production | **1 km, inchangé** | 0,58 km | Inchangé par le modèle |
| Exactitude à T0, `TOL-38` | Production contre référence, milieux | p99 ≤ 1 km ; p99,9 ≤ 3 km ; max ≤ 100 km | 0,353 / 1,530 / 64,10 km | Marges 2,8 / 2,0 / 1,6. Remplace « 1 km partout » |
| Exactitude à T0, objets avec paramètres | Idem | Terme non gravitationnel de `TOL-39` + le même barème | Max 16,1 km (effet perturbateurs) | |
| Écart à + 1 an (information, non bloquant), `TOL-40b` | Production | p99 ≤ 1,5 km ; p99,9 ≤ 5 km ; max ≤ 200 km | Depuis un état JPL : 0,978 / 3,659 / 151,2 km. Depuis un T0 dérivé à mi-paire : 2,032 / 7,213 / 85,7 km | Remplace le rôle de garantie que `TOL-40` jouait sans le dire. Le second cas dépasse p99 et p99,9, en information |
| Contrôle direct Horizons | Fixture | Ajouter les pires objets aux dates de rencontre (2005, 3946, 8330, 5433…) | 64,10 km pour 64,10 km | La fixture actuelle ne les contient pas |

La règle du § 3.4 point 2 change avec D59 : un objet n'est remplacé ou coupé que si la fermeture **de référence** échoue. Le § 3.5 annonce les
vrais maxima.

## 7. Objets re-résolus par JPL

Comparaison de `horizons_source` de l'index avec `orbit_id` de [SBQ], requête groupée du 2026-11-04.

| Grandeur | Valeur |
|---|---|
| Objets touchés | **150 sur 10 000** : 89 NEO, 34 PHA, 27 comètes ; 38 avec paramètres non gravitationnels |
| Origine | Tous extraits le 2026-10-28 ; solutions JPL du 2026-10-29 au 2026-11-04, plus une du 2026-07-28 |
| Parmi les 1 506 en dépassement | 18 |
| Écart stocké / Horizons actuel, 123 astéroïdes | 2026 : médiane 0,15 km, p90 5,1 km, max 187 km ; 2076 : médiane 0,96 km, p90 15 km, max 773 km |
| Idem, 27 comètes | 2026 : médiane 88 km, p90 382 km, max 1 433 km ; 2076 : médiane 704 km, p90 17 074 km, max 38 183 km (2P) |

Ce n'est **pas gênant pour le produit** : chaque objet garde une seule solution pour toutes ses dates, et le jeu est figé et vérifié par son
manifeste. C'est gênant pour toute **nouvelle** requête : fixture, option B, re-extraction partielle. Une époque ajoutée à un objet re-résolu
mélangerait deux orbites.

Conduite recommandée :

1. Figer le jeu : `horizons_source` fait foi, et le test de fixture refuse déjà une autre solution.
2. Pas de re-extraction partielle d'un objet re-résolu ; une mise à jour se fait par lot, à une nouvelle version des données.
3. Consigner `soln_date` par objet à la prochaine extraction : l'index ne l'a pas.
4. Horizons servait à cette date une solution différente de SBDB pour 17 de ces objets (décalage d'une unité le plus souvent ; 398P : `K202/1`
   contre `K263/2`, cause **NON VÉRIFIÉE**). Le contrôle doit donc lire la source renvoyée par Horizons, pas SBDB.

## 8. Écart de composition

`full/` compte 975 PHA, 583 comètes, 5 356 objets de ceinture, contre 976, 601 et 5 337 au § 2. La raison est dans
`data/testmasses/full/exclusions.txt` : 19 objets exclus, 101955 Bennu et 18 comètes (35P et 141P-A pour la source, 16 sans tableau d'états, surtout des
parents de fragments). 19 objets de ceinture les remplacent, ce qui est **conforme à la règle des populations « toutes »** du § 2.

**À documenter, pas à corriger** : c'est fait au § 2. La phrase qui gardait 976 PHA par « le PHA suivant » était contradictoire avec cette
règle : il n'y a pas de PHA suivant dans une population prise en entier.

## 9. Reproduction et limites

Méthode : `git archive` de `8e6481c`, copie patchée (massif étendu, milieux, coupes, recalage) ; données lues en lecture seule depuis
`data/`. Scripts dans le scratchpad de session, à verser dans `tools/physics-lab/` si cet arbitrage est retenu : aucun code n'a été
ajouté au dépôt par consigne.

**État après le lot CA-26 (2026-11-04)** : R2 réservé au contrôle (D60) ; coût réel mesuré × 2,8 sur `Jump`, pour un effet sur le produit de
0,08 km au p99,9 et 2,77 km au maximum sur 3 cas sur 517 826, sens de l'effet non prouvé (× 2,8 et 0,08 km : D60 ; les deux autres chiffres n'ont
pas de journal versionné). R3 fait : 6 objets réécrits, solutions inchangées. Recensement refait : `measurements/p4b/ca26-d60-closure-full-travail-f6f77f6.log`.

**Non vérifié ou non mesuré** :

- Modèle de force complet d'Horizons pour les petits corps au-delà des 16 perturbateurs (aplatissement, etc.) : **NON VÉRIFIÉ**.
- Incertitude des GM de DE441 par objet : **NON VÉRIFIÉE**.
- Durée de `Jump` avec F, et coût à 8 corps : **non mesurés**.
- ENF-05 et ENF-01 à 27 corps avec le rendu : **non mesurés**. Le débit ci-dessus est la physique seule, propagateur de la sonde, indicatif.
- Sens de l'effet de R2 sur l'écart à T0 de production : non prouvé. Pas de recalage testé autre que 16 j. Le chemin
  relevé des objets à paramètres (`propagate_test_masses_tracked`, avant) n'est pas recalé dans la sonde.
- Biais de la jambe arrière hors jonction : mesuré sur 10 objets seulement. La fermeture le borne seulement aux jonctions.
- Erreur à T0 après les coupes de l'option B : non mesurée.
- 242643 classé artefact sans requête Horizons dédiée. 137052 : cause de l'écart non établie (`TOL-39`, exception à 1,4 km).
- Le calendrier du § 4 est une estimation.

## 10. Sources

| Réf. | Source | Consulté |
|---|---|---|
| [IOM] | D. Farnocchia, *Small-Body Perturber Files SB441-N16 and SB441-N343*, JPL IOM 392R-21-005, 2021-03-30 : https://ssd.jpl.nasa.gov/ftp/eph/small_bodies/asteroids_de441/SB441_IOM392R-21-005_perturbers.pdf | 2026-11-04 |
| [N16] | `sb441-n16.bsp`, même répertoire (645 727 232 octets, centre Soleil, ICRF), identifiants SPICE lus avec `spkobj`. Copie locale `.cache/sb441-n16.bsp`, **hors git, à reprendre sur un autre poste** ([validation.md](validation.md#exactitude-et-fermeture-des-masses-tests-d59)) ; entrée 22 de `data/sources.json` | 2026-11-04 |
| [AN] | JPL SSD, *Updating to DE440/441 Planetary Ephemeris (Horizons)* : https://ssd.jpl.nasa.gov/announcements/an20210412a.html | 2026-11-04 |
| [MAN] | Manuel Horizons : https://ssd.jpl.nasa.gov/horizons/manual.html (16 perturbateurs, tables de rencontres) | 2026-11-04 |
| [HZ], [SBDB], [SBQ] | Voir [masses-tests-donnees.md § 1](masses-tests-donnees.md#1-sources) ; quantité 39 d'Horizons : « Range and range rate formal 3-standard-deviation uncertainties » | 2026-11-04 |
| GM publiés | Scholl et al. 1987, A&A 179, 311 ; Landgraf 1992, IAU Symp. 152 ; Pajuelo et al. 2018, Icarus 309, 134 ; Farnocchia et al. 2024, AJ 168, 21 : tels que cités par [SBDB], articles non relus | 2026-11-04 |
| DE441 | Park et al. 2021, AJ 161, 105 | Cité par [IOM] |
