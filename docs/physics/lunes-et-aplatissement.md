# Lunes, sous-systèmes et aplatissement (E1.2)

_Version : 2026-11-23 ; seconde passe le même jour (D112 : Miranda, 12ᵉ lune ; D113 : J2 terrestre sur les masses-tests ; J4 d'Uranus et de Neptune accepté par l'orchestrateur ; temps de lumière calculé dans la vue de publication, lot 1e) ; 2026-11-24 (D118 : plafond de pas intérieur `dt_in` sous `R_PB`, § 5.1, après le rejeu de `TOL-53` au banc B0 ; oracles de pas à plat, § 3.2 ; seconde passe : raccord C² entre `R_PB` et 1,25 `R_PB`, `dt_in` sur la distance minimale du sous-pas, limiteur sur les systèmes retenus, § 5.1 ; piste (b) à mesurer, non retenue, § 5.3 ; troisième passe, D119 : raccord C² seul retenu, erreur de modèle mesurée et publiée, § 5.1 ; piste (b) mesurée, non retenue, § 5.3) ; 2026-11-25 (campagne officielle B0, commit `505303a` : pas mesurés § 3.2, coût § 5.1, colonne « Pandora B0 officiel » § 9, coût de Miranda § 12) ; 2026-11-25, revue CA-99 (Mercure et Vénus aplatis § 3.3 ; `a_f` figés au 2026-01-01 § 3.5 ; raccord C² du zonal des corps du global à `R_app` § 5.2 ; Charon rattaché à CA-134 § 6 ; sensibilité des contacts § 9) ; 2026-11-28, revue du lot 1b (réaction du zonal sur le GM intégré § 3.3 ; vitesse du pôle corrigée § 3.7 ; J2 terrestre du modèle Horizons des petits corps vérifié pour Apophis et confirmé empiriquement, rejeu de `TOL-38` à `TOL-40b` et `TOL-48`, § 5.2) ; 2026-12-02, revue du lot 1e (contrôle des déclencheurs à `t_e` pour tout système vivant, écart d'intrusion signalé, § 6) ; 2026-12-02, revue du lot 1f (motifs `planet-removed` et `last-moon-removed`, § 6 ; retrait d'une lune sans repli et `block_systems` corrigé, § 6.1 ; périmètre réel du contact sur l'ellipsoïde, § 10) ; 2026-12-02, passes 2 et 3 du lot 1f (forme à l'échelle du rayon et conservée, confirmation au départ, contacts internes et limiteur de rencontre du sous-système, Roche sur les membres, contact massif–massif sur l'ellipsoïde, mesures ; oracle indépendant de la chute de Titan, domaine des `ΔJ_n`, § 3.5 et § 10) ; passe 4 (couverture naturelle avant la coupe d'un contact en attente, § 10) ; 2026-12-09, lot 1h (ellipsoïde de Mercure, de la Terre et de Mars ; plancher de l'époque absolue et `TOL-78` (a′), § 10) ; 2026-12-18, lot 4b (**§ 4.2 révisé** : le global porte le GM système de DE440, `GM_B^glob = GM_k`, résidu `δ_B` ; § 2, § 4.1, § 5.1, § 7, § 8 alignés ; cause du FAIL de `TOL-06`) ; 2026-12-19 (§ 4.2 : règle 8, références de test à un bloc ; résultat du banc 4b rejoué après le correctif) ; seconde passe le même jour, après `7a89b88` et `37db97f` (§ 4.2 : règle 8 étendue aux deux chemins du produit qui calculent à un bloc, dérivation des états de départ des masses-tests et bac à sable de visée, écarts bornés ; règle 4 précisée) ; 2026-12-29 (§ 6 : `Intrusion` quand la planète n'est plus liée à l'étoile, ou sans étoile ; § 6.0). Propriétaire : `astrophysicist`. Décisions : D99 à D113 ([decisions-owner.md](../00-cadrage/decisions-owner.md)),
ADR-0029 (points laissés ouverts à l'astrophysicist, tranchés ici). Constantes : [constantes.md § Corps d'E1.2](constantes.md#corps-de12--planètes-au-corps-lunes-aplatissement).
Tolérances : `TOL-60` à `TOL-79` de [tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12). Ombres et éclipses :
[ombres-eclipses.md](ombres-eclipses.md). Protocoles : [validation.md § E1.2](validation.md#e12--lunes-et-sous-systèmes)._

Les chiffres « oracle » de ce fichier viennent de REBOUND 5.2.2 (IAS15, ε = 10⁻⁹, PRS23), états Horizons du 2026-11-23,
T0 = 2026-01-01 00:00 TDB sauf mention, écart **planétocentrique** de position contre Horizons. Scripts de session hors dépôt
(l'écriture de cette tâche est limitée à `docs/physics/`), à verser dans `tools/physics-lab/` : `model.py`, `exp_fig.py`,
`exp_titan.py`, `exp_ura182_10.py`, `exp_moonfig.py`, `calc_e12.py`, `io_shadow.py`, `geom.py`. Ce sont des valeurs d'oracle :
**elles se remesurent sur Pandora au banc B0**.

## 1. Points ouverts d'ADR-0029 : décisions

| # | Point | Décision | § |
|---|---|---|---|
| 1 | Repère et équations internes | Repère **barycentrique du sous-système** (origine au barycentre, axes ICRF), tous les membres intégrés, planète comprise ; Newton par paires ; marée externe **différentielle par rapport à la moyenne pondérée** (le barycentre reste à l'origine) ; J2/J4 de la planète ; **figure propre des Galiléennes** ; **1PN de la planète** ; J_n équivalents des lunes repliées pour les membres ; pôle IAU 2015 évalué au début de chaque pas | [§ 3](#3-repère-et-équations-du-mouvement-dun-sous-système) |
| 2 | Seuils de rupture | Non liée : `ε ≥ 0` (énergie planétocentrique à deux corps) ; éloignement : `|ρ_i − ρ_P| > 0,5 R_H` ; intrusion : corps massif du global à moins de `R_H` du barycentre ; planète retirée | [§ 6](#6-hiérarchie--critères-de-rupture-et-lune-non-liée-ef-45) |
| 3 | `R_PB` et hystérésis | `R_PB = (3 Q / a_lim)^{1/4}`, `a_lim = 10⁻¹³ m s⁻²`, `Q` avec J2 : Jupiter 1,31 au, Saturne 0,98, Uranus 0,31, Neptune 0,33, Pluton 0,040 au. **Pas d'hystérésis** | [§ 5](#5-masses-tests--règle-p-b-r_pb-et-j2) |
| 4 | Niveau `Analytic` | Barycentre sur sa conique solaire (`μ☉ + μ_S`) ; chaque lune sur une conique planétocentrique (`μ_P + μ_i`) ; planète placée pour que le barycentre reste en `r_B` | [§ 8](#8-niveau-analytic-dun-membre) |
| 5 | Tolérances D103 | Lune géocentrique 50 km à + 10 ans (`TOL-74`) ; Io 2 000, Europe 1 600, Ganymède 1 300, Callisto 950 km à + 10 ans (`TOL-63`) ; instants ±60 s et ±120 s (`TOL-64`, `TOL-65`) | [§ 9](#9-précision--cible-d103-traduite-en-km) |
| 6 | Paramètres Horizons | `CENTER='500@b'` pour chaque membre et chaque lune repliée, barycentres DE441 en `500@0` | [validation.md](validation.md#extraction-horizons-des-sous-systèmes) |
| 7 | § 6.3 (D61 → D110) et `TOL-53` | Texte révisé : `S'` = état global ; protocole de rejeu en B0 | [evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement) |

Deux constats nouveaux, mesurés sur l'oracle le 2026-11-23, changent le modèle proposé dans l'étude d'options :

- **Figure propre des Galiléennes et 1PN de Jupiter.** Sans eux, Io s'écarte de 140 km à + 1 an et 1 275 km à + 10 ans. Avec
  le terme radial de figure (§ 3.4) : 13,8 et 113 km. Avec en plus le 1PN de Jupiter : **6,7 et 9,4 km**. L'écart résiduel
  d'Io venait donc du modèle de force, pas des données (cause : le renflement synchrone d'Io augmente l'attraction de
  `3 (R/r)² (J2/2 + 3 C22) = 1,45 × 10⁻⁷`, d'où un moyen mouvement faux de `2 × 1,45 × 10⁻⁷`, soit ~160 km par an).
- **J2 d'Uranus tranché** (risque R28, § 4.3) : la valeur 4,036 × 10⁻³ de `ura184` appartient à la solution des petites lunes
  intérieures, pas à celle des lunes majeures, qui utilise 3,509 × 10⁻³ (URA182.21). L'écart de Miranda en est expliqué : Miranda
  entre comme 12ᵉ lune (D112, sous réserve de B0).

## 2. Ce qui est simulé

| Système | Membres intégrés (D99, D112) | Repliées dans la planète (GM et état) | Abandonnées (extérieures, non simulées) |
|---|---|---|---|
| Jupiter (599) | Io, Europe, Ganymède, Callisto | Amalthée, Thébé, Adrastée, Métis | aucune dans JUP365 (les irrégulières n'y figurent pas) |
| Saturne (699) | Titan | Mimas, Encelade, Téthys, Dioné, Rhéa, Hélène (Télesto, Calypso, Polydeucès, Méthone : GM nul) | Hypérion, Japet, Phœbé |
| Uranus (799) | **Miranda** (D112), Ariel, Umbriel, Titania, Obéron | Puck | aucune (GM nuls dans URA184 pour les autres) |
| Neptune (899) | Triton | Naïade, Thalassa, Despina, Galatée, Larissa, Protée | Néréide (GM nul) |
| Pluton (999) | Charon | aucune | Nix, Hydra, Kerberos, Styx |
| Terre (399) | — (la Lune reste dans le global, ADR-0029) | — | — |
| Mars (499) | — (D99, m1) | Phobos, Déimos (GM système DE440 au centre de Mars ; état = DE441 du barycentre `4`, § 4.1) | — |

**Règle « repliée / abandonnée »** : une lune omise dont l'orbite est **intérieure** à celle du membre le plus proche de la planète
est repliée dans la planète (somme des GM, état au barycentre de la planète et de ces lunes) ; une lune omise **extérieure** est
abandonnée (ni GM ni état dans le sous-système ; sa masse reste dans le GM du point B du global, résidu `δ_B` du § 4.2). Raison : vue d'un membre extérieur, une masse intérieure agit en premier ordre comme une masse au
centre (et son quadripôle moyen est repris par le terme du § 3.5) ; une masse extérieure ajoutée au centre fausserait le moyen
mouvement des membres (Japet dans Saturne : `δμ/μ = 3,2 × 10⁻⁶`, soit ~1 100 km par an sur Titan, estimation).

**Masses affichées et provenance (EF-02 (3), (4))** : masse affichée = GM de la planète seule (éphéméride de satellites,
[constantes.md](constantes.md#gm-des-planètes-au-corps-et-des-lunes)) / G. La provenance de la masse dynamique `μ_P'` (planète +
repliées) est `Derived` (ADR-0020) et liste les lunes repliées. Mars : GM dynamique = `GM4` de DE440 (système), masse affichée
= GM de Mars seul de MAR099.

## 3. Repère et équations du mouvement d'un sous-système

### 3.1 Repère

**Origine au barycentre du sous-système, axes ICRF** (pas de rotation). États des membres `ρ_k`, `ρ̇_k` (k = planète P et lunes),
`Σ μ_k ρ_k = 0`. Position absolue `r_k = r_B + ρ_k` (ADR-0029 § 1). Raisons :

- c'est l'invariant de l'ADR (« le sous-système garde son barycentre à l'origine ») ;
- les équations sont symétriques (noyau `Pairwise` d'`ias15_core` sans terme indirect) et conservent la quantité de mouvement ;
- la planète est un corps comme les autres, ce qui rend la dissolution triviale (§ 7) ;
- arrondi : `|ρ| ≤ 2 × 10⁹ m` (Callisto), ulp ≤ 2,4 × 10⁻⁷ m ; le décalage de la planète (≤ 10⁵ m pour Jupiter, 2 × 10⁶ m pour
  Pluton) est porté à pleine précision. Les vecteurs planétocentriques se lisent `ρ_i − ρ_P`.

Repère planétocentrique (jacobien) écarté : termes indirects à écrire, barycentre non nul à maintenir, aucun gain de précision ici.

### 3.2 Équation d'un membre i

$$\ddot{\boldsymbol\rho}_i = \sum_{k\ne i}\mu_k\frac{\boldsymbol\rho_k-\boldsymbol\rho_i}{|\boldsymbol\rho_k-\boldsymbol\rho_i|^3}
+ \mathbf a^{\rm Z}_i + \mathbf a^{\rm F}_i + \mathbf a^{\rm PN}_i + \Big[\mathbf a^{\rm ext}(\mathbf r_B+\boldsymbol\rho_i,\mathbf v_B+\dot{\boldsymbol\rho}_i) - \sum_k \frac{\mu_k}{\mu_S}\,\mathbf a^{\rm ext}(\mathbf r_B+\boldsymbol\rho_k,\mathbf v_B+\dot{\boldsymbol\rho}_k)\Big]$$

- Somme de Newton par paires `i < k`, ordre des indices (`(système, membre)`, planète en premier), sans adoucissement.
- `a^Z` zonal (§ 3.3), `a^F` figure propre des lunes (§ 3.4), `a^PN` 1PN de la planète (§ 3.6) : chacun avec sa réaction sur la
  planète, `a_P −= (μ_i/μ_P) a_i` (troisième loi, `Σ μ_k ρ̈_k` inchangé).
- **Marée externe** (crochet) : `a^ext(x, v)` est l'accélération d'une particule d'essai en `x` due à tous les corps du **global**
  sauf le barycentre B lui-même, avec la loi de force du global (Newton, 1PN du Soleil s'il est actif, zonal des corps aplatis du
  global à moins de leur `R_app`). Positions et vitesses des corps du global lues sur le polynôme global qui contient l'instant du
  nœud (ADR-0029 § 1, ADR-0009 § 2.2). La soustraction de la **moyenne pondérée** (et non de `a^ext(r_B)`) garantit
  `Σ μ_i a^tide_i = 0` à l'arrondi : le barycentre reste à l'origine (`TOL-79`). L'écart entre cette moyenne et l'accélération de
  point que le global applique à B est l'approximation « point barycentre » d'ADR-0029 (3,6 km à 10 ans pour Jupiter, `TOL-66`).
- Le global n'est jamais lu en retour : couplage en sens unique (ADR-0029 § 2).
- IAS15 du sous-système : ε = 10⁻⁹, critère PRS23 ([modele-dynamique.md § IAS15](modele-dynamique.md#intégrateur-ias15)), forces
  dépendant de la vitesse (1PN). Oracle : 7 411 pas par an pour Jupiter (Io), 825 Saturne, 9 275 Uranus (Miranda ; 5 202 sans),
  2 491 Neptune, 2 058 Pluton. **Ces oracles sont des intégrations à plat** (REBOUND, repère barycentrique du système solaire :
  tout le système solaire plus les lunes d'un seul système, nombre de pas de toute la simulation), pas des sous-systèmes ; la
  comparaison de B0-1 se lit en pas par période du membre le plus rapide ([tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12)).
  **Pandora, B0 officiel** (2026-11-25, `measurements/b0/runs/official/b0-1-steps.md` l. 12 à 16) : Jupiter 7 880, Saturne 826,
  Uranus 9 478, Neptune 2 233, Pluton 2 055 pas par an, soit 38,2 ; 36,1 ; 36,7 ; 35,9 ; 35,9 pas par période du membre le plus
  rapide ; écarts à l'oracle (+ 6,3 %, + 2,2 %, − 10,4 %) expliqués par le repère (critère PRS23 sans l'accélération solaire de la
  planète) et acceptés ([tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12), « B0-1 »).

### 3.3 Zonal J2, J4 de la planète

Pour un corps à `r = r_i − r_P` de la planète, `r = |r|`, `r̂ = r/r`, pôle unitaire `k̂` (§ 3.7), `z = r̂·k̂` :

$$\mathbf a^{\rm Z}_i = \sum_{n\in\{2,4\}} \mu_P J_n \frac{R_{\rm ref}^n}{r^{n+2}}\Big[(n+1)P_n(z)\,\hat{\mathbf r} - P_n'(z)\,(\hat{\mathbf k}-z\hat{\mathbf r})\Big]$$

`P₂ = (3z² − 1)/2`, `P₂' = 3z` ; `P₄ = (35z⁴ − 30z² + 3)/8`, `P₄' = (140z³ − 60z)/8`. C'est `∇U` du potentiel perturbateur
`U = −(μ_P/r) Σ J_n (R_ref/r)^n P_n(z)` (harmoniques non normalisés, convention des fichiers de satellites JPL : « Planet
gravitational harmonics are unnormalized »). Contrôles de signe : équateur `a = −(3/2) μ J2 R²/r⁴ r̂` (attraction renforcée),
pôle `a = +3 μ J2 R²/r⁴ r̂`. `μ_P` = GM de la planète seule (pas `μ_P'`) dans `a^Z_i`. Réaction `a_P −= (μ_i/μ_P') a^Z_i`, avec le GM **intégré**
du corps planète `μ_P'` (lunes repliées comprises) : c'est la masse du point qui encaisse la réaction, donc `Σ μ_k ρ̈_k` reste nul
(code : `gm[i]/gm[P]`, revue du lot 1b, 2026-11-28). Même règle pour les réactions des § 3.2, § 3.4 et § 3.6.

- **Coefficients** : J2 et J4 pour Jupiter, Saturne, Uranus, Neptune ; J2 pour la Terre, Mars, **Mercure et Vénus** (D104 ;
  Mercure et Vénus ajoutés à la revue CA-99, décision de l'orchestrateur du 2026-11-25, valeurs, sources et effet chiffré :
  [constantes.md](constantes.md#zonaux-et-rayons-de-référence)) ; Pluton : aucun (`J902 = 0` dans PLU060). J4 d'Uranus et de Neptune : appliqué (fourni par l'éphéméride, coût nul ; D104 n'impose J4 qu'à Jupiter et
  Saturne, il ne l'exclut pas ailleurs ; effet estimé ~10 km à 10 ans sur Ariel). J6 : non (oracle : aucun gain sur les
  Galiléennes et Titan).
- **Après un événement** (m8) : J2, J4 et `R_ref` sont conservés tels quels, marqués « non recalculé » (EF-44) ; un nouveau GM
  entre dans `μ_P` ; le pôle ne change pas.
- **Qui le ressent** : les membres du sous-système (toujours) ; les masses-tests qui voient les membres (§ 5) ; pour un corps
  aplati du **global** (Terre, Mars, Mercure, Vénus, planète d'un système dissous) : tout corps massif du global et toute masse-test à moins de
  `R_app` (§ 5.2). Le global ne voit jamais le J2 d'une planète de sous-système (il voit un point).

**Terre et Lune** : J2 terrestre (`J2E`, `RE` de DE440) appliqué à la Lune dans le global, réaction sur la Terre. Oracle (T0 1976) :
Lune géocentrique 164 → 37 km à + 10 ans, 1 537 → 398 km à + 100 ans ; T0 2026 : 13,6 → 3,9 km à + 1 an, 175 → 39 km à + 10 ans.
J4 terrestre et figure lunaire : **non** (figure lunaire en terme radial essayée : 46 km au lieu de 39 à + 10 ans ; le renflement
lunaire n'est pas aligné sur la Terre, la libération optique atteint ±8°).

### 3.4 Figure propre des Galiléennes (terme radial synchrone)

Pour une lune s synchrone, grand axe dirigé vers la planète, axe de rotation normal à l'orbite, le champ de son renflement vu
de la planète ajoute à l'attraction mutuelle :

$$\mathbf a^{\rm F}_s = -3\,\mu_P\,K_s\,\frac{\mathbf r}{r^5},\qquad \mathbf a^{\rm F}_P = +3\,\mu_s\,K_s\,\frac{\mathbf r}{r^5},\qquad K_s = R_s^2\Big(\frac{J_{2,s}}{2}+3C_{22,s}\Big),\quad \mathbf r=\mathbf r_s-\mathbf r_P$$

Dérivation : `U_s = (μ_s/r)[1 + (R_s/r)²(J2/2 + 3 C22)]` en direction du grand axe (latitude 0, longitude 0) ; dérivée radiale.
Coefficients `S#RADEQ`, `S#J2`, `S#C22` de JUP365 ([constantes.md](constantes.md#figure-des-galiléennes-jup365)). Appliqué aux
4 Galiléennes seulement (seules lunes de D99 dont l'éphéméride publie `R_s`, J2, C22 ; Titan : effet `6 × 10⁻¹⁰`, négligeable).

- Ce qu'il ignore : libration, couple sur la lune, composante tangentielle, renflement de marée variable (`k2` de la lune).
- Validation : empirique (oracle § 9) et formule (`TOL-67`).

### 3.5 Lunes repliées : J_n équivalents (membres seulement)

Une lune repliée f, de GM `μ_f` et de demi-grand axe `a_f`, est remplacée par son anneau moyen. Vu d'un membre extérieur
(`r > a_f`), le développement multipolaire d'un anneau circulaire équatorial donne `J_n,f = −(μ_f/μ_P)(a_f/R_ref)^n P_n(0)` :

$$\Delta J_2 = \sum_f \frac{\mu_f}{2\mu_P}\Big(\frac{a_f}{R_{\rm ref}}\Big)^2,\qquad \Delta J_4 = -\sum_f \frac{3\mu_f}{8\mu_P}\Big(\frac{a_f}{R_{\rm ref}}\Big)^4$$

ajoutés à J2, J4 de la planète **pour les membres seulement** (pas pour les masses-tests, qui peuvent passer à l'intérieur des
anneaux). `a_f` : demi-grand axe osculateur à deux corps (`μ_P + μ_f`), **figé sur les états Horizons du 2026-01-01 00:00 TDB**
(`500@b`), quel que soit le T0 (décision de l'orchestrateur, revue CA-99, 2026-11-25), constant ensuite ; valeurs, `ΔJ_n` par lune
et contrôle du build : [constantes.md](constantes.md#lunes-repliées--a_f-et-δj_n-figés-états-du-2026-01-01). Saturne : `ΔJ2 = 2,076 × 10⁻⁴`, `ΔJ4 = −1,024 × 10⁻²` (le ΔJ4 d'anneau dépasse J4 ;
son effet sur Titan reste `(R/r)⁴ ΔJ4 ≈ 6 × 10⁻⁸`). Oracle, Titan seul : 483 → **161 km** à + 1 an, 4 764 → 1 558 km à + 10 ans.
**Condition d'emploi** : une lune repliée n'entre dans `ΔJ_n` que si `a_f ≤ 0,5 r_min`, `r_min` = distance planétocentrique du
membre le plus proche, distances du 2026-01-01 (le développement n'est utile que loin de l'anneau). Saturne : Rhea à 0,44 r_Titan,
retenue. Uranus : Puck à 0,6625 `r_min` (Miranda), **exclue** (GM replié, sans `ΔJ_n`). Jupiter : Amalthée, Adrastée, Métis
retenues, **Thébé exclue** (0,5266) ; `ΔJ2` = 4,2 × 10⁻⁹. Neptune : les six retenues (≤ 0,332), `ΔJ2` = 4,6 × 10⁻⁶ (Protée surtout).
Calcul du 2026-11-25 sur les états du 2026-01-01.
Mesure qui a fixé la règle (oracle, Uranus avec Miranda repliée, avant D112) : sans `ΔJ2` de Miranda, Ariel 447 /
2 296 km, Umbriel 93 / 92, Titania 3,4 / 33, Obéron 1,2 / 11 à + 1 / + 10 ans ; avec : 570 / 3 524, 47 / 551, 8,5 / 85, 4,3 / 44.
L'effet de Miranda sur Ariel n'est pas séculaire et le terme moyen le dégrade ; d'où D112 (Miranda intégrée).

Ce que le terme ignore : les termes non moyennés (résonances, courtes périodes). **Domaine** : le développement n'est valable
que pour `r > a_f` ; le code l'applique aux membres quelle que soit leur distance. Un membre qui plonge vers la planète (lune lancée
sur elle, CA-113) traverse les anneaux et ressent sous eux un `ΔJ4 (R/r)⁴` faux, qui croît vers la planète au lieu de s'effacer :
chute de Titan sur Saturne, contact **avancé de 1,43 s** par rapport à des anneaux physiques (potentiel exact de l'anneau circulaire,
oracle `tools/physics-lab/e12_1f_ca113_oracle.py`, 2026-12-02 ; sans `ΔJ_n` : 1,50 s). Erreur de modèle sous `TOL-24` (10 s),
consignée, non corrigée (correction possible : `ΔJ_n` d'une repliée coupés pour `r < 2 a_f`, à arbitrer).

### 3.6 1PN de la planète

Même terme que celui du Soleil ([modele-dynamique.md § 1PN](modele-dynamique.md#correction-post-newtonienne-1pn-du-soleil)),
avec `μ_P` et l'état relatif `r = ρ_i − ρ_P`, `v = ρ̇_i − ρ̇_P`, pour chaque lune d'un sous-système ; réaction
`a_P −= (μ_i/μ_P) Δa_i`. Effet : `μ_P/(c² a) = 3,3 × 10⁻⁹` pour Io ; oracle Io 13,8 → 6,7 km à + 1 an, 113 → 9,4 km à + 10 ans.
Appliqué aux 5 sous-systèmes (Neptune–Triton : ~1 km à 10 ans, estimation ; Pluton : négligeable). Pas de 1PN Terre–Lune
(`1,2 × 10⁻¹¹`).

### 3.7 Pôles

Pôle `k̂ = (cos δ₀ cos α₀, cos δ₀ sin α₀, sin δ₀)` dans les axes ICRF, `α₀(T)`, `δ₀(T)` du modèle IAU 2015 ([constantes.md](constantes.md#pôles-iau-2015-pck00011)),
`T` en siècles juliens TDB depuis J2000. **Évalué une fois au début de chaque pas** du sous-système (ou du global pour la Terre et
Mars), à l'instant de début, et la force reste une fonction de l'état au sein du pas. Vitesse du pôle (calcul du 2026-11-28,
modèle de [constantes.md](constantes.md#pôles-iau-2015-pck00011)) : Terre 2,7 × 10⁻⁷ rad par jour (précession 0,557° par siècle),
Neptune ≤ 2,2 × 10⁻⁷ rad par jour (termes en `N`), Mars ~5 × 10⁻⁸, Saturne ~2 × 10⁻⁸, autres moins. Erreur sur la force :
`≤ |a^Z| ω_pôle h` pour un pas `h`, soit 3 × 10⁻¹⁶ m s⁻² sur la Lune (J2 terrestre 1,2 × 10⁻⁹ m s⁻², `h` = 1 j) et
5 × 10⁻¹⁴ m s⁻² au plus sur Triton (J2 de Neptune 1,4 × 10⁻⁶ m s⁻², `h` = 0,16 j, pas moyen B0), sous `a_lim` ; c'est un retard
moyen de `h/2` sur une précession de plusieurs siècles, sans effet orbital mesurable.
(Version antérieure : « moins de 10⁻⁹ rad par jour », faux pour la Terre et Neptune.) Transcendantes par `det_math` (D3). **Pôle cinématique** (m8) : aucun événement ne le modifie. Mars : les
termes à longue période sont **obligatoires** (sans eux, pôle faux de 1,5°). Le rendu utilise ce même pôle, plus la rotation propre W :
[orientation-corps.md](orientation-corps.md) (D136).

## 4. Conditions initiales (EF-02 (2), R27)

### 4.1 Construction, par système S, à chaque époque de la grille

Données : état DE441 du barycentre B (`500@0`, inchangé depuis E1.1) ; vecteurs relatifs `w_k = x_k − x_B` (position et vitesse)
de la planète, des lunes membres et des lunes repliées, requêtes Horizons `CENTER='500@b'` (b = 5 à 9).

1. Planète effective : `μ_P' = μ_P + Σ_f μ_f`, `w_P' = (μ_P w_P + Σ_f μ_f w_f) / μ_P'` (somme dans l'ordre des numéros NAIF).
2. Centroïde : `μ_S = μ_P' + Σ_m μ_m`, `c = (μ_P' w_P' + Σ_m μ_m w_m) / μ_S`.
3. `ρ_k = w_k − c` pour k ∈ {P', membres} (positions et vitesses). Global : B garde l'état DE441 (`TOL-31`) et reçoit
   **`GM_B^glob = GM_k` de DE440** (§ 4.2, révisé le 2026-12-18 ; était `μ_S`) ; le sous-système garde `μ_S`.

Conséquences :

- `Σ μ_k ρ_k = 0` et `Σ μ_k ρ̇_k = 0` à l'arrondi (`TOL-60`).
- Vecteur planétocentrique d'une lune `ρ_m − ρ_P' = w_m − w_P'` : celui d'Horizons, au déplacement de la planète effective près
  (`TOL-61`).
- La planète est décalée de sa position Horizons par deux termes structurels, connus : lunes abandonnées
  `Σ_a μ_a w_a / μ_S` (Saturne ≤ 11,5 km, Japet surtout ; Pluton ≤ 0,21 km) et lunes repliées (Saturne ≤ 3,2 km ; autres ≤ 0,1 km).
  Bornes **estimées** (`calc_e12.py`, demi-grands axes moyens non relus dans une source) ; le build les recalcule depuis Horizons.
- Les **vecteurs du barycentre de système ne viennent jamais de la planète** : les états SSB `799@0` et `899@0` d'Horizons
  (URA184, NEP098 ajustés sur **DE442**) s'écartent des barycentres DE441 de 1 141 à 2 346 km (Uranus) et 336 à 540 km (Neptune)
  entre 2026 et 2036 (mesure du 2026-11-23). Toujours `500@b` + barycentre DE441. Construction fausse mesurée : Pluton 195 km à
  + 1 an au lieu de 2,3 ; Neptune sans le reflet de Protée, 94 km par an.
- **Mars** (aucun membre, Phobos et Déimos repliés) : la règle 1 donne `w_P' = (μ_Mars w_Mars + μ_Phobos w_Phobos + μ_Déimos w_Déimos)
  / μ_P' = 0` (la planète effective EST le barycentre `4`), donc `ρ = 0` : l'état de Mars (499) est l'état DE441 de `4` lui-même,
  sans addition ni état stocké (`TOL-31` bit à bit), GM `GM4`. Le vecteur `w_Mars` de Horizons (`499` depuis `500@4`) ne doit **pas**
  être ajouté : c'est le reflet de Phobos et Déimos (0,10 à 0,21 m, 3,3 à 3,9 × 10⁻⁵ m s⁻¹ aux trois T0 du banc, mesure du 2026-12-01),
  qui devient une erreur de vitesse permanente pour un point de GM `GM4` : 3,28 km à + 1 an (construction fausse du lot 1a, corrigée
  au commit `4a006af` ; contre 1 km pour `TOL-01`). Écart résiduel de Mars au vrai centre de 499 : ce reflet (< 1 m), ignoré.

### 4.2 GM du barycentre dans le global : GM système de DE440 (révisé le 2026-12-18, lot 4b)

**Deux GM par système, deux rôles.**

- **Sous-système** (dynamique interne des membres, inchangée) : `μ_S = μ_P' + Σ_m μ_m` (§ 4.1), GM de l'éphéméride de satellites
  qui produit les vecteurs Horizons. Règle maintenue : **GM des planètes et des lunes = GM de l'éphéméride de satellites**. Le GM de
  DE440 ne peut pas entrer dans le sous-système : avec `μ_P = GM5 − Σ lunes`, le moyen mouvement d'Io serait faux de ~1,8 × 10⁻⁸,
  soit 100 à 200 km à 10 ans (estimation) ; une lune abandonnée extérieure ajoutée au centre fausserait le moyen mouvement des
  membres (Japet dans Saturne, § 2).
- **Global** (point B vu par les autres corps massifs et par les masses-tests au-delà de `R_PB`) : **`GM_B^glob = GM_k`, GM du
  système `k` de DE440** (`header.440`, GROUP 1041, `GM4` à `GM9` ; valeur SI déjà dans `data/bodies/bodies.json`, entrée
  `system_barycentre: true` du système, conversion de [constantes.md § GM](constantes.md#gm-dynamique--source-de440--astro)).
  Résidu `δ_B = GM_B^glob − μ_S` : masse du système que le sous-système ne simule pas (lunes abandonnées, écart entre l'ajustement
  de DE440 et celui de l'éphéméride de satellites). `δ_B` n'est **pas un corps** : c'est la part du GM du point B qui n'est portée
  par aucun membre. Il peut être négatif (Uranus, Neptune) : aucune lune repliée de GM négatif n'est créée, le chargeur n'est pas
  concerné.

**Pourquoi (erreur de la version du 2026-11-23, mesurée au lot 4b).** La version précédente donnait au global `GM_B = μ_S` et
estimait l'effet « quelques km à 10 ans, sous `TOL-02` ». L'estimation ne regardait que le mouvement héliocentrique du système ;
elle omettait **le Soleil**. Les états initiaux étant ceux de DE441 (qui contiennent Japet), un point B trop léger de `−δ_B` déplace
le centre de masse simulé : le Soleil et les planètes telluriques, qui le suivent, glissent ensemble de
`(−δ_B/M) [r_B(t) − r_B(0) − v_B(0) t]` (`M` : somme des GM du global). Pour Saturne (`δ_B` = +122,48 km³ s⁻²,
`δ_B/M` = 9,22 × 10⁻¹⁰) : 0,03 km à + 1 an, **2,72 à 2,75 km à + 10 ans, 28,7 à 28,8 km à + 100 ans** (calcul astrophysicist du
2026-12-18 sur les états Saturne de `data/ephemeris/`, T0 1976-01-01, 1976-07-01, 2026-01-01), contre `TOL-06` = 3 km et `TOL-01` =
10 km à + 10 ans. Mesuré au banc 4b : Soleil 3,037 km à + 10 ans depuis 1976-01-01 (FAIL de `TOL-06`), 28,9 km à + 100 ans ;
Vénus, Terre, Mars dégradés du même vecteur. **Ablation (physics-dev, 2026-12-18)** : avec `GM6` de DE440 dans le global, Soleil
0,356 km à + 10 ans depuis 1976 (3,035 avant), Vénus 0,47, Terre 0,58, Mars 0,80 ; 0,0217 km à + 1 an (E1.1 : 0,0230). Mettre
aussi Jupiter et Pluton au GM de DE440 ne change presque rien. Autres systèmes : `|δ_B|/M ≤ 3,4 × 10⁻¹¹`, effet sur le Soleil
≤ 0,07 km à + 10 ans (calcul).

**Règle (à implémenter dans `tools/data/moonbodies.py` et les données).** Pour chaque système `k` non dissous :

1. Entrées : `GM_k` de DE440 (valeur SI de `data/bodies/bodies.json`, source `header.440`) ; `μ_S` (§ 4.1, GM de l'éphéméride de
   satellites, inchangé).
2. Global : `GM_B^glob = GM_k`, copie f64 bit à bit (comme `TOL-31` pour l'état) ; `δ_B = GM_k − μ_S` (une soustraction f64),
   stocké pour information et pour le contrôle `TOL-60` (c). **Même règle pour tous les systèmes**, y compris quand `μ_S > GM_k`
   (Uranus, Neptune) : les barycentres DE441 qui servent d'état initial et de référence (`TOL-01` à `TOL-06`) ont été intégrés avec
   les `GM_k` de DE440 ; le global doit porter ces mêmes masses. L'écart de signe opposé (+7 × 10⁻⁷) vient de l'ajustement
   des éphémérides de satellites ; son effet sur le Soleil est ≤ 0,03 km à + 10 ans dans les deux choix (calcul) : l'uniformité
   l'emporte.
3. Sous-système : inchangé (`μ_S`, `μ_P'`, `μ_m`, `ρ_k`, `TOL-60` (b)) ; les membres ne voient pas `δ_B`.
4. Masses-tests (§ 5.1) : `a_B` utilise `GM_B^glob` ; `a_membres` inclut un point de GM `δ_B` placé en `r_B`. La différence
   `a_membres + a^Z_P − a_B` est donc la même qu'avant (`δ_B` s'annule), le raccord reste continu et `TOL-72` ne change pas.
   **Loi du produit** : `δ_B` agit sur les masses-tests (et les projectiles, qui en sont), jamais sur les membres ni sur la
   planète. Un calcul qui ne représente pas le point B (règle 8) doit s'en approcher et borner son écart.
5. Dissolution (§ 7) : `δ_B` est **abandonné** (le global perd `δ_B` ; aucune masse ajoutée à la planète, pour garder aux anciens
   membres la même loi de force). `Σ GM` du global baisse de `δ_B` (Saturne : 122,48 km³ s⁻²) et la vitesse du centre de masse
   change de `δ_B v_B / M` (Saturne : ~9 × 10⁻⁶ m s⁻¹) : un journal avec événement n'est pas comparé à Horizons
   ([validation.md](validation.md), « La comparaison à Horizons ne s'applique qu'à un journal sans événement »).
6. Événement sur un membre ou la planète (§ 6.1) : `μ_S'` suit la règle du § 6.1 ; `δ_B` est **constant** (fixé par les
   données) et `GM_B^glob = μ_S' + δ_B`.
7. Mars : `μ_S = GM4` (planète effective = barycentre `4`), `δ_B = 0`. Terre et Lune : corps du global de DE440, pas de
   sous-système, aucun changement.
8. **Calculs à un bloc** (ajoutée le 2026-12-19 pour les références de test, étendue le même jour aux deux chemins du produit
   livrés par `7a89b88` et `37db97f`). Trois calculs intègrent planète et lunes comme corps d'un seul bloc, sans point B. Aucun
   ne peut placer `δ_B` en `r_B` sans un corps de plus ; chacun l'approche comme suit. Après une dissolution, `δ_B` est abandonné
   (règle 5) : un calcul à un bloc démarré après la dissolution ne le porte pas.

   **Grandeurs** (`data/ephemeris-subsystems/1976.json`, 366 états, calcul `tools/physics-lab/e12_4b_deltab_dipole.py`) :
   `|ρ_P|` max = 2,20 × 10⁵ m (Jupiter), 2,97 × 10⁵ m (Saturne), 4,4 × 10⁴ (Uranus), 7,4 × 10⁴ (Neptune), **2,13 × 10⁶ m
   (Pluton)** ; `|v_P|` max = 2,32 / 1,36 / 0,40 / 0,92 / **24,3 m s⁻¹**. Écart d'un point `δ_B` en `r_P` au lieu de `r_B`, à la
   distance `d ≫ |ρ_P|` de B : `|Δa| ≤ 2 |δ_B| |ρ_P| / d³` (dipôle ; le facteur 2 est l'incidence radiale, il manquait à la
   première rédaction de cette règle).

   (a) **Références de test** (q8 de `crates/world/tests/p5a_test_mass_events.rs`) : `δ_B` **ajouté au GM de la planète** de
   chaque système non dissous, faute de quoi la référence diffère du monde par la masse `δ_B` (mesuré sur q8 sans cette
   correction : 1,01 m à + 70 j sur une masse-test). Ce n'est pas une erreur du monde : la référence n'est pas le même modèle.
   Écart restant pour une masse-test à `d` ≥ 1 au de Saturne : dipôle ≤ 2,2 × 10⁻¹⁷ m s⁻², ≤ 0,4 mm à + 70 j (`½ a t²`) ;
   dérive du centroïde (ci-dessous) ≤ 4 mm à + 70 j (calcul).

   (b) **Dérivation des états de départ des masses-tests** (`crates/world/src/region/testmass_start.rs`, chemin du produit :
   le massif à un bloc ne sert que de champ aux masses-tests) : même règle que (a). Deux écarts, propres à ce chemin, sont
   acceptés : 1) les lunes y sentent `δ_B` (le produit ne le fait pas) ; leur phase dérive (Titan : `Δn/n` ≈ `2 δ_B/μ_S` =
   6,5 × 10⁻⁶ depuis un état fixé, ~1 100 km par an, calcul), mais une masse-test lointaine ne voit cette dérive que par la
   lune elle-même, `≤ μ_m v_d t³ / (3 d³)` ≈ 1 m à 1 au sur un an sans tenir compte de la rotation de l'erreur à la période de
   la lune, qui la ramène sous le millimètre ; 2) le centroïde du bloc (planète alourdie de `δ_B`) n'est plus `r_B` : écart
   initial `δ_B |ρ_P| / GM_k` ≈ 1 m et dérive uniforme `δ_B |v_P| / GM_k` = 4,4 × 10⁻⁶ m s⁻¹ (Saturne, 138 m par an ; Pluton
   1,8 × 10⁻³ m s⁻¹, 57 km par an ; autres ≤ 20 m par an). Effet sur une masse-test : `≤ GM_k Δv_c t³ / (3 d³)`, soit à 1 an
   0,52 m (Saturne), 0,016 m (Jupiter), ≤ 0,013 m (autres) à `d` = 1 au, et 8 mm, 0,3 mm à `d` = 4 au ; dipôle ≤ 1,1 cm (Saturne,
   1 au, 1 an). Sans `δ_B` du tout, le monopôle manquant `δ_B/d²` donne ~170 m par an à 4 au de Saturne : la correction est
   nettement meilleure que l'omission. Domaine : masses-tests à `d` ≥ 1 au des barycentres des géantes pendant la dérivation ;
   plus près (comète capturée, rencontre avec Jupiter), écart **non borné ici**.

   (c) **Bac à sable de visée** (`crates/world/src/world_aim.rs`, `crates/sim/src/aim.rs`, `AimModel::projectile_extra_gm`).
   Systèmes vivants autres que celui de la cible : `δ_B` ajouté au GM de la planète, comme (b) ; le projectile en est loin
   (vol vers un autre système) : dipôle et dérive du centroïde sous le millimètre (même calcul que (b)). **Système de la
   cible** : `δ_B` n'agit **que sur le projectile**, comme un supplément du GM de la planète, donc placé en `r_P` et non en
   `r_B` ; les lunes du bac à sable gardent `μ_P'` (porté par la planète du bac à sable, `δ_B` décalerait leur moyen mouvement :
   Titan à 23,6 s de `TOL-24`, mesuré par physics-dev). Écart au produit : le dipôle, qui agit ici près du système. Borne
   instantanée à la distance de la lune cible : 4,0 × 10⁻¹¹ m s⁻² (Titan), 1,5 × 10⁻¹¹ (Triton), **4,1 × 10⁻⁸ (Charon)** ; à la
   surface de la planète (valeur exacte, incidence la plus défavorable) : 3,7 × 10⁻⁷ m s⁻² (Saturne, 3 × 10⁻⁸ de `μ_S/R²`),
   4,5 × 10⁻⁵ (Pluton). Effet intégré (équation variationnelle sur un an, modèle plan planète + lune dominante circulaire,
   orbites de projectile de 0,6 à 3 fois le rayon orbital de la lune, `e` = 0 et 0,3, sans rencontre à moins de 0,1 rayon
   orbital) : écart de position **≤ 4,2 km** pour Saturne (1,06 s à 1,5 `v_lib` de Titan), ≤ 0,23 km pour Neptune (0,10 s) ;
   les orbites qui frôlent la lune donnent les plus grandes valeurs (amplification par les rencontres). Mesuré au pire cas du
   domaine sur Titan (`TOL-24`, `ca107_titan_worst_case_of_the_domain`) : résidu au-delà de `Δt₀` ≤ 0,107 s ; `Δt₀` + borne
   = 2,55 s < 10 s. Accepté pour Jupiter, Saturne, Uranus et Neptune. **Pluton–Charon n'est pas couvert** : le binaire rend
   les orbites de projectile chaotiques, la linéarisation n'a pas de sens (écart de 4 × 10⁹ m dans le même calcul) et le
   dipôle à la distance de Charon vaut 1,6 × 10⁻⁵ du champ `μ_S/d²`, contre 1,6 × 10⁻⁹ pour Saturne à celle de Titan ; aucun tir visé sur Charon ou Pluton n'est
   mesuré. Un vrai point `δ_B` au centroïde `Σ μ_i r_i / μ_S` des corps du système dans le bac à sable supprimerait cet écart.
   Hors de ces trois cas, ajouter `δ_B` à la planète n'est **pas** la loi du produit.

**Résultat (banc 4b rejoué le 2026-12-18 / 19 après le correctif `bdfc2fb`, `measurements/4b/cell-*-optA.txt` ; relu par
l'astrophysicist le 2026-12-19).** Soleil à + 10 ans : 3,037 → **0,390 km** (T0 1976-01-01), 2,796 → 0,314 (1976-07-01),
1,990 → 0,731 (2026-01-01) ; à + 100 ans : 28,91 → 10,39 et 27,18 → 11,25 km. **Contrôle décisif** : hors Terre et Lune, le
global d'E1.2 retrouve celui d'E1.1. Sur les 180 lignes communes (Soleil, Mercure, Vénus, Mars, Cérès, Pallas, Vesta et les 5
barycentres ; 4 T0, + 1, + 10, + 100 ans), l'écart à la Q4 d'E1.1 (`measurements/4a/q4-ignored-sim.log`, 14 corps, GM de DE440)
est d'au plus **0,27 m** (Mercure, 1976-07-01, + 100 ans : 17,7363 contre 17,7366 km). En relatif, il ne dépasse pas 10⁻⁴, sauf
sur une valeur de 2 m (Saturne, 2076, + 1 an). Seules la Terre (J2 terrestre) et la Lune s'en écartent, et ce sont les deux
différences voulues. Les « dégradations » sous seuil (Mars à + 100 ans 20,07 → 21,79 km ; Mercure à + 10 ans 1,33 → 1,97 km ;
barycentre d'Uranus à + 10 ans 1,32 → 2,97 km ; barycentre de Jupiter à + 10 ans 6,59 → 10,66 km ; Pallas à + 10 ans 1,03 →
2,19 km) sont exactement les valeurs d'E1.1 (21,79 ; 1,988 ; 2,972 ; 10,660 ; 2,187). L'erreur du point B trop léger, un vecteur
de mode commun (voir plus haut), s'ajoutait à l'erreur propre de chaque corps et la compensait par endroits. Ce que montrent ces
lignes, c'est l'erreur propre du modèle d'E1.1. Elles ne signalent aucun défaut du correctif.

**Valeurs attendues** (km³ s⁻² ; `GM_k` lu dans `data/bodies/bodies.json`, `μ_S` = `system_gm_m3_per_s2` de
`data/ephemeris-subsystems/1976.json`, relus le 2026-12-18 ; `δ_B` calculé) :

| Système | `GM_B^glob` = `GM_k` DE440 | `μ_S` (éphéméride de satellites) | `δ_B` | `δ_B / GM_k` | Contenu de `δ_B` |
|---|---|---|---|---|---|
| Mars (4) | 42 828,37581575612 | 42 828,37581575612 (`GM4`) | 0 | 0 | — |
| Jupiter (5) | 126 712 764,1000000 | 126 712 761,8414429 (JUP365) | +2,258557 | +1,78 × 10⁻⁸ | JUP365 contre DE440 (aucune abandonnée dans JUP365) |
| Saturne (6) | 37 940 584,84180001 | 37 940 462,35714089 (SAT441) | **+122,484659** | +3,23 × 10⁻⁶ | Hypérion 0,3704914 + Japet 120,5151060 + Phœbé 0,5547860 = 121,4403834 (SAT441, [constantes.md](constantes.md#gm-des-planètes-au-corps-et-des-lunes)) ; reste +1,0442757 (SAT441 contre DE440) |
| Uranus (7) | 5 794 556,4 | 5 794 560,687594262 (URA182) | −4,287594 | −7,40 × 10⁻⁷ | URA182 contre DE440 |
| Neptune (8) | 6 836 527,100580402 | 6 836 531,640925203 (NEP098) | −4,540345 | −6,64 × 10⁻⁷ | NEP098 contre DE440 |
| Pluton (9) | 975,5000000000002 | 975,4272614547626 (PLU060) | +0,0727385 | +7,46 × 10⁻⁵ | Nix, Hydra, Kerberos, Styx 0,0036050 (PLU060) ; reste +0,0691336 |

Les incertitudes des `GM_k` de DE440 restent **NON VÉRIFIÉES** (table d'incertitudes de [DE440] non relue). **Conséquence
d'ADR-0029** : l'invariant « le global voit un point de GM égal à la somme des GM du système » se lit désormais « GM du système
physique (DE440) » ; le sous-système garde son barycentre à l'origine avec `μ_S`. Le global d'E1.2 n'est toujours pas
bit-identique à celui d'E1.1 (J2 terrestre), mais ses GM de barycentre redeviennent ceux d'E1.1.

### 4.3 Uranus : J2 tranché (R28)

Le fichier `ura184_part-1.cmt` (NAIF, 2025-09-25) fusionne deux solutions : les corps 701 à 705 et 799 viennent de `ura183.bsp`,
lui-même tiré de `ura182.bsp` (résumé « URA182.21 », DE442, `J702 = 3,508966976546036 × 10⁻³`, `J704 = −3,579347133056984 × 10⁻⁵`,
`RADIUS = 25 559 km`) ; le bloc « URA184 » (`J702 = 4,035987277058390 × 10⁻³`) est la solution des petites lunes 706 à 715
(`ura184.rocks.bsp`, données d'imagerie Voyager), dont les lunes majeures ne sont pas des corps intégrés. **Retenu : URA182.21**
(GM et zonaux) pour Uranus et ses 5 membres, cohérent avec les vecteurs servis par Horizons (`ura184_merged`). Oracle : Uranus
5 lunes avec J2 URA182 : 0,4 à 14 km à + 1 an ; avec 4,036 × 10⁻³ : 300 à 12 700 km. Sens physique de 4,036 × 10⁻³ (J2 effectif
des lunes majeures pour l'intégration des petites lunes ?) : **NON VÉRIFIÉ**, sans effet sur le choix. Conséquence pour D99 :
l'écart « inexpliqué » de Miranda venait de ce J2 (13,8 km à + 1 an avec URA182) ; Miranda entre comme 12ᵉ lune (D112).

## 5. Masses-tests : règle P-B, `R_PB` et J2

### 5.1 `R_PB`

Une masse-test voit les membres (et le zonal de la planète) à l'intérieur de `R_PB`, le barycentre seul au-delà de `1,25 R_PB`, et
un mélange continu des deux entre les deux (raccord C², ci-dessous ; remplace le choix par sous-pas d'ADR-0029 § 5, amendement de
l'architecte).
Borne de l'erreur quadripolaire du barycentre seul : `|δa| ≤ 3 Q / d⁴` avec `Q = Σ_m μ_m a_m² + μ_P J2 R_ref²` (le J2 de la planète
est perdu aussi au-delà de `R_PB`). `R_PB = (3 Q / a_lim)^{1/4}`, `a_lim = 10⁻¹³ m s⁻²` (seuil d'ADR-0029 et de D100).

| Système | `Q` (m⁵ s⁻², calcul) | `R_PB` calculé | **`R_PB` retenu** | `R_app` du J2 (§ 5.2) | `R_H` (2026) |
|---|---|---|---|---|---|
| Jupiter | 4,9 × 10³¹ | 1,307 au | **1,31 au** | 0,869 au | 0,356 au |
| Saturne (Titan) | 1,6 × 10³¹ | 0,972 au | **0,98 au** | 0,606 au | 0,435 au |
| Uranus | 1,4 × 10²⁹ | 0,301 au | **0,31 au** | 0,168 au | 0,476 au |
| Neptune | 1,9 × 10²⁹ | 0,329 au | **0,33 au** | 0,173 au | 0,771 au |
| Pluton | 4,1 × 10²⁵ | 0,0395 au | **0,040 au** | — | 0,048 au |

`a_m` : distance planétocentrique au 2026-01-01 (Horizons). ADR-0029 citait 1,24 au pour Jupiter (J2 omis) et 0,97 au pour Saturne
(Japet inclus) ; les valeurs retenues les remplacent. Les valeurs sont des **constantes** (pas recalculées après un événement : un
événement qui grossit `Q` d'un facteur f déplace `R_PB` de `f^{1/4}` ; l'erreur reste `≤ a_lim f` au-delà, consigné).

**Raccord C² entre `R_PB` et `R_out = 1,25 R_PB` (décision technique de l'orchestrateur, 2026-11-24).** La bascule par sous-pas
(version du 2026-11-23) rendait le modèle dépendant de la grille de pas : la règle et une référence plus fine ne basculent pas aux
mêmes instants, et ce saut de `≤ a_lim`, tenu un sous-pas de plus ou de moins à chaque traversée, s'accumule (sonde du
2026-11-24 : 17 à 149 m à + 20 ans entre deux calculs P-B de même modèle après Soleil × 1,5 à × 2, contre ≤ 1,73 m sans bascule).
Le raccord rend la force fonction de la seule position : la trajectoire converge quand le pas diminue.

$$\mathbf a = \mathbf a_{\rm glob,\,sans\ B} + \mathbf a_B + w(d)\,\big(\mathbf a_{\rm membres} + \mathbf a^{\rm Z}_P - \mathbf a_B\big),\qquad
s = \frac{d - R_{PB}}{0{,}25\,R_{PB}},\quad
w = \begin{cases}1 & s \le 0\\ 1 - s^3(10 - 15s + 6s^2) & 0 < s < 1\\ 0 & s \ge 1\end{cases}$$

- `a_B` : attraction du point barycentre (GM `GM_B^glob` = `μ_S + δ_B`, § 4.2) ; `a_membres` : somme des attractions des membres
  (planète effective `μ_P'` et lunes, anneau du sous-système) et du point résiduel `δ_B` en `r_B` (§ 4.2, règle 4) ; `a^Z_P` : zonal J2, J4 de la planète (§ 3.3, `μ_P` seul, pôle de début de sous-pas
  comme aujourd'hui) ; `a_glob, sans B` : les autres corps du global ; 1PN solaire ensuite, inchangé.
- **`w` est calculé à chaque nœud**, avec `d = |x_n − r_B(t_n)|` (position du nœud, barycentre au même instant). Membres et zonal
  ne sont évalués qu'aux nœuds où `w > 0`. Aucun état par masse-test, aucun choix par sous-pas : déterministe et indépendant du
  nombre de fils (D2, D4). `w` est C² en `d` (dérivées première et seconde nulles en `s` = 0 et 1) ; le saut de dérivée troisième
  porte sur une différence `≤ a_lim`, sans effet sur la convergence d'IAS15.
- Erreur de modèle : nulle sous `R_PB` (les membres sont exacts) ; dans la couronne, `(1 − w)·|a_membres + a^Z − a_B| ≤ a_lim`,
  puisque `d ≥ R_PB` ; au-delà, `≤ a_lim (R_PB/d)⁴` comme avant (`TOL-72` inchangé). Le raccord ne change donc pas l'erreur de
  modèle « barycentre seul » au-delà de `R_PB` : mesurée à 27 m sans événement et jusqu'à 0,8 km après Soleil × 2 à + 20 ans
  contre les membres toujours vus ([evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement)),
  elle est **publiée** (D119, [precision-annoncee.md § 8](precision-annoncee.md#8-lunes-et-planètes-au-corps-e12)) ; mesure du
  raccord C² : 27,3 m sans événement, 367 à 806 m après Soleil × 1,5 à × 2, 42 à 198 m au cas 3 ; piste de réduction mesurée, non
  retenue, au § 5.3.

**À l'intérieur de `R_PB` : plafond de pas intérieur `dt_in` (D118, 2026-11-24).** Une masse-test qui voit les membres d'un
système ressent leur quadripôle oscillant (périodes `P_m/2`, 0,885 j pour Io). Le `dt_max` global de D61/D110 (8 à 32 j) ne le
résout pas, et le critère PRS23 d'IAS15, relatif à `|a|` (dominé par le Soleil), ne voit pas un terme de ~10⁻¹² m s⁻² : aucun
raffinement. L'erreur de quadrature d'un forçage non résolu est d'ordre `a_q dt` à chaque pas : elle **n'est pas** bornée par
l'amplitude forcée `A(d) = Σ_m (μ_m/μ_S) a_m⁵/d⁴` (1,5 cm à 0,65 au de Jupiter). La version du 2026-11-23 de ce paragraphe
l'affirmait : **c'était faux**, et le rejeu de `TOL-53` au banc B0 l'a montré (351 m pour une masse-test à 0,5 `R_PB` de Jupiter,
2 382 m pour Saturne, 1 881 à 5 838 m pour Soleil × 1,5 à × 2 ; [evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement)).

Règle (terme des paires de D61 évalué à la distance réelle de la masse-test au lieu de 1 au) :

$$\xi_m(d) = \frac{\mu_{P'}\,\mu_m}{(\mu_{P'}+\mu_m)^2}\ a_m \Big(\frac{a_m}{d}\Big)^4, \qquad
D_m(d) = \frac{P_m}{2{,}7}\ F(e_m)\ \Big(\frac{\xi_0}{\xi_m(d)}\Big)^{1/8,5}$$

$$dt_{in} = \Big\lfloor \min\big(dt_{\max},\ \min_{s\ \text{vu}}\ \min_{m \in s,\ \text{liée}} D_m(d_s)\big) \Big\rfloor_{2^k\,\text{j}}$$

- **Distance utilisée : la plus petite distance atteignable pendant le sous-pas candidat**, bornée en ligne droite, calculée au
  début du sous-pas ; le plafond vaut jusqu'à `R_out = 1,25 R_PB` (couronne du raccord comprise). Pour un pas candidat `δ` et chaque
  système `s` : `d_min,s(δ) = max(d_s − |v − v_B,s| δ, d_plancher,s)`, avec `d_s = |x − r_B,s|`, `x`, `v` l'état de début, `r_B,s`,
  `v_B,s` le barycentre au nœud 0 (dérivée du polynôme global ; à défaut, `|v| + |v_B,s|` majore `|v − v_B,s|`, plus prudent) et
  `d_plancher,s = 0,1 R_H,s` (valeurs 2026 du tableau : Jupiter 0,0356 au, Saturne 0,0435, Uranus 0,0476, Neptune 0,0771, Pluton
  0,0048 ; en deçà, le limiteur de rencontre fixe le pas). Boucle, déterministe :

  ```text
  δ = dt_max
  répéter :
    retenus = { s : d_min,s(δ) ≤ R_out,s }
    c = min( δ, min_{s ∈ retenus} min_{m ∈ s, liée} D_m(d_min,s(δ)) )
    si floor_pow2_days(c) ≥ δ : sortir          ; δ accepté
    δ = floor_pow2_days(c)                      ; d_min,s croît quand δ baisse : au plus 15 tours (plancher 2⁻¹⁰ j)
  dt_in = δ ; systèmes retenus = ceux du dernier tour
  ```

  Une masse-test à `d_s ≤ R_out` est toujours retenue. Une masse-test non retenue ne peut pas atteindre `R_out` pendant le
  sous-pas en ligne droite ; si sa trajectoire courbe y entre quand même, `w` reste calculé par nœud (modèle cohérent) avec un pas
  un peu long, au bord de la couronne où `w` ≈ 0. D118 dit « distance à la planète » : l'écart planète–barycentre (≤ 10⁵ km hors
  Pluton, 2 100 km pour Pluton) ne change aucun arrondi de puissance de deux à ces distances ; le barycentre est retenu.
  Coût : l'anticipation retient aussi des masses-tests du jeu d'E1.1 qui approchent `R_out` (ceinture extérieure près de la
  conjonction avec Jupiter) ; mesuré en B0-5 officiel (`measurements/b0/runs/official/b0-5-tmcost.md` l. 12, 13) : rapport des
  temps ×1,078 (1 fil) et ×1,123 (6 fils), seuil D111 ×1,2.
- Pour chaque lune `m` du système (pas la planète, pas les lunes repliées : leur `ΔJ_n` est statique) : `(lié, a_m, e_m, P_m)` =
  grandeurs osculatrices du couple planète effective `P'`–lune `m`, `μ = μ_P' + μ_m`, **même fonction `osc` que D61**
  ([evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement)), sur les états `ρ` du
  sous-système ; une lune non liée (`ε ≥ 0` ou NaN) est sautée. `F(e)`, `ξ₀` = 10 m, 2,7, 8,5 : constantes de D61, sans changement.
- Les `(a_m, e_m, P_m, μ)` sont **figés** quand `dt_max` est calculé (création de la région, tout événement massif, tout
  événement sur un membre, toute dissolution) et portés par le snapshot avec `dt_max` : `dt_in` est une fonction pure de ces
  constantes et de l'état de début. `⌊·⌋` : plus grande puissance de deux de jours ≤ argument, plancher `2⁻¹⁰` j ; `pow` = `det_math::pow`,
  systèmes et lunes en ordre d'indice croissant. Le pas choisi reste une puissance de deux ≤ `dt_max` : grille ADR-0009 inchangée.
- Le plafond s'applique au sous-pas qui commence ; IAS15 peut toujours choisir plus court (niveau plus fin), jamais plus long.
  Le limiteur de rencontre garde la priorité s'il est plus court.

Valeurs (calcul, états `500@b` du 2026-01-01, GM des éphémérides de satellites) :

| Système (lune qui fixe `dt_in`) | à `R_PB` | 1 au | 0,65 au | 0,3 au | 0,1 au | 0,05 au | 0,02 au |
|---|---|---|---|---|---|---|---|
| Jupiter (Io) | 4 j (4,83) | 4 j | 2 j (3,47) | 2 j | 1 j (1,44) | 1 j | 0,5 j |
| Saturne (Titan) | 16 j (16,8) | — | 8 j (13,8) | 8 j | 4 j | 4 j | 2 j |
| Uranus (Ariel) | 4 j (6,39) | — | — | 4 j | 2 j | 2 j | 1 j |
| Neptune (Triton) | 4 j (7,78) | — | — | 4 j | 4 j | 2 j | 2 j |
| Pluton (Charon) | 8 j (8,36) | — | — | — | — | — | 4 j |

**Mesure de repliement** (modèle jouet, 2026-11-24 : Soleil fixe, barycentre jovien sur orbite circulaire à 5,2 au, quatre
Galiléennes circulaires, collocation de Gauss-Radau à 8 nœuds à pas fixe, soit IAS15 convergé ; masse-test à 0,5 `R_PB` dans la
géométrie du cas 3 de `TOL-53`, sous `R_PB` 8 % des 20 ans ; écart à + 20 ans contre `dt` = 0,25 j) :

| `dt` | 32 j | 16 j | 8 j | 4 j | 2 j | 1 j |
|---|---|---|---|---|---|---|
| Barycentre seul | 4,1 m | 2,0 m | 0,89 m | 0,39 m | 0,025 m | 0,034 m |
| Membres (P-B) | 177 m | 174 m | 4,8 m | 0,51 m | 0,11 m | 0,059 m |
| Membres toujours vus | 197 m | 178 m | 5,6 m | 0,46 m | 0,23 m | 0,020 m |
| Règle `dt_in` (32 j hors de `R_PB`) | 4,7 m (443 pas contre 228 à 32 j) | | | | | |

Le plancher du jouet (4,1 m, barycentre seul à 32 j) vient du pas fixe ; IAS15 adaptatif fait 0,4 m sur Pandora (témoin `TOL-53`).
Le résidu de la règle est donc au plancher : la part des lunes est ≲ 1 m. La règle donne 2 j à 0,65 au là où 8 j suffit dans le
jouet : marge ~4 en pas, comme la calibration de D61. La bascule P-B (décalage de grille entre règle et référence) ne pèse pas :
P-B et « toujours vus » font le même écart. Saturne (8 j à 0,49 au, période du quadripôle de Titan 8 j) n'est pas dans le jouet : vérifiée au rejeu officiel de `TOL-53`
(cas 3, Saturne 0,5 / 1,5 `R_PB` : 0,052 / 0,000 m, `measurements/b0/runs/official/b0-5-tol53.md` l. 44, 45). Coût : seules les
masses-tests sous `R_PB` le paient ; le jeu d'E1.1 n'y passe presque jamais (B0-5 officiel, l. 12 et 13 de `b0-5-tmcost.md` :
rapport des sous-pas 1,0000 et 1,0025, des évaluations de force 0,9999 et 1,0019, à 1 et 6 fils), D111 et B0-2 tenus en nominal.

**Limiteur et contact.** Les membres des **systèmes retenus** par la boucle de `dt_in` (donc de tout système à `d_s ≤ R_out`,
couronne comprise) sont des candidats du limiteur de rencontre
([masses-tests-pas-decouples.md § 2.5](masses-tests-pas-decouples.md#25-rencontres-proches--limiteur-de-rencontre-généralisé-obligatoire)),
chacun avec son GM et son rayon, à la place du barycentre de ce système ; c'est en particulier le cas sous `R_H`, où le limiteur fixe
le pas des passages proches (D118). Ensemble fixé au début du sous-pas, comme les candidats du global. La détection de collision
EF-24 porte sur les membres (prototype B0 : limiteur des membres présent depuis `7795aa5`, contact à vérifier). Passages proches : domaine de `TOL-35b`. Le modèle « barycentre seul » au-delà de `R_PB` reste
borné par `TOL-72` (test d'accélération).

### 5.2 J2 des masses-tests (rayon d'application)

- Planète d'un sous-système : la masse-test ressent J2, J4 avec le même poids `w(d)` que les membres (§ 5.1, raccord). Cohérent
  car `R_PB > R_app` pour les 4 géantes.
- Corps aplati du global (Terre, Mars, Mercure, Vénus, planète d'un système dissous) : la masse-test ressent son J2 (J4) avec un
  poids `w_app(d)`, `d = |x − r_P|`, `R_app = (3 μ_P |J2| R_ref² / a_lim)^{1/4}` : Terre 4,79 × 10⁶ km (0,032 au), Mars
  2,32 × 10⁶ km, Mercure 6,67 × 10⁵ km, Vénus 1,12 × 10⁶ km.
- **Raccord C² sur [`R_app`, 1,25 `R_app`] (revue CA-99, 2026-11-25 ; remplace la bascule au début du sous-pas)** :
  `a = a_sans zonal + w_app(d) a^Z_P`, `w_app` = même quintique que § 5.1 avec `s = (d − R_app)/(0,25 R_app)` ; `w_app` calculé
  **à chaque nœud** avec `d = |x_n − r_P(t_n)|` (position du nœud, planète au même instant), `a^Z_P` évalué seulement où
  `w_app > 0`. Même règle pour les corps massifs du global (à chaque évaluation de force, réaction `(μ_i/μ_P)` comprise).
  **Raison** : la bascule est le mécanisme que D118 a retiré pour `R_PB` (sonde du 2026-11-24 : 17 à 149 m à + 20 ans entre deux
  calculs de même modèle, § 5.1). Ordre de grandeur pour `R_app` (estimation) : un saut de `a_lim` tenu un sous-pas `h` de plus ou
  de moins change la vitesse de `a_lim h`, soit 6,9 × 10⁻⁸ m s⁻¹ pour `h` = 8 j, et la position, par la dérive le long de
  l'orbite (~`3 δv t`), de ~130 m à + 20 ans **par traversée** ; un géocroiseur traverse `R_app,Terre` deux fois à chaque passage
  à moins de 0,032 au. C'est du même ordre que `TOL-53` (40 m) et que l'écart que D118 a supprimé : la bascule ne suffit pas.
  **Erreur de modèle** : nulle sous `R_app` ; `≤ (1 − w_app) |a^Z| ≤ a_lim` dans la couronne ; `≤ a_lim (R_app/d)⁴` au-delà
  (inchangé). Coût : celui de la bascule (zonal évalué dans 1,25³ ≈ 2 fois le volume, une multiplication de plus). La force
  devient une fonction de la seule position : la trajectoire converge quand le pas diminue (D2, D4 inchangés). Code concerné :
  lot 1b (J2 terrestre des masses-tests, D113) ; `TOL-67` couvre la formule, le contrôle de `w_app` est celui du raccord de § 5.1.
- **Effet attendu sur les masses-tests d'E1.1** : J2 terrestre pendant une rencontre proche (Apophis 2029 : `a_J2 ≈ 1,3 × 10⁻⁵ m s⁻²`
  à 38 000 km, estimation) change la trajectoire en aval. Le modèle de force des petits corps d'Horizons inclut-il J2 terrestre :
  **vérifié pour Apophis (en-tête EOBL), défaut non documenté, confirmé empiriquement** (revue du lot 1b, 2026-11-28) :
  - **Apophis, vérifié** : l'en-tête Horizons de 99942 (API, requête du 2026-11-27, solution JPL#220, perturbateurs SB441-N16)
    porte « Non-default Earth gravity model (EOBL_LIM= au): EOBL_LIM= 1.000, EOBL_MOD = 2x0 (J2 only) » : J2 terrestre seul, à
    moins de 1 au de la Terre.
  - **Défaut, non documenté** : les autres objets interrogés (153814, 308635, 3122) n'ont pas cette ligne, et le manuel Horizons
    (https://ssd.jpl.nasa.gov/horizons/manual.html, relu le 2026-11-28) ne décrit ni EOBL ni le champ de la Terre du modèle par
    défaut : **NON VÉRIFIÉ** par une source écrite.
  - **Confirmé empiriquement** (Pandora contre états Horizons stockés) : jour du périgée d'Apophis 2029-04-13 → 04-14, 580 m sans
    J2, 0,044 m avec ([`TOL-48`](tolerances.md#corps-étoiles-repères-temps), `measurements/e12-1b/tol48-fenetres-*.csv`) ; 308635, 16,9 m → 2 mm
    sur la même paire ; 153814 (rencontre de 2028 à 249 000 km), écart à + 10 ans 265 → 42 km (`measurements/e12-1b/ca114c-geocroiseurs.csv`).
    Contrôle indépendant : deux corps + J2 depuis l'état Horizons du 2029-04-13 00:00 TDB, effet du J2 sur ce jour 584 m.
  - **Littérature** : Giorgini et al. 2008, « Predicting the Earth encounters of (99942) Apophis », Icarus 193:1-19,
    doi:10.1016/j.icarus.2007.09.012, § 3.1.2.3 et Table 8 (PDF relu le 2026-11-28) : J2 seul contre point matériel, 18 887 km
    sur la position d'Apophis au 2036-04-13 ; « Earth J2 oblateness is the minimum gravity-field model required ». Calcul de
    l'astrophysicist (Soleil, Terre, Lune, Apophis, départ Horizons 2029-04-10) : 19 317 km au 2036-07-02 pour le J2 sur Apophis
    seul ; avec aussi le J2 sur la Lune (Terre déplacée de 0,645 km au 2029-04-10), 5 379 km, contre 5 423 km mesurés par Pandora
    (CA-114 (c)) : la position d'Apophis après 2029 dépend de celle de la Terre à mieux que le km, ce n'est pas un indicateur de
    précision.

  `TOL-38`, `TOL-40` et `TOL-40b` rejoués avec J2 actif : identiques aux valeurs publiées à tous les chiffres affichés (les
  propagations de ces contrôles ne traversent pas de fenêtre à moins de 0,05 au) ; `TOL-48` amélioré (ci-dessus). Journaux
  `measurements/e12-1b/closure-avec-j2.log` et `closure-sans-j2.log`.

<a id="53-piste-b--champ-lointain-quadripolaire-moyen-piste-à-mesurer-non-retenue"></a>

### 5.3 Piste (b) : champ lointain quadripolaire moyen (mesurée, non retenue, D119)

**Statut : mesurée, non retenue (D119, owner, 2026-11-24).** Le produit garde le raccord C² seul (§ 5.1) : membres sous `R_PB`,
barycentre seul au-delà de `R_out`, et l'erreur de modèle qui en résulte est **publiée**
([precision-annoncee.md § 8](precision-annoncee.md#8-lunes-et-planètes-au-corps-e12)). La piste reste codée mais désactivée
(`PbConfig.quadrupole_far` = faux) ; la formulation ci-dessous est conservée comme spécification de cette option. Mesure et coût :
paragraphe « Mesure du 2026-11-24 » en fin de section. But initial : réduire l'erreur de modèle du barycentre seul (27 m sans événement, 0,2 à 0,8 km après Soleil × 1,5 à
× 2, à + 20 ans, contre les membres toujours vus) en ajoutant la **partie séculaire** du quadripôle du système, sans terme oscillant :
donc sans repliement, sans plafond de pas.

**Champ au-delà de `R_PB`, à la place de `a_B` seul.** Pour chaque système `s`, autour du barycentre (`r = x − r_B`, `r = |r|`) :

$$U_s = \frac{\mu_S}{r} - \sum_k \frac{Q_k}{r^3}\,P_2(\hat{\mathbf r}\cdot\hat{\mathbf k}_k)
= \frac{\mu_S}{r} - \frac{3\,\mathbf r^{\mathsf T}\mathbf M\,\mathbf r}{2\,r^5} + \frac{Q_{\rm tot}}{2\,r^3},\qquad
\mathbf M = \sum_k Q_k\,\hat{\mathbf k}_k\hat{\mathbf k}_k^{\mathsf T},\quad Q_{\rm tot} = \sum_k Q_k$$

$$\mathbf a_{B,Q} = \nabla U_s = -\frac{\mu_S}{r^3}\mathbf r - \frac{3}{r^5}\mathbf M\mathbf r
+ \frac{15\,(\mathbf r^{\mathsf T}\mathbf M\mathbf r)}{2\,r^7}\mathbf r - \frac{3\,Q_{\rm tot}}{2\,r^5}\mathbf r$$

Même convention que § 3.3 (`a = ∇U`, `J2 > 0` pour un corps aplati) ; contrôles pour un seul terme : à l'équateur
`a = −(3/2) Q/r⁴ r̂`, au pôle `+3 Q/r⁴ r̂`. Un tenseur 3 × 3 par système et par sous-pas : une évaluation de force coûte environ un
corps de plus.

| Terme `k` | `Q_k` (m⁵ s⁻²) | Axe `k̂_k` |
|---|---|---|
| Planète | `μ_P J2_P R_ref²` (J2 et `R_ref` de [constantes.md](constantes.md#zonaux-et-rayons-de-référence), `μ_P` seul ; J4 omis : `∝ r⁻⁶`, ≤ 10⁻³ du terme J2 à `R_PB`) | pôle de la planète (§ 3.7) |
| Chaque lune simulée `m`, liée | `½ μ_red,m a_m²`, `μ_red,m = μ_P' μ_m/(μ_P' + μ_m)` | normale à l'orbite osculatrice `ĥ_m = h/|h|` (le signe est sans effet : `P₂` est pair) |
| Chaque lune repliée `f` (toutes, sans la condition de § 3.5) | `½ μ_f a_f²` (`a_f` de § 3.5) | pôle de la planète |

- **J2 équivalent d'une lune** : anneau circulaire moyen de son orbite. Le développement multipolaire d'un anneau de masse `μ` et de
  rayon `a` donne `J_n = −(μ/μ_ref)(a/R)^n P_n(0)` (même formule que § 3.5), soit pour `n` = 2 : `μ_ref J2 R² = ½ μ a²`. Pour le
  couple planète–lune autour de leur barycentre, la masse de l'anneau est la masse réduite (le quadripôle d'un couple vaut
  `μ_red a²`). **Source** : développement multipolaire classique (calcul) ; pas de référence publiée relue ; la formule se vérifie
  par `TOL-67` (formule contre précision étendue). `R_ref` n'intervient qu'à travers `Q_k` : la valeur de la planète convient
  (Pluton : 1 188,3 km, sans J2 propre).
- **Plan de référence : l'orbite instantanée de chaque lune, ni l'équateur ni le plan de Laplace.** Le terme est une moyenne sur une
  période orbitale ; le plan de Laplace ne gouverne que la précession lente de ce plan, que le recalcul ci-dessous suit. Triton
  (rétrograde, `i` ≈ 157° sur l'équateur de Neptune) : son anneau est incliné d'environ 23° sur l'équateur ; le sens rétrograde ne
  change rien (même anneau). Sa précession nodale (plusieurs siècles, **NON VÉRIFIÉE**) peut faire tourner l'axe de quelques degrés
  en 20 ans.
- **Instant d'évaluation** : `a_m`, `ĥ_m` (fonction `osc` de D61 sur `ρ_m − ρ_P'`, `ρ̇_m − ρ̇_P'`, lus sur l'anneau du sous-système)
  et le pôle de la planète sont évalués **au début de chaque sous-pas** de la masse-test ; `M` et `Q_tot` sont tenus pendant le
  sous-pas. Lune non liée : aucun terme.
- **Négligé** : excentricités (erreur relative de l'ordre de `e²` : Titan 0,1 %), termes croisés entre lunes (ordre `μ_m μ_n/μ_P²`,
  résonance de Laplace comprise), J4 et anneaux d'ordre 4, décalage planète–barycentre du terme J2 (octupôle). Sous `R_PB`, la vue des
  membres reste sans `ΔJ_n` des repliées (`pb.rs`) : l'écart de modèle entre les deux côtés est absorbé par le raccord.
- **Raccord** : celui de § 5.1, tel quel, avec `a_B` remplacé par `a_B,Q` :
  `a = a_glob, sans B + a_B,Q + w(d)(a_membres + a^Z_P − a_B,Q)`. Plus loin, le terme quadripolaire est éteint par un second raccord
  quintique de même forme sur [`R_far`, 1,25 `R_far`], avec `R_far,s = (3 Q_tot,s / 10⁻¹⁵ m s⁻²)^{1/4}` (≈ 3,2 `R_PB`), calculé par
  nœud ; au-delà, barycentre seul (erreur ≤ 10⁻¹⁵ m s⁻²).
- **Critère attendu** (sonde B0, même protocole que le tableau de
  [evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement)) : écart du produit avec la piste (b)
  aux membres toujours vus, convergés (1 j, ou ¼ du plafond), à + 20 ans, sur le témoin, Soleil × 1,5, × 1,75, × 2 (8 phases) et le
  cas 3. **Adoption proposée à l'owner si** le pire écart est ≤ 40 m sur tous ces cas (sans la piste, avant le raccord : 27, 622,
  515, 807 m), avec `TOL-53` toujours tenu et B0-5 ≤ ×1,2 (D111) ; sinon, présentation du gain mesuré. Contrôle d'accélération :
  `|a_B,Q − ⟨a_membres + a^Z_P⟩_T|` à `R_PB` et 2 `R_PB`, 26 directions, moyenne sur la période du membre le plus lent : doit
  retomber au résidu des termes négligés, très sous `a_lim`.

**Mesure du 2026-11-24 (banc B0, développement, non officielle).** Rapports : raccord seul
`measurements/b0/runs/dev/b0-5-tol53.md` et `b0-5-tmcost-raccord.md` ; avec la piste (b) `measurements/b0/runs/dev/far/b0-5-tol53.md`
et `b0-5-tmcost-raccord-far.md` ; contrôle d'accélération `measurements/b0/runs/dev/b0-far-accel.md`. Machine non renseignée,
arbre modifié : chiffres de développement. Pire masse-test à + 20 ans, produit (règle `dt_max` + `dt_in`) contre la vérité (membres
toujours vus) ; cas 3 : P-B contre membres toujours vus, tous deux à `dt` = 1 j.

| Cas | Raccord seul (retenu) | Avec la piste (b) | Gain |
|---|---|---|---|
| Témoin (aucun événement) | 27,3 m | 8,2 m | ×3,3 |
| Soleil × 1,5 | 367 m | 16,2 m | ×23 |
| Soleil × 1,75 | 794 m | 12,7 m | ×63 |
| Soleil × 2 | 806 m | 31,5 m | ×26 |
| Cas 3, Jupiter 0,5 / 1,5 `R_PB` | 160,8 / 42,4 m | 2,6 / 2,0 m | ×61 / ×21 |
| Cas 3, Saturne 0,5 / 1,5 `R_PB` | 198,1 / 104,5 m | 4,1 / 9,2 m | ×48 / ×11 |
| `TOL-53` (erreur de pas, tous cas) | PASS, pire 5,08 m (Lune × 30) | PASS, pire 5,08 m | — |
| B0-5, jeu d'E1.1, rapport des temps (min, 1 et 6 fils ; médianes) | ×1,12 et ×1,09 ; ×1,11 et ×1,12 : **PASS** D111 | ×1,28 et ×1,26 ; ×1,28 et ×1,19 : **FAIL** D111 (≤ ×1,2) | — |

Contrôle d'accélération (moyenne sur la période du membre le plus lent, 26 directions, pire système) : piste (b) ≤ 0,010 `a_lim`
à `R_PB`, ≤ 0,001 `a_lim` à 2 `R_PB` ; barycentre seul 0,42 à 0,58 `a_lim` à `R_PB`, 0,026 à 0,036 `a_lim` à 2 `R_PB` (borne
`(R_PB/d)⁴` = 0,0625). La piste fait ce qu'elle promet : critère de précision (≤ 40 m partout) tenu, `TOL-53` inchangé. Elle
échoue sur le coût : les rapports de temps ×1,19 à ×1,28 dépassent le ×1,2 de D111, alors que les sous-pas (rapport 1,0000) et les
évaluations de force (1,0002) ne changent pas ; le surcoût vient de l'évaluation par nœud du champ quadripolaire et du calcul
de `M` par sous-pas (cause présumée, non profilée). **Décision D119** : raccord seul, erreur de modèle publiée, piste (b)
non retenue. Elle se rouvre si l'owner veut une erreur de modèle sous 40 m à + 20 ans et accepte ce coût, ou après une
optimisation qui ramène B0-5 sous ×1,2 (à remesurer, jamais supposé).

## 6. Hiérarchie : critères de rupture et lune non liée (EF-45)

Évalués en fin de pas du sous-système et à l'instant `t_e` de tout événement massif (ADR-0029 § 4), pour chaque lune i
(pas la planète), sur l'état du sous-système et le polynôme global (en fin de pas) ou l'état du global d'après l'événement (à `t_e`) :

| Motif | Critère | Grandeurs |
|---|---|---|
| `Unbound` | `ε_i = ½ |ρ̇_i − ρ̇_P|² − (μ_P' + μ_i)/|ρ_i − ρ_P| ≥ 0` (strict ≥ ; un `ε` NaN rompt) | énergie osculatrice à deux corps, même définition que l'`osc` de D61 |
| `HillExit` | `|ρ_i − ρ_P| > f_H R_H`, `f_H = 0,5` | `R_H = |r_B − r_☉| (μ_S / 3μ☉)^{1/3}`, instantané |
| `Intrusion` | un corps massif j du global (≠ B) avec `|r_j − r_B| < R_H` ; si B n'est pas lié à l'étoile, **et** `|r_j − r_B| < R_E,j` | même `R_H` ; `R_E,j` : [§ 6.0](#60-intrusion-dans-un-système-non-lié-à-létoile-2026-12-29) |
| `PlanetRemoved` (`planet-removed`) | la planète est retirée (EF-20) | — |
| `LastMoonRemoved` (`last-moon-removed`) | la dernière lune du système est retirée (EF-20, lot 1f) ; la lune nommée dans la dissolution est la dernière retirée | — |

Sans Soleil (retiré, ou GM nul) : `R_H` indéfini, `HillExit` ne s'applique pas ; `Intrusion` s'applique avec `R_E,j` seul (§ 6.0 ; avant le 2026-12-29, aucune intrusion n'était vue). `PlanetRemoved` et `LastMoonRemoved` ne sont pas des critères de pas : ce sont des événements (EF-20), rupture à `t_e` exactement, journalisée `dissolve-subsystem` avec le motif (source d'EF-45). Un corps créé (EF-21) dans la
sphère d'intrusion (`R_H`, ou celle du § 6.0) est une intrusion (ADR-0029 § 4).

Justification des seuils :

- `f_H = 0,5` : limite des orbites progrades initialement circulaires, environ la moitié du rayon de Hill ; presque le double pour les
  rétrogrades (Hamilton & Burns 1991, Icarus 92:118-131, **résumé seul relu** le 2026-12-29, page de l'auteur
  <https://pages.astro.umd.edu/~dphamil/research/abstracts/HamBurns91.html> ; astéroïde sur orbite circulaire, 20 ans). Limites plus
  récentes, plus basses : S-4 et S-5 de [creation-astres.md § 6](creation-astres.md#6-avertissements-de-stabilité). Marge : la lune réelle la plus éloignée de D99 est à
  0,035 `R_H` (Callisto). C'est un seuil de bascule de schéma, pas une prédiction d'échappement.
- `Intrusion` à `R_H` : un intrus du global voit un point au lieu des membres ; à `R_H` de Jupiter (0,356 au au 2026-01-01) l'erreur est
  `3Q/d⁴ = 1,5 × 10⁻¹¹ m s⁻²`, ~50 m sur un mois à distance constante (`½ a t²`). Recalculé le 2026-12-29 ; le texte disait 4 × 10⁻¹¹ et
  ~0,1 m. Plus loin, le sous-système ressent l'intrus exactement (marée).
- Localisation : l'instant consigné est la fin du pas où le critère est vrai pour la première fois (pas de recherche de racine) ;
  retard ≤ un pas du sous-système (Io : ~1,2 h). La dissolution qui suit est un événement de simulation à cet instant exact.
- **Contrôle à `t_e` (précisé le 2026-12-02, revue du lot 1e).** Les critères sont des fonctions de l'état instantané : les évaluer
  à `t_e`, sur l'état d'après l'événement (membres, barycentre recalculé, global coupé à `t_e`), localise la rupture **exactement**,
  sans retard. C'est la règle pour **tous les systèmes vivants** après **tout** événement massif :
  - membre édité (GM, rayon, état ; `SubsystemIntegrator::check_hierarchy_now`, lot 1e) : `Unbound` et `HillExit` du système
    édité, rupture consignée à `t_e` (CA-134 (a) : Europe à 1,01 `v_esc`, rupture à `t_e`) ;
  - membre retiré (EF-20, chemin définitif du lot 1f) : une lune retirée d'un système qui en garde au moins une ne rompt
    rien, le système reste vivant, reconstruit sans elle (§ 6.1) ; la planète retirée (`PlanetRemoved`) ou la dernière lune
    retirée (`LastMoonRemoved`) : le système est replié à `t_e` **avant** le retrait, puis la dissolution est journalisée à
    `t_e` avec ce motif (`e12_1f_remove.rs` : Jupiter retirée, Charon retirée) ; aucun retard ;
  - corps du global créé (EF-21) ou déplacé (EF-22) à moins de `R_H` d'un barycentre (`Intrusion`), ou `R_H` réduit (GM du Soleil
    augmenté, `HillExit`) : **à `t_e` aussi**. Avant la revue du lot 1e, ce cas n'était constaté qu'en fin du premier pas du sous-système ; **corrigé au lot 1e**
    (`check_hierarchy_at_event`, rupture datée de `t_e`). Conséquence de l'ancien écart, pour mémoire : pendant ce pas `h`, l'intrus voit
    le système comme un point au barycentre ; l'erreur d'accélération est dominée par le champ proche du membre le plus voisin,
    `GM_m/d²`. Io (GM 5 959,9 km³ s⁻², [constantes](constantes.md)), `h` = 1,2 h : intrus à 10⁵ km d'Io, 6 × 10⁻⁴ m s⁻², soit
    5,6 km et 2,6 m/s à la fin du pas ; à 10⁴ km et 10 km/s, visant Io, l'impact a lieu dans le pas (~1 000 s) sans la focalisation
    d'Io : vitesse d'impact 10,00 au lieu de 10,26 km/s (−2,6 %, énergie −5 %) (estimations, `v_esc` d'Io 2,56 km/s). Inacceptable
    pour le scénario « impact sur une lune » ; le coût du contrôle à `t_e` est négligeable (`O(systèmes × corps du global)` par
    événement).
  - `HillExit` par changement de `R_H` reste théorique pour les lunes réelles (Callisto à 0,035 `R_H` : il faudrait GM☉ × ~2 900) ;
    il est couvert par la même règle.

**Lune non liée (EF-45)** : notification au premier instant où `Unbound` ou `HillExit` est vrai pour une lune (les deux veulent
dire « la planète ne la retient plus » ; le motif est porté). Après dissolution, le même critère reste évalué en fin de pas global
sur les anciens membres (couple planète–lune), pour les notifications suivantes (regroupement D75). Réarmement quand le critère
redevient faux.

**Couples du global (D137, lot 3h).** La même règle vaut pour la Lune terrestre (couple Terre–Lune, jamais en sous-système) et
pour toute lune d'un système dissous. Pour un couple, `r_B` est le barycentre du couple (pondéré par les GM) et `μ_S = μ_P + μ_i`,
GM des deux corps du global : `μ_P'` (lunes repliées comprises, § 7) pour la planète d'un système dissous, GM de la Terre seule
(399, [DE440]) pour la Lune, de sorte que `μ_S` = `GMB` de DE440. Écart à l'ancien `μ_S` d'un système dissous : 6,1 × 10⁻⁵ relatif
sur `R_H` au plus (Europe ; Uranus ≤ 3,5 × 10⁻⁵ ; nul pour Saturne, Neptune et Pluton, qui n'ont qu'un membre). Pour un couple,
`HillExit` n'est plus un seuil de bascule de schéma, seulement un seuil de notification : une orbite liée rétrograde peut rester
stable au-delà de 0,5 `R_H` (Hamilton & Burns 1991, résumé relu, voir plus haut) ; le motif porté distingue les deux cas.
Lune non perturbée : 0,233 à 0,275 `R_H` (Horizons DE441, 2026-2056, pas de 3 h, consulté le 2026-12-17 ; `R_H` avec les GM de
[DE440]), énergie osculatrice ≈ `−μ/2a`, loin de 0 : aucune notification attendue (CA-147 (a)).

Une notification est un franchissement : critère faux au début d'un pas naturel du global et vrai à sa fin (retard ≤ un pas
global ; une sortie transitoire à l'intérieur d'un même pas n'est pas vue), ou faux avant et vrai après un événement massif à `t_e` ;
un pas coupé par un événement, un contact ou une dissolution est examiné jusqu'à la coupe, pour qu'aucun franchissement ne se perde.
Sans état sauvegardé : une lune déjà non liée à l'ouverture n'est signalée qu'à un nouveau franchissement, et une orbite liée dont
l'apocentre dépasse 0,5 `R_H` franchit à chaque orbite (regroupement D75). Quand plusieurs lunes franchissent au même instant,
chacune est notifiée. Planète retirée par l'utilisateur (EF-20) ou absorbée : pas de notification pour ses lunes du global, comme
pour un système vivant (le motif `planet-removed` n'en donne pas ; le journal porte le retrait ou l'impact).

**Marge « juste sous le seuil » d'EF-45 (1)** (pour CA-134). Une lune à la distance `r` portée à `k v_esc` (vitesse tangentielle,
`v_esc = √(2(μ_P' + μ_i)/r)`) a pour apocentre `r k²/(1 − k²)` (pour `k > 1/√2` ; en deçà, `r` est l'apocentre). Constat : **Europe à `k` < 1 croise les orbites de Ganymède
(dès `k` ≈ 0,78) et de Callisto (dès `k` ≈ 0,86)** ; les rencontres peuvent l'éjecter légitimement en 10 ans : le test « aucune notification sur 10 ans »
n'est pas déterministe au sens physique. Recommandation au PO :

| Cas | Lune | `k` | Attendu |
|---|---|---|---|
| Au-dessus | Europe | 1,01 | `Unbound` à `t_e` (contrôle à l'instant de l'événement ; mesuré au lot 1e : rupture à `t_e`) |
| Juste sous | **Charon** (seule lune de son système) | 0,99 | apocentre 49 r = 9,6 × 10⁵ km = 0,13 `R_H`, période ~2,2 ans : aucune notification sur 10 ans attendue (confirmation : CA-134 (b), lot 1d ; B0 est clos, D120) |
| Juste sous, si Europe est imposée | Europe | 0,75 | apocentre 1,29 r = 8,6 × 10⁵ km, sous l'orbite de Ganymède (1,07 × 10⁶ km) ; marge 0,25 sous `k` = 1, pas « juste sous » |

### 6.0 `Intrusion` dans un système non lié à l'étoile (2026-12-29)

**Défaut corrigé.** `R_H` est un rayon de marée de l'étoile. Il dit où une **lune** quitte la planète, et cela reste vrai quand l'étoile
s'éloigne : la lune est mieux tenue. Il ne dit pas si un **intrus** est proche. Étoile à neutrons partie à 251 km/s : `R_H` de Saturne atteint 2,63 au
en 1,1 an, et Vénus, à 2,62 au, était prise pour un intrus.

**Règle.** `HillExit` ne change dans aucun cas. `Intrusion` reçoit une condition de plus, seulement si B n'est pas lié à l'étoile.

```
μ_S  = Σ GM des membres (la même somme que pour R_H)        m³ s⁻²
E    = ½ |v_B − v_★|² − (μ_S + μ_★)/|r_B − r_★|             m² s⁻²      libre ⇔ E ≥ 0
Q    = Σ_lunes μ_i |ρ_i − ρ_P|²                              m⁵ s⁻²
r_max = max_lunes |ρ_i − ρ_P|                                m
d    = |r_j − r_B|                                           m

proche(j) ⇔  d⁴ a_lim μ_S < 3 Q max(μ_S, μ_j)   ou   d < 10 r_max   ou   d < 10¹⁰ m         a_lim = 10⁻¹¹ m s⁻²

Intrusion de j ⇔  R_H défini, lié  : d < R_H
                  R_H défini, libre : d < R_H  et  proche(j)
                  R_H indéfini      : proche(j)
```

Forme équivalente : `R_E,j = max( [3 Q max(1, μ_j/μ_S)/a_lim]^{1/4}, 10 r_max, 10¹⁰ m )`, `proche(j) ⇔ d < R_E,j`. Le code emploie les produits, sans racine quatrième.

**Ordre d'évaluation** (déterministe, sans état gardé) :

1. `Unbound` puis `HillExit` de chaque lune, comme avant.
2. `R_H` défini : parcourir les `j ≠ B` dans l'ordre des indices et tester `d < R_H` **avec le calcul existant, inchangé** (racine, `pow`). Aucun `j` : pas d'intrusion, rien
   d'autre à calculer.
3. Au premier `j` trouvé, calculer `E` une fois. Si `E ≥ 0` est faux (`NaN` compris) : `Intrusion`, comme avant. Sinon `Intrusion` si `proche(j)` ;
   si `proche(j)` est faux, **continuer** avec les `j` suivants (`d < R_H` et `proche(j)`).
4. `R_H` indéfini : `proche(j)` sur tous les `j ≠ B`. `E` ne sert pas.

`d²` est la somme des carrés, `d⁴ = d² × d²`, comparaisons strictes, `Q` et `r_max²` sommés dans l'ordre des membres. `v_B`, `v_★`, `r_B`, `r_★` : même polynôme global et même
instant que les positions ; à `t_e`, l'état d'**après** l'événement (impulsion comprise). « Étoile » : le primaire de la région, comme pour `R_H` ; un reste (étoile à neutrons, trou noir) garde ce rôle.
L'étoile est un `j` comme les autres (dans le cas « `R_H` défini », `d < R_H` ne peut être vrai pour elle que si `μ_S > 3 μ_★`). Aucune puissance de plus ; le cas lié
ne coûte rien de plus, sauf un calcul de `E` au moment de la rupture.

**Pourquoi l'ancien résultat est gardé au bit près quand la planète est liée** : la nouvelle condition n'est lue qu'après un `d < R_H` vrai, et `E < 0` rend alors l'ancienne réponse.

**Justification.** Un intrus voit un point au lieu des membres. L'erreur sur son accélération est au plus `3Q/d⁴` au premier ordre (vérifié : 1,04 × 10⁻¹¹ au lieu de 1,00 × 10⁻¹¹
pour les quatre Galiléennes alignées vers lui, 4 % d'ordre suivant). L'erreur sur B est `μ_j/μ_S` fois plus grande (action et réaction) : d'où le `max`. Les lunes,
elles, ressentent toujours l'intrus exactement (marée externe, § 3.2).

- `a_lim = 10⁻¹¹ m s⁻²` : le niveau déjà accepté pour un système lié (1,5 × 10⁻¹¹ à `R_H` de Jupiter, le pire des cinq). `R_E` de Jupiter vaut 0,391 au, son `R_H` 0,356 au.
- Erreur cumulée à l'arrivée au seuil `R_E` pour une approche droite à `v` : `a_lim R_E/(3v)` en vitesse, `a_lim R_E²/(6v²)` en position. Jupiter, intrus plus léger à 20 km/s :
  9,8 × 10⁻⁶ m/s et 14 m. Étoile de 1 M☉ à 30 km/s (seuil 2,23 au) : 3,7 × 10⁻⁵ m/s et 0,2 km sur B. Sans le facteur `μ_j/μ_S` (seuil 0,356 au), 9 × 10⁻³ m/s, soit ~280 km par an ensuite.
- `10¹⁰ m` : le contrôle a lieu en fin de pas du sous-système. Le pas le plus long est celui de Pluton (2 055 par an, 1,54 × 10⁴ s) : un intrus à moins de 650 km/s ne peut
  pas passer du seuil au centre en un pas. Le seuil quadripolaire seul (1,87 × 10⁹ m) ne le garantirait qu'à 122 km/s. Ce plancher ne sert que pour Pluton et les systèmes modifiés.
- `10 r_max` : lunes très allégées par l'utilisateur (`Q → 0`) ; l'intrus est vu avant l'orbite de la lune, donc avant ses contacts et ses limites de Roche. Inactif pour les systèmes réels.

| Système (2026-01-01) | `Q` (m⁵ s⁻²) | `r_max` (m) | `R_E`, intrus plus léger que le système | `R_E`, étoile de 1 M☉ | `R_H`, Soleil à 1 M☉ |
|---|---|---|---|---|---|
| Jupiter | 3,919 × 10³¹ | 1,880 × 10⁹ | 5,856 × 10¹⁰ m (0,391 au) | 2,227 au | 0,356 au |
| Saturne | 1,265 × 10³¹ | 1,187 × 10⁹ | 4,414 × 10¹⁰ m (0,295 au) | 2,269 au | 0,435 au |
| Uranus | 1,241 × 10²⁹ | 5,826 × 10⁸ | 1,389 × 10¹⁰ m (0,093 au) | 1,142 au | 0,476 au |
| Neptune | 1,798 × 10²⁹ | 3,547 × 10⁸ | 1,524 × 10¹⁰ m (0,102 au) | 1,202 au | 0,771 au |
| Pluton | 4,074 × 10²⁵ | 1,959 × 10⁷ | 10¹⁰ m (plancher, 0,067 au) | 1,350 au | 0,048 au |

**Cas limites.**

| Cas | Réponse |
|---|---|
| Passage lié → libre | Le critère libre implique le critère lié : le franchissement ne dissout jamais rien. Pas d'oscillation : aucun état gardé, et une région qui continue ne reforme pas de système |
| Passage libre → lié (capture) | L'ancienne règle revient. Un intrus entre `R_E` et `R_H` dissout alors le système, comme pour toute planète liée |
| Planète tout juste libre, près de l'étoile | `R_H` y est petit : `d < R_H` borne le seuil, réponse identique au cas lié sous `R_E` |
| Étoile qui frôle une planète libre | `HillExit` : `R_H` rétrécit avec la distance. Jupiter et 1 M☉ : rupture sous 0,368 au (Callisto). Même règle, même erreur que pour une planète liée |
| Autre étoile qui passe | `Intrusion` à `R_E` (2,2 au pour Jupiter), bien avant que sa marée ne libère Callisto (0,37 au) |
| Planète liée à un autre astre que l'étoile | Libre au sens de `E`. Autour d'un compagnon de 1 M☉ : vivant au-delà de `R_E` (2,2 au pour Jupiter), dissous en deçà. Dissolution justifiée par l'erreur sur B, au prix de la vitesse |
| Étoile retirée ou GM nul | `proche(j)` seul : une rencontre proche, manquée avant, dissout maintenant |
| Visiteur avec des lunes | Aucun aujourd'hui : seuls les cinq systèmes du jeu de données existent. La règle vaudrait telle quelle |

**Critères écartés.** (a) `R_H` face à l'intrus (sa propre marée sur les lunes) : tend vers 0 avec `μ_j`, donc un astéroïde n'est jamais vu ; Saturne près de Jupiter n'est vue
qu'à 0,024 au, où l'erreur `3Q/d⁴` vaut 7 × 10⁻⁷ m s⁻². (b) `proche(j)` pour tous les systèmes, critère unique : plus juste, mais il change les résultats des planètes liées.
(c) `R_H` figé au départ de l'étoile : demande un état à sauvegarder.

**Limites connues.** (1) Une planète **encore liée** sur une orbite très allongée garde l'ancien défaut loin de l'étoile (`R_H` instantané). Aucune fausse intrusion en 120 ans pour un Soleil
réduit à 0,55 ou 0,52 M☉ sans impulsion. (2) Une lune portée par l'utilisateur sur une orbite très large allonge le pas : la garantie de 650 km/s ne vaut que pour des pas ≤ 1,54 × 10⁴ s.
(3) L'erreur admise au seuil n'est pas corrigée après la dissolution.

**Qui est concerné.**

- **Sous-systèmes vivants, systèmes figés d'une avance longue, reformation à la naissance d'une région** : même fonction `first_break`, donc la nouvelle règle. La fonction doit recevoir les
  vitesses de B et de l'étoile. Un système libre peut maintenant être reformé si rien n'est proche.
- **Couples du global (Terre–Lune, anciens membres ; EF-45, D137)** : rien ne change. Ils n'emploient que `Unbound` et `HillExit`.
- **Avertissement avant de placer un corps (TX-10)** : il appelle `first_break`, donc annonce exactement ce que la région fera. `intrudes_hill_sphere` n'a aucun appelant : à supprimer, elle garderait l'ancienne règle.
- **Texte du journal** : l'étiquette `intrusion` ne change pas. « Corps massif dans la sphère de Hill » devient faux pour une planète libre ; texte vrai partout : « corps massif trop proche du
  système de lunes (changement de schéma) » / « massive body too close to the moon system (scheme change) ». Une intrusion ne libère aucune lune : aucune notification « lune non liée ».

**Tests attendus** (valeurs calculées le 2026-12-29 hors de Pandora : états de `data/`, Newton, Runge-Kutta 5(4), Terre et Lune réunies).

| # | Montage | Attendu |
|---|---|---|
| H1 | Soleil à 15 M☉ à T0 + 1 j, supernova 1 h après, graine 1 (reste 1,314028 M☉, 250,85 km/s), 120 ans | Aucun `dissolve-subsystem` de motif `intrusion`. L'ancienne règle donne (contrôle du montage) : Saturne 1,125 an (Vénus, 2,620 au), Neptune 5,401 (Mars, 6,988), Uranus 7,914 (Saturne, 9,466), Jupiter 14,441 (Uranus, 46,681). Passage le plus proche du nouveau seuil : Mars à 1,44 au de Saturne à 1,86 an, soit 4,9 `R_E` |
| H2 | `first_break`, unitaire : `μ_P` = 1,2668653 × 10¹⁷, Callisto seule (`μ` = 7,179283402579837 × 10¹², 1,88 × 10⁹ m, circulaire), étoile de 1,3271244 × 10²⁰ à 100 au, `v_B − v_★` = 5 000 m/s (vitesse de libération 4 214,2 m/s). `Q` = 2,537445926 × 10³¹, `R_E` = 5,252663 × 10¹⁰ m = 0,351119 au, `R_H` ≈ 6,83 au | Intrus de GM 10¹³ : à 0,350 au `Intrusion`, à 0,352 au rien, à 3 au rien |
| H3 | H2, intrus de GM 1,3271244 × 10²⁰ ; `R_E` = 1,997530 au | À 1,99 au `Intrusion`, à 2,01 au rien |
| H4 | H2, `v_B − v_★` = 4 000 m/s (lié) | À 3 au `Intrusion` (ancienne règle), à 7 au rien |
| H5 | H2, étoile absente, puis GM de l'étoile nul | Mêmes réponses que H2 et H3 |
| H6 | H2, deux intrus de GM 10¹³ : le premier à 3 au, le second à 0,3 au | `Intrusion` (la boucle continue après le premier) |
| H7 | H2, GM de Callisto divisé par 10⁹ | À 1,87 × 10¹⁰ m `Intrusion` (`10 r_max`), à 1,89 × 10¹⁰ m rien |
| H8 | Système de Jupiter libre, étoile à plus de 100 au ; intrus de GM 3,794 × 10¹⁶ posé à 6 au, 20 km/s vers Jupiter, paramètre d'impact 0,1 au | Dissolution `intrusion` à `d` = `R_E` de cet instant, à un pas près (Callisto a bougé depuis le 2026-01-01 : `R_E` = 5,869 × 10¹⁰ m, `d` = 5,865 × 10¹⁰ m mesurés dans Pandora, 0,392 au), ~486 j après la pose, donc avant le passage au plus près |
| H9 | Cas liés existants (corps à 0,2 au de Jupiter, `e12_1d_ca106`, `e12_1d_tol68`, `e12_1e_review`) et hachages figés | Inchangés au bit près |
| H10 | Soleil retiré à T0 + 1 j, 120 ans | Aucune intrusion (passage le plus proche : Vénus à 2,17 au de Saturne, 7,4 `R_E`) |

### 6.1 Événement utilisateur sur un membre (EF-16, EF-20, EF-22 ; lots 1e et 1f, revues du 2026-12-02)

Coupe dure du global et du système à `t_e` (ADR-0029 § 4), puis, pour le système édité :

- Les membres **gardent** leurs états absolus `r_B + ρ_i`, sauf celui dont l'état est saisi. `μ_S' = Σ μ_i'` (somme exacte des GM
  à jour), `r_B' = r_B + Σ μ_i' d_i / μ_S'`, `v_B' = v_B + Σ μ_i' ḋ_i / μ_S'`, `d_i` = écart du membre à l'ancien barycentre ;
  `ρ_i' = d_i − (r_B' − r_B)`. C'est la définition du centre de masse : exact.
- **État saisi** d'un membre `m` (`Δr`, `Δv`) : `r_B` bouge de `μ_m Δr/μ_S'`, `v_B` de `μ_m Δv/μ_S'` (les autres `ρ̇_i` étant
  barycentriques, `Σ μ_i ρ̇_i = 0`). La quantité de mouvement `Σ μ_i v_i` change de `μ_m Δv`, ce que l'événement apporte.
- **GM** d'un membre (`μ_m → μ_m + δ`) : états absolus inchangés ; `r_B` bouge de `δ ρ_m/μ_S'`, `v_B` de `δ ρ̇_m/μ_S'` ;
  `Σ μ_i v_i` change de `δ v_m` : même convention que pour un corps du global (vitesse gardée, [evenements-corps-massifs.md](evenements-corps-massifs.md)).
  Pour la planète (membre 0), la valeur saisie est le GM **intégré** `μ_P'` (lunes repliées comprises), celui que porte l'objet.
  Le GM de la planète seule à utiliser ensuite dans `a^Z`, la figure des lunes et le P-B est `μ_P = μ_P'(édité) − GM replié`,
  comme dans le global (`ZonalBody::mu_alone_m3_per_s2`) : `J_n` et `R_ref` sont gardés, le champ zonal suit le GM. **Écart corrigé au lot 1e
  (revue du 2026-12-02 ; `SystemDef::model_for`, Δa = 0 après le script CA-23)** : le sous-système reconstruit et la table P-B gardaient `μ_P` d'origine (`SystemDef::model()`,
  `pb_from_orbits`), le global après dissolution prend `μ_P'(édité) − replié` : le champ zonal saute de `δ/μ_P` à la dissolution
  (script CA-23, Jupiter +1,02 % : ~4,6 × 10⁻⁶ m s⁻² sur Io, pour `a^Z` ≈ 4,5 × 10⁻⁴ m s⁻², estimation). **`block_systems` corrigé au lot 1f** : le modèle d'un système dissous (figure propre, 1PN planète–lune) suit lui aussi le GM courant de la planète (`def.model_for(μ_P')`, donc `μ_P = μ_P' − replié`) ; plus aucun chemin ne garde le `μ_P` d'origine après une édition du GM de la planète.
- **Retrait d'une lune** (EF-20, lot 1f) : **ce n'est plus un repli.** Si le système garde au moins une lune, il reste vivant :
  les membres restants gardent leurs états absolus (`d_i` inchangés), `μ_S' = Σ μ_i'` sur les restants, `r_B'` et `v_B'` par les
  formules ci-dessus (la lune retirée compte pour `μ' = 0`), la lune sort des membres, des orbites P-B et du modèle (figure propre
  indexée par le **rang d'origine** du membre, jamais par sa position). `Σ μ_i v_i` change de `−μ_m v_m` : ce que le retrait
  enlève, rien d'autre. Planète retirée, ou dernière lune retirée : repli à `t_e` avant le retrait, motifs `planet-removed`,
  `last-moon-removed` (§ 6). Le contrôle des déclencheurs à `t_e` suit (§ 6) : un retrait ne peut que réduire `μ_S`, donc `R_H`
  (`R_H ∝ μ_S^{1/3}`) ; pour les lunes réelles la marge `HillExit` reste énorme (Callisto à 0,035 `R_H`).
- **Rayon** : aucun effet dynamique (contacts, Roche, marquage D27, rendu). `R_ref` des harmoniques n'est **pas** le rayon affiché :
  il reste inchangé, le champ de gravité aussi.
- Arrondi de l'état saisi relu après l'événement (`r_B' + ρ_m'`) : trois additions arrondies (`r_B + s`, `d_m − s`, la somme),
  soit `≤ ½ ulp(|r_B|) + ½ ulp(|r_m|) + ½ ulp(|ρ_m|)` ≈ 1 ulp par composante (≈ 1,2 × 10⁻⁴ m à 5,2 au), pas ½ ulp ; le test
  du lot 1e tolère 10⁻³ m.
- Puis contrôle des déclencheurs à `t_e` (§ 6). CA-134 vérifié (2026-12-02) : (a) Europe à 1,01 `v_esc` : `ε = (k² − 1) μ/r =
  +0,020 μ/r`, très loin de l'arrondi, rupture `Unbound` à `t_e` ; (b) Charon à 0,99 `v_esc` : `a = r/(2(1 − k²))` = 4,9 × 10⁵ km,
  période ~2,2 ans, apocentre 0,13 `R_H` (sous `f_H` = 0,5) ; marée solaire relative `(r/R_H)³` ≈ 2,6 × 10⁻³ à l'apocentre, travail
  par orbite ~5 × 10⁻⁵ `μ/r` contre une énergie de liaison 0,020 `μ/r` (estimations) : aucune rupture attendue sur 10 ans.

## 7. Dissolution (repli en un bloc)

- Instant `t_d` = fin du pas du sous-système qui déclenche (ou `t_e`). Coupe dure du global à `t_d` (ADR-0029 § 4).
- États absolus `r_k = r_B(t_d) + ρ_k(t_d)`, `v_k = v_B + ρ̇_k` en f64 (une addition, arrondi ≤ ½ ulp par composante :
  `TOL-69`). Le corps B est remplacé par la planète (même indice, `μ_P'`), lunes en fin d'état dans l'ordre `(système, membre)`.
  `Σ GM` du global diminue exactement de `δ_B` (le résidu du § 4.2, règle 5, est abandonné ; la somme des GM des corps issus du
  système vaut `μ_S`, exact par construction).
- Forces dans le global après dissolution : la planète devient un corps aplati du global (zonal à `R_app`, J_n équivalents des
  repliées conservés pour ses anciens membres seulement), figure des Galiléennes et 1PN planète–lune conservés sur les couples
  planète–lune. **Même loi de force qu'avant la bascule**, aux termes de marée près (qui deviennent les forces mutuelles exactes).
- Puis reconstruction fraîche de l'IAS15 global (comme après un événement massif, P5b) et recalcul de `dt_max` (D61 sur le nouvel
  état global, qui contient alors les lunes : 4 j possible avec Io, coût accepté par D110).
- `TOL-68` (a) : la suite est bit-identique à une intégration d'un bloc démarrée du même état avec la même reconstruction. (b) Contre
  la référence indépendante B0-3 (`BlockIntegrator`) : même loi pour les membres sous `R_app` (écart ≤ 6 × 10⁻²⁰ m s⁻², arrondi),
  mais le bloc B0-3 applique le zonal à toute distance alors que le global l'éteint au-delà de `1,25 R_app` (§ 5.2) ; s'y ajoute la
  troncature d'IAS15 (deux suites de pas). Seuils et analyse : [tolérances, note TOL-68 (b)](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12).

## 8. Niveau `Analytic` d'un membre

Règle 2 d'ADR-0013 précisée (ADR-0029 § 1) : le primaire d'un membre est sa planète.

- Barycentre B : conique autour du Soleil (règles P7 : `μ☉ + GM_B^glob`, § 4.2, primaire en mouvement rectiligne uniforme à la vitesse du
  barycentre de région).
- Chaque lune m : conique **planétocentrique** de GM `μ_P' + μ_m`, éléments tirés de `ρ_m − ρ_P` à l'instant du passage.
- Planète : `ρ_P(t) = −Σ_m (μ_m/μ_S) d_m(t)`, `d_m = ρ_m − ρ_P` (vecteurs coniques) ; lune `ρ_m = ρ_P + d_m`. Le barycentre reste en
  `r_B(t)` exactement (à l'arrondi). Exact pour un seul membre (Pluton–Charon : problème à deux corps) ; pour plusieurs, ignore les
  interactions mutuelles (comme P7).
- Limites (à afficher « non modélisé ») : ni J2 ni marée solaire ni 1PN. Pour les Galiléennes réelles, la conique est fausse
  d'environ `3/2 J2 (R/a)²` en moyen mouvement : `6 × 10⁻⁴` pour Io, ~600 km par jour (estimation) : **le système solaire réel reste
  en N-corps** ; le niveau `Analytic` sert aux systèmes lointains ou fictifs. Orbite non liée d'une lune ou du barycentre `B` : refusée.
- Tolérance : `TOL-73`.

## 9. Précision : cible D103 traduite en km

**Traduction.** Une erreur de position le long de l'orbite `δs` décale un instant d'éclipse ou de transit de `δs / v`, `v` = vitesse
relative à la direction du Soleil. **Correction (revue CA-99, 2026-11-25)** : la version du 2026-11-23 ajoutait « l'erreur radiale
change surtout la géométrie, pas l'instant » ; c'est vrai du **maximum** (second ordre), **faux des contacts**. Un écart transverse
`δs_⊥` (perpendiculaire à la trajectoire relative, dans le plan du ciel vu du Soleil) décale un contact de `S δs_⊥ / v`, avec
`S = b/√(D² − b²)` (`b` : paramètre d'impact, `D` : distance de contact) ; majorant pour un écart de norme `δs` d'orientation
quelconque : `√(1 + S²) δs / v` ([ombres § 5.1](ombres-eclipses.md#51-transits-galiléens--instants-attendus-et-saison-de-callisto-revue-ca-99-2026-11-25)).
Éclipse de Lune du 2036-02-11 (NASA : magnitude d'ombre 1,299, partielle 3 h 22 min, totale 1 h 14 min ; trajectoire rectiligne,
estimation) : `R_ombre` = 2,70 `R_☾`, `b` = 1,10 `R_☾`, `v` = 1,01 km s⁻¹ ; **U2, U3 : `S` = 0,85** ; U1, U4 : `S` = 0,31 ;
maximum : `S` = 0. Avec l'écart géocentrique de l'oracle à + 10 ans (38,8 km) : maximum 38 à 44 s (`v` = 1,01 ou 0,885 km s⁻¹) ;
U2, U3 au pire de l'orientation `√(1 + 0,85²)` × 38,8 = 50,9 km, soit 50 à 58 s ; U1, U4 : 40 à 46 s. Seuil `TOL-64` (60 s)
**inchangé** ; marge au pire 1,04 (U2, U3, `v` = 0,885), 1,2 avec la vitesse de cette éclipse. L'écart de la Lune est surtout le
long de l'orbite (dérive de longitude moyenne), d'où ~44 s attendus. `TOL-74` (50 km) borne la norme de l'écart ; orientée au
pire, une norme de 50 km donnerait 50 × 1,31 / 0,885 = 74 s aux contacts U2, U3 : `TOL-74` seul ne garantit pas `TOL-64` aux
contacts, c'est `TOL-64` mesuré (CA-104) qui fait foi. Les écarts admissibles du tableau ci-dessous
portent sur l'écart le long de l'orbite (et sur le maximum) ; pour un contact, les diviser par `√(1 + S²)`. Bornes prises avec la
plus petite vitesse de l'orbite :

| Corps | Cible D103 | `v` utilisée | Écart admissible à + 10 ans | Oracle + 1 an | Oracle + 10 ans | Pandora B0 officiel + 1 / + 10 ans |
|---|---|---|---|---|---|---|
| Lune (géocentrique) | ±1 min | 0,885 km s⁻¹ (apogée, moins le mouvement du Soleil) | **50 km** (`TOL-74`) | 3,9 km | 38,8 km (T0 2026) ; 37,2 km (T0 1976) | hors B0 |
| Io | ±2 min | 17,32 km s⁻¹ | **2 000 km** | 6,7 | 9,4 | 6,70 / 13,46 |
| Europe | ±2 min | 13,67 | **1 600 km** | 2,4 | 18,9 | 1,15 / 16,64 |
| Ganymède | ±2 min | 10,90 | **1 300 km** | 1,8 | 14,1 | 0,88 / 7,49 |
| Callisto | ±2 min | 8,22 | **950 km** | 9,3 | 93,9 | 9,08 / 91,50 |

Colonne « Pandora B0 officiel » : `measurements/b0/runs/official/b0-3-scheme.md` l. 41 à 52 (campagne du 2026-11-25, commit
`505303a`, écart planétocentrique à Horizons `500@b`) ; marge sur l'écart admissible ≥ 10 (Callisto : 950 / 91,5).

Galiléennes : modèle complet du § 3 (J2, J4, figure, 1PN de Jupiter). Sans la figure ni le 1PN : Io 140 / 1 275, Europe 24 / 696,
Ganymède 0,9 / 75, Callisto 11 / 110 km. **Marge de la Lune : 1,3 seulement** (39 contre 50 km) ; un dépassement en B0 serait un
écart à présenter (C7), pas une raison de relâcher.

Autres lunes (pas de cible D103 ; seuils au banc, `TOL-63`) :

| Lune | Oracle + 1 an | Oracle + 10 ans | Pandora B0 officiel + 1 / + 10 ans | Cause connue du résidu |
|---|---|---|---|---|
| Titan | 161 | 1 558 | 161,58 / 1 564,40 | **Non identifiée** : avec Japet ajouté, 178 / 1 701 ; pôle SAT441 au lieu d'IAU, inchangé ; système complet (7 lunes) : 117 / 1 080 |
| Triton | 6,8 | 71,4 | 5,58 / 55,68 | — |
| Charon | 2,3 | 22,7 | 2,25 / 22,71 | — |
| Miranda (D112) | 13,8 | 129 | 0,90 / 12,07 | Oracle sans Puck (hypothèse, `TOL-63`) |
| Ariel | 7,8 | 69 | 2,87 / 37,03 | Oracle : dérive due à l'absence de Puck, 7,7 km/an prédits (`TOL-63`) ; Miranda repliée, avant D112 : 447 / 2 296 |
| Umbriel | 6,3 | 62 | 1,92 / 20,53 | Oracle : idem, 6,5 km/an prédits ; avant D112 : 93 / 92 |
| Titania | 8,6 | 85 | 2,89 / 28,51 | Oracle : idem, 5,1 km/an prédits ; avant D112 : 3,4 / 33 |
| Obéron | 0,4 | 4,7 | **5,84 / 59,09** (alerte 2 / 15 dépassée) | Hypothèse Puck : l'oracle compensait par hasard une dérive de 4,4 km/an ; test « Puck = 0 » au lot 1, résidu ouvert (`TOL-63`) ; avant D112 : 1,2 / 11 |

Source de la colonne « Pandora » : comme ci-dessus. Pandora replie Puck dans le GM d'Uranus, l'oracle l'ignorait ; lecture et
signature dans [`TOL-63`](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12).

Uranus et Neptune : les états du système viennent de DE441, Horizons sert DE442 pour 799/899 : ne comparer que des vecteurs
`500@b` (§ 4.1, [precision-annoncee.md § 8](precision-annoncee.md#8-lunes-et-planètes-au-corps-e12)).

## 10. Roche, impacts, forme aplatie

**Roche** ([impacts.md § Roche](impacts.md#limite-de-roche-ef-29b), règles R-1 à R-4 inchangées) : s'applique aux paires internes
d'un sous-système (lune–planète, lune–lune) et aux paires membre–global, positions absolues. `a_fluide = 2,456 R_S (μ_P/μ_S)^{1/3}`,
rayons moyens [SATS], GM des éphémérides : Io 123 900 km, Europe 130 600, Ganymède 151 200, Callisto 154 100, Titan 102 200,
Miranda 65 000, Ariel 58 400, Umbriel 58 600, Titania 57 400, Obéron 56 100, Triton 56 000 km (calcul `calc_e12.py`) ; aucune lune réelle n'y est.
**Charon–Pluton** : `μ_C/μ_P = 0,122 > 0,1`, paire non éligible (R-1) : aucun avertissement, la formule suppose `m_S ≪ m_P`.

**Impacts sur une cible glacée** (Europe, Ganymède, Callisto, Titan, Triton, lunes d'Uranus, Charon) : cratère de Collins et al. 2005
appliqué avec `g_t`, la densité moyenne du corps et `D_c = 3,2 km × g_Terre/g_t`, résultat affiché « extrapolation (cible glacée) »
([impacts.md § Cratère](impacts.md#cratère-ef-27), règle existante, aucune loi de glace sourcée retenue). Densité de surface de la
glace au lieu de la densité moyenne : **à vérifier** (source non relue), non retenue. Titan : mention « atmosphère non modélisée »
(atmosphère épaisse). Io : cible rocheuse. Régime L&S : `R_t ≥ 1000 km` → c* = 1,9 (Galiléennes, Titan, Triton), sinon 5 (lunes
d'Uranus, Charon) — seuil existant. Une lune percutée déclenche la notification EF-45 (D107).

**Forme aplatie (D104)**, collision et rendu : ellipsoïde de révolution d'axe `k̂`, rayons équatorial `a` et polaire `c` de
`pck00011` ([constantes.md](constantes.md#formes-et-rayons)). **Ne pas confondre avec `R_ref`** des harmoniques (Saturne : forme
60 268 km au niveau 1 bar, `R_ref` = 60 330 km). Périmètre **livré au lot 1f** (revue astrophysicist du 2026-12-02) :

- **Masse-test** (météore sans gravité, EF-03), de rayon `R_p` quelconque : contact si la **distance signée** de son centre à la
  surface de l'ellipsoïde est `≤ R_p` (négative dedans). C'est le critère exact « sphère de rayon `R_p` contre ellipsoïde » (distance
  minimale du centre à la surface), sans hypothèse sur `R_p` ; pour `R_p → 0`, c'est le point dans l'ellipsoïde
  `(x² + y²)/a² + z²/c² ≤ 1`. L'ellipsoïde gonflé `(a + R_s, c + R_s)` n'est pas la surface parallèle : non utilisé.
- **Pôle** : le pôle IAU cinématique du corps (§ 3.7, [Archinal et al. 2018](constantes.md)), le **même** que celui du zonal. Pour une
  planète fluide l'axe de figure est l'axe de rotation. Une erreur de pôle `δ` déplace la surface d'au plus `(a − c) δ` (dérivée de
  `r(φ) ≈ a − (a − c) sin² φ`), soit 0,59 km par 10⁻⁴ rad pour Saturne (calcul) ; à 60 km/s, ~10 ms, négligeable devant `TOL-24`.
- **Distance point–ellipsoïde** : par symétrie de révolution, problème plan point–ellipse dans le méridien du point. Méthode de
  Eberly (« Distance from a point to an ellipse, an ellipsoid, or a hyperellipsoid », Geometric Tools, 2013 : **NON VÉRIFIÉ**,
  référence non relue ; l'algorithme est reconstruit et contrôlé) : racine de `G(s) = (r₀ z₀/(s + r₀))² + (z₁/(s + 1))² − 1`,
  `r₀ = (a/c)²`, `s = t/c²` (`t` : multiplicateur de Lagrange), unique sur `s > −1`, bissection à **200 itérations fixes**
  (déterministe) ; cas de l'axe polaire (pied au pôle) et du plan équatorial (pied hors de l'équateur à l'intérieur de la développée,
  `a ρ < a² − c²`) traités à part. Contrôle `TOL-78` (b) : 40 points (Saturne, Jupiter ; dedans, dehors, axe, équateur, centre)
  contre une référence `decimal` à 60 chiffres sur le paramètre `t`, pire écart 1,9 × 10⁻⁸ m (≈ 2,5 ulp de distances ~5 × 10⁷ m).
  La référence elle-même a été recoupée (astrophysicist, 2026-12-02) par une minimisation directe sur l'angle paramétrique de
  l'ellipse, sans aucune équation de Lagrange (`tools/physics-lab/e12_1f_ellipsoid_bruteforce.py`) : pire écart 1,5 × 10⁻⁸ m sur les
  40 points. **Passe 2** (m1) : bissection sur `u = s + 1`, exacte près du plan équatorial à l'intérieur ; `TOL-78` (b) sur
  **70 points**, dont 30 intérieurs avec `|z|` de 10⁻¹² à 0,1 m (branche « dedans la développée » désormais couverte) : pire écart
  **1,86 × 10⁻⁸ m** (seuil 10⁻⁶ m).
- **Arrêt de la recherche de l'instant** (`CrossingTolerance::SURFACE`) : largeur `10⁻⁸ s` ou profondeur sous la surface
  `≤ 4 × 10⁻¹⁰ (R + R_p)` (`R` : rayon moyen du corps). La bissection rend toujours le côté « dedans » ; la profondeur au contact est
  donc `≤ max(4 × 10⁻¹⁰ (R + R_p), v ulp(t))`, et `|F − 1| ≤ 2 × profondeur / c` (le gradient de `F` est maximal au pôle).
  Précision du lot 1h (2026-12-09) : `t` est ici `t_rel`, relatif à l'origine de la grille, dont l'ulp est négligeable. L'état
  fusionné est à moins de `max(ε (R + R_p), v × 10⁻⁸ s)` de la surface. L'époque de l'événement `t_c = fl(origine + t_rel)` est
  absolue : arrondie à `ulp(t_c)/2`, elle déplace en plus le point lu à `t_c` d'au plus `v ulp(t_c)/2` (3,6 mm à 60 km/s avant
  2034). Un état lu un ulp avant `t_c` ajoute encore `v ulp(t_c)`, vers l'extérieur. Sur les petits corps, ce plancher dépasse
  `10⁻⁹ c/2` : ce sont eux que couvre `TOL-78` (a′) en distance. Constante
  **dérivée de `TOL-78` (a)**, pas une tolérance de plus : note de [tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12).
- **Corps qui portent l'ellipsoïde** : les planètes qui ont un système (Jupiter, Saturne, Uranus, Neptune ; Pluton est une sphère),
  membre 0 d'un système vivant ou corps du global après dissolution. **Forme à l'échelle du rayon édité** (passe 2, M1) : un rayon
  modifié par un événement met `a` et `c` à l'échelle `R_courant / R_données` (aplatissement conservé ; inchangés au bit près sans
  édit du rayon). **Forme conservée quel que soit l'état du système** (M2) : système vivant, dissous, ou sans lune après
  `last-moon-removed`, la planète garde son ellipsoïde (même contact au pôle avec ou sans Titan, `e12_1f_review2.rs`).
  **Confirmation au départ** (m2) : les recouvrements constatés à `t_e` (`confirm_start_overlaps`) sont jugés sur l'ellipsoïde, pas
  sur la sphère de rayon moyen (un météore entre `c` et `R_moyen` au-dessus du pôle n'est pas un faux contact,
  `e12_1f_start_overlap.rs`). **Mercure, la Terre et Mars** (lot 1h, `6cec40c`, en revue au 2026-12-09) portent aussi
  leur ellipsoïde `pck00011` pour le contact. Jusqu'au lot 1h, ils étaient des sphères de rayon moyen, alors que la surface réelle
  est 14,26 km sous la sphère au pôle et 7,13 km au-dessus à l'équateur pour la Terre, 13,30 et 6,69 km pour Mars, 1,14 et 1,13 km
  pour Mercure (rayons de [constantes.md](constantes.md), [PHYS] et [PCK11]). Au lot 1h, le contact du météore de 1 mm à 60 km/s
  est à moins de 9 mm de l'ellipsoïde (`TOL-78` (a′), `≤ 3 cm`) et `TOL-24` tient (≤ 0,11 s). Vénus reste une sphère (`a = c`
  dans `pck00011`).
- **Corps massif contre corps massif** (passe 3, livré) : une planète aplatie **corps du global** (hors système vivant : planète
  d'un système dissous) est touchée sur son ellipsoïde par un corps massif (`earliest_contact_with_shapes`, tolérance `SURFACE` ; les
  autres paires restent des sphères de rayon moyen). Le **refus du projectile massif visé** est **levé** : l'astéroïde dissout le
  système à son intrusion dans la sphère de Hill (ADR-0029 § 4), puis touche l'ellipsoïde. Le **limiteur de rencontre massif reste
  sphérique** (rayon moyen) : près de l'équateur, où la surface est 2 036 km au-dessus de la sphère (Saturne), la borne de pas est
  plus lâche que l'espace réel ; le franchissement reste détecté sur le polynôme du pas (mesures ci-dessous, aucun écart visible).
- **Contacts internes à un système vivant** (passes 2 et 3, livrés ; CA-113) : détectés sur le polynôme de chaque pas naturel du
  sous-système. **Planète aplatie contre lune** : distance signée du centre de la lune à l'ellipsoïde (pôle à l'instant) = rayon de
  la lune, tolérance `SURFACE` ; **lune contre lune** et planète sans ellipsoïde : sphères de rayon moyen, tolérance `STANDARD`.
  **Limiteur de rencontre du sous-système** : voir [modele-dynamique.md](modele-dynamique.md#limiteur-de-rencontre-dun-sous-système-lot-1f-de12).
  **Contact en attente** (passe 4) : avant toute coupe, chaque sous-système avance par pas naturels bornés par le limiteur
  jusqu'au contact en attente, pour que ses contacts internes antérieurs soient vus sur un pas naturel et datés à leur instant
  (même section de [modele-dynamique.md](modele-dynamique.md#limiteur-de-rencontre-dun-sous-système-lot-1f-de12), limite
  résiduelle comprise).
  **Arrêt** : le contact arrête le sous-système à `t_c` ; la fusion passe par les édits de membre (GM sommés, état au barycentre du
  couple ; dissolution `last-moon-removed` si c'était la dernière lune).
- **Roche sur les membres** (passe 3, livré ; [impacts.md R-1 à R-4](impacts.md#limite-de-roche-ef-29b)) : paires de membres relevées
  sur les pas naturels du sous-système, membres vus comme corps virtuels par les masses-tests (règle P-B). GM du primaire planète :
  le GM **effectif** du sous-système `μ_P'` (lunes repliées comprises ; écart à `μ_P` de 7,3 × 10⁻⁶ relatif, soit 0,25 m sur
  `a_fluide` de Titan). Planète–lune : éligible. **Lune–lune** : relevée par le même code, éligible seulement si `μ_s ≤ 0,1 μ_P`
  (R-1) : les paires galiléennes sont **inéligibles** (rapports 0,32 à 0,83) ; à Uranus, **Miranda face à Ariel, Umbriel, Titania et
  Obéron est éligible** (0,018 à 0,049, GM du monde, calcul du 2026-12-02) : chemin non mesuré.
  Passe 5 : l'édition d'un membre réexamine les masses-tests face à lui (R-2 (b), seules ses entrées sont retirées ; le
  barycentre d'un système vivant n'est jamais un corps du global pour les entrées), [impacts.md](impacts.md#limite-de-roche-ef-29b) ;
  entrées relevées aussi sur le pas coupé au contact en attente ([modele-dynamique.md](modele-dynamique.md#limiteur-de-rencontre-dun-sous-système-lot-1f-de12)).
- Rayon de collision des lunes : sphère de rayon moyen [SATS] ; la convention « rayon moyen » du [README](README.md#conventions)
  reste pour les corps non aplatis.
- `TOL-24` (instant de contact) s'applique tel quel ; `TOL-78` porte la géométrie. Mesures du lot 1f (CA-113, météore de 1 mm,
  60 km/s) : pôle de Saturne `t_c − t_i` = 0,906 s, `|F − 1|` = 3,25 × 10⁻¹⁰ ; équateur 1,004 s, 1,37 × 10⁻¹⁰. Les instants sont
  l'écart de départ `10⁻³ c/v` = 0,906 s et `10⁻³ a/v` = 1,004 s ([modele-dynamique.md](modele-dynamique.md#tir-visé-sur-une-planète-aplatie-ou-sur-une-lune-lot-1f-de12-2026-12-02)).
  Avant le lot, le contact au rayon moyen avait lieu `(R − c)/v` = 64,5 s trop tôt au pôle.
- **Mesures des passes 2 et 3** (2026-12-02) :

  | Cas | Mesuré | Seuil |
  |---|---|---|
  | Distance point–ellipsoïde, 70 points | 1,86 × 10⁻⁸ m | `TOL-78` (b) 10⁻⁶ m |
  | Tir visé, Io sur un an, 20 tirs | 20 confirmés sur 20, pire 0,500 s | `TOL-24` 10 s |
  | Titan tombant sur Saturne (3 km/s vers la planète à `t_e`) : écart de surface à `t_c` | 1,10 × 10⁻³ m | `10⁻⁹ R_Titan` = 2,57 × 10⁻³ m (`TOL-78` (a)) |
  | Idem, instant contre l'**oracle indépendant** | `|t_c − t_ref|` = 1,05 × 10⁻⁷ s (< 1 ulp de `t`, 1,19 × 10⁻⁷ s) | `TOL-24` 10 s |
  | Idem, fusion | `ΔGM` = 0, `Δx` = 1,2 mm, `Δv` = 7,7 × 10⁻¹² m/s | — |
  | Io contre Europe (sphères) : écart à `R_Io + R_Europe` | −1,9 × 10⁻³ m | arrêt `STANDARD` `10⁻⁹ (R_Io + R_Europe)` = 3,4 × 10⁻³ m |
  | Roche, masse-test sous Io : `d − a_fluide` | −0,0045 m | `TOL-37` 1 m |
  | Roche, Titan sous Saturne : `d − a_fluide` | −0,075 m | `TOL-37` 1 m |
  | Astéroïde massif de 2 × 10¹⁶ kg visé au pôle de Saturne | `t_c − t_i` = 0,905984 s ; `|F − 1|` = 1,5 × 10⁻¹¹ | `TOL-24` ; `TOL-78` (a) 10⁻⁹ |
  | Idem, équateur | 1,004377 s ; 4,0 × 10⁻¹⁰ | idem |

  **Oracle de la chute de Titan** (`tools/physics-lab/e12_1f_ca113_oracle.py` ; état du monde à `t_e` extrait au bit près par
  `crates/world/tests/e12_1f_ca113_oracle_extract.rs`, `tools/physics-lab/e12_1f_ca113_state.txt`) : RK4 à pas fixe en Python,
  indépendant d'IAS15, sur le modèle de forces du sous-système (Newton `μ_P' + μ_T` ; zonal J2 + ΔJ2, J4 + ΔJ4 réécrit depuis le
  potentiel, amplitude `μ_P`, réaction `1 + μ_T/μ_P'` ; 1PN de la planète ; marée différentielle des 13 corps du global) ; racine de
  la distance signée calculée par minimisation directe sur l'angle de l'ellipse. `t_ref − t_e` = **162 963,16823019 s**, incertitude
  ± 10⁻⁸ s (dispersion des pas de 8, 4, 2 et 1 s : 9 × 10⁻⁹ s, l'arrondi domine la troncature) ; monde 162 963,1682303 s ; trajectoires à 0,8 mm l'une de l'autre au contact
  (34,18 km/s, latitude 0,38°). Effet de chaque terme sur `t_c` (avec moins sans) : marée − 0,058 s, 1PN + 0,0002 s, J4 + ΔJ4
  − 1,44 s, ΔJ2 + ΔJ4 − 1,50 s. **Erreur de modèle** (hors `TOL-24`, qui compare au même modèle) : les `ΔJ_n` des repliées appliqués sous leurs orbites
  avancent le contact de 1,43 s par rapport à des anneaux physiques (§ 3.5).

## 11. Ce que le modèle ignore

- Lunes non listées (D99, D112) ; lunes moyennes de Saturne réduites à leur GM et à leurs J_n équivalents ; Puck à son GM.
- Marées planète–lune (`k2`, retards) : Jupiter `k2 = 0,59` sans retard dans JUP365, effet `k2 (μ_s/μ_P)(R/a)⁵ ≈ 4 × 10⁻⁹` pour Io ;
  migration de Titan : ~0,01 km par an (estimation).
- Figure des lunes autres que les Galiléennes, couples, libration, précession libre des pôles (pôles IAU cinématiques).
- J6 et au-delà, tesseraux (C22 des planètes), anneaux comme masse (SAT441 porte des masses d'anneaux `RINGM*`, non utilisées).
- Approximation point barycentre dans le global (3,6 km à 10 ans pour Jupiter, `TOL-66`).
- J2 du Soleil (`J2SUN` de DE440) : toujours ignoré ([constantes.md](constantes.md#ce-que-ces-paramètres-ignorent)).
- Niveau `Analytic` : coniques pures.

## 12. Questions pour l'owner : tranchées

| # | Question | Décision | Conséquences ici |
|---|---|---|---|
| Q1 | Miranda (D99 l'avait différée ; écart expliqué par le J2 d'URA184) | **D112** (owner, 2026-11-23) : Miranda entre comme 12ᵉ lune, sous réserve de B0 | Uranus à 5 membres (§ 2) ; oracle Ariel 447 → 7,8 km à + 1 an, 2 296 → 69 km à + 10 ans ; `TOL-63` figé avec Miranda. **Coût** : Uranus passe de 5 202 à 9 275 pas par an et devient le sous-système au plus grand nombre de pas (Jupiter : 7 411, avec 5 corps comme Uranus et des forces en plus) (oracles) ; correction de la première passe, qui disait Jupiter le plus coûteux. **Coût mesuré (B0 officiel, 2026-11-25)** : Uranus **9 478 pas par an** (`measurements/b0/runs/official/b0-1-steps.md` l. 14), le plus grand nombre de pas des sous-systèmes (Jupiter 7 880) ; l'ensemble des sous-systèmes coûte 0,330 s par an simulé à 1 fil et 0,178 s à 6 fils, pour un débit E1.2 de 1,205 et 3,180 an/s, PASS contre ENF-05 (`b0-2-throughput.md` l. 13, 15). **Gain sans Miranda : estimation, non mesurée.** Uranus à ~5 300 pas par an (rapport d'oracle 5 202 / 9 275 appliqué à 9 478), 5 corps au lieu de 6 ; coût par pas supposé proportionnel aux paires internes plus les évaluations de marée externe (13 corps du global par membre) : Uranus ferait ~55 % du temps des sous-systèmes avec Miranda, ~35 % sans, d'où ~− 30 % sur ce temps (0,330 → ~0,23 s par an à 1 fil) et un débit à 1 fil de ~1,37 an/s (~+ 14 %) ; à 6 fils (un système par tâche), Jupiter deviendrait le plus long, gain jusqu'à ~+ 20 %. Ordre de grandeur seulement : le coût d'un pas d'IAS15 n'est pas proportionnel aux seules forces ; une mesure demanderait un B0-2 sans Miranda |
| Q2 | J2 terrestre sur les masses-tests | **D113** (owner, 2026-11-23) : appliqué ; `TOL-38` à `TOL-40b` et `TOL-48` rejouées, écarts des géocroiseurs présentés à l'owner | Rayon d'application `R_app,Terre = (3 μ⊕ J2 R⊕² / 10⁻¹³ m s⁻²)^{1/4}` = **4,79 × 10⁶ km (0,032 au)**, raccord C² par nœud sur [`R_app`, 1,25 `R_app`] (§ 5.2, revue CA-99 ; la décision par sous-pas d'origine est remplacée) |
