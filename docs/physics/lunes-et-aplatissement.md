# Lunes, sous-systèmes et aplatissement (E1.2)

_Version : 2026-11-23 ; seconde passe le même jour (D112 : Miranda, 12ᵉ lune ; D113 : J2 terrestre sur les masses-tests ; J4 d'Uranus et de Neptune accepté par l'orchestrateur ; temps de lumière calculé dans la vue de publication, lot 1e). Propriétaire : `astrophysicist`. Décisions : D99 à D113 ([decisions-owner.md](../00-cadrage/decisions-owner.md)),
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
| Mars (499) | — (D99, m1) | Phobos, Déimos (GM système DE440 au centre de Mars) | — |

**Règle « repliée / abandonnée »** : une lune omise dont l'orbite est **intérieure** à celle du membre le plus proche de la planète
est repliée dans la planète (somme des GM, état au barycentre de la planète et de ces lunes) ; une lune omise **extérieure** est
abandonnée (ni GM ni état). Raison : vue d'un membre extérieur, une masse intérieure agit en premier ordre comme une masse au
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
  2 491 Neptune, 2 058 Pluton.

### 3.3 Zonal J2, J4 de la planète

Pour un corps à `r = r_i − r_P` de la planète, `r = |r|`, `r̂ = r/r`, pôle unitaire `k̂` (§ 3.7), `z = r̂·k̂` :

$$\mathbf a^{\rm Z}_i = \sum_{n\in\{2,4\}} \mu_P J_n \frac{R_{\rm ref}^n}{r^{n+2}}\Big[(n+1)P_n(z)\,\hat{\mathbf r} - P_n'(z)\,(\hat{\mathbf k}-z\hat{\mathbf r})\Big]$$

`P₂ = (3z² − 1)/2`, `P₂' = 3z` ; `P₄ = (35z⁴ − 30z² + 3)/8`, `P₄' = (140z³ − 60z)/8`. C'est `∇U` du potentiel perturbateur
`U = −(μ_P/r) Σ J_n (R_ref/r)^n P_n(z)` (harmoniques non normalisés, convention des fichiers de satellites JPL : « Planet
gravitational harmonics are unnormalized »). Contrôles de signe : équateur `a = −(3/2) μ J2 R²/r⁴ r̂` (attraction renforcée),
pôle `a = +3 μ J2 R²/r⁴ r̂`. `μ_P` = GM de la planète seule (pas `μ_P'`). Réaction `a_P −= (μ_i/μ_P) a^Z_i`.

- **Coefficients** : J2 et J4 pour Jupiter, Saturne, Uranus, Neptune ; J2 pour la Terre et Mars (D104) ; Pluton : aucun (`J902 = 0`
  dans PLU060). J4 d'Uranus et de Neptune : appliqué (fourni par l'éphéméride, coût nul ; D104 n'impose J4 qu'à Jupiter et
  Saturne, il ne l'exclut pas ailleurs ; effet estimé ~10 km à 10 ans sur Ariel). J6 : non (oracle : aucun gain sur les
  Galiléennes et Titan).
- **Après un événement** (m8) : J2, J4 et `R_ref` sont conservés tels quels, marqués « non recalculé » (EF-44) ; un nouveau GM
  entre dans `μ_P` ; le pôle ne change pas.
- **Qui le ressent** : les membres du sous-système (toujours) ; les masses-tests qui voient les membres (§ 5) ; pour un corps
  aplati du **global** (Terre, Mars, planète d'un système dissous) : tout corps massif du global et toute masse-test à moins de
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
anneaux). `a_f` : demi-grand axe osculateur à deux corps (`μ_P + μ_f`) calculé au build depuis l'état Horizons de T0 (`500@b`),
constant ensuite. Saturne, depuis les états du 2026-01-01 : `ΔJ2 = 2,076 × 10⁻⁴`, `ΔJ4 = −1,024 × 10⁻²` (le ΔJ4 d'anneau dépasse J4 ;
son effet sur Titan reste `(R/r)⁴ ΔJ4 ≈ 6 × 10⁻⁸`). Oracle, Titan seul : 483 → **161 km** à + 1 an, 4 764 → 1 558 km à + 10 ans.
**Condition d'emploi** : une lune repliée n'entre dans `ΔJ_n` que si `a_f ≤ 0,5 r_min`, `r_min` = distance planétocentrique du
membre le plus proche, distances du 2026-01-01 (le développement n'est utile que loin de l'anneau). Saturne : Rhea à 0,44 r_Titan,
retenue. Uranus : Puck, intérieure à Miranda (rapport ~0,66, estimation, évalué au build), **exclue** (GM replié, sans `ΔJ_n`). Lunes intérieures de Jupiter
et de Neptune : condition évaluée au build sur les `a_f` calculés ; leur `ΔJ2` est ≤ 10⁻⁵ (estimation), sans effet mesurable.
Mesure qui a fixé la règle (oracle, Uranus avec Miranda repliée, avant D112) : sans `ΔJ2` de Miranda, Ariel 447 /
2 296 km, Umbriel 93 / 92, Titania 3,4 / 33, Obéron 1,2 / 11 à + 1 / + 10 ans ; avec : 570 / 3 524, 47 / 551, 8,5 / 85, 4,3 / 44.
L'effet de Miranda sur Ariel n'est pas séculaire et le terme moyen le dégrade ; d'où D112 (Miranda intégrée).

Ce que le terme ignore : les termes non moyennés (résonances, courtes périodes).

### 3.6 1PN de la planète

Même terme que celui du Soleil ([modele-dynamique.md § 1PN](modele-dynamique.md#correction-post-newtonienne-1pn-du-soleil)),
avec `μ_P` et l'état relatif `r = ρ_i − ρ_P`, `v = ρ̇_i − ρ̇_P`, pour chaque lune d'un sous-système ; réaction
`a_P −= (μ_i/μ_P) Δa_i`. Effet : `μ_P/(c² a) = 3,3 × 10⁻⁹` pour Io ; oracle Io 13,8 → 6,7 km à + 1 an, 113 → 9,4 km à + 10 ans.
Appliqué aux 5 sous-systèmes (Neptune–Triton : ~1 km à 10 ans, estimation ; Pluton : négligeable). Pas de 1PN Terre–Lune
(`1,2 × 10⁻¹¹`).

### 3.7 Pôles

Pôle `k̂ = (cos δ₀ cos α₀, cos δ₀ sin α₀, sin δ₀)` dans les axes ICRF, `α₀(T)`, `δ₀(T)` du modèle IAU 2015 ([constantes.md](constantes.md#pôles-iau-2015-pck00011)),
`T` en siècles juliens TDB depuis J2000. **Évalué une fois au début de chaque pas** du sous-système (ou du global pour la Terre et
Mars), à l'instant de début : le pôle bouge de moins de 10⁻⁹ rad par jour, l'erreur est sans effet, et la force reste une fonction
de l'état au sein du pas. Transcendantes par `det_math` (D3). **Pôle cinématique** (m8) : aucun événement ne le modifie. Mars : les
termes à longue période sont **obligatoires** (sans eux, pôle faux de 1,5°).

## 4. Conditions initiales (EF-02 (2), R27)

### 4.1 Construction, par système S, à chaque époque de la grille

Données : état DE441 du barycentre B (`500@0`, inchangé depuis E1.1) ; vecteurs relatifs `w_k = x_k − x_B` (position et vitesse)
de la planète, des lunes membres et des lunes repliées, requêtes Horizons `CENTER='500@b'` (b = 5 à 9).

1. Planète effective : `μ_P' = μ_P + Σ_f μ_f`, `w_P' = (μ_P w_P + Σ_f μ_f w_f) / μ_P'` (somme dans l'ordre des numéros NAIF).
2. Centroïde : `μ_S = μ_P' + Σ_m μ_m`, `c = (μ_P' w_P' + Σ_m μ_m w_m) / μ_S`.
3. `ρ_k = w_k − c` pour k ∈ {P', membres} (positions et vitesses). Global : B garde l'état DE441 (`TOL-31`) et reçoit **`GM_B = μ_S`**.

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

### 4.2 GM du barycentre : invariant d'ADR-0029 tenu

`GM_B = μ_S` (somme des GM simulés) remplace le `GM_k` de DE440 dans le global. Écart (`μ_S − GM_DE440`) : Jupiter
−2,26 km³ s⁻² (−1,8 × 10⁻⁸), Saturne −122,5 (−3,2 × 10⁻⁶, Japet, Hypérion, Phœbé abandonnés), Uranus +4,29 (+7,4 × 10⁻⁷),
Neptune +4,54 (+6,6 × 10⁻⁷), Pluton −0,073 (−7,5 × 10⁻⁵). Effet sur le mouvement héliocentrique d'un système : `δμ/(μ☉ + μ_S)`
≤ 9,2 × 10⁻¹⁰ (Saturne), soit quelques km à 10 ans et quelques dizaines à 100 ans (estimation), sous `TOL-02`. **Conséquence** :
le global d'E1.2 n'est plus bit-identique au global d'E1.1 (GM des barycentres et J2 terrestre). Le GM de DE440 ne peut pas
rester dans le sous-système : avec `μ_P = GM5 − Σ lunes`, le moyen mouvement d'Io serait faux de ~1,8 × 10⁻⁸, soit 100 à 200 km
à 10 ans (estimation). Règle : **GM des planètes et des lunes = GM de l'éphéméride de satellites qui produit les vecteurs Horizons**.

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

Une masse-test voit le barycentre seul si, au début de son sous-pas, `|x − r_B| > R_PB`, les membres sinon (ADR-0029 § 5).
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

**Pas d'hystérésis.** La bascule est décidée sur l'état de début de sous-pas, donc indépendante des fils ; une masse-test qui
oscille autour de `R_PB` change de modèle avec un saut d'accélération `≤ a_lim = 10⁻¹³ m s⁻²` (10⁻¹¹ de l'accélération solaire
à 5 au), sans effet sur IAS15 ; une hystérésis ajouterait un état par masse-test au snapshot pour un gain nul. Erreur cohérente
maximale au-delà de `R_PB` sur un an : `½ a_lim t² ≈ 50 m` (borne, `TOL-72`).

**À l'intérieur de `R_PB`** : les membres sont des candidats du limiteur de rencontre ([masses-tests-pas-decouples.md § 2.5](masses-tests-pas-decouples.md#25-rencontres-proches--limiteur-de-rencontre-généralisé-obligatoire)),
chacun avec son rayon, et la détection de collision EF-24 porte sur les membres. `dt_max` (D61, D110) ne résout pas les périodes
des lunes : l'erreur est bornée par l'amplitude forcée `A(d) ≈ Σ_m (μ_m/μ_S) a_m⁵ / d⁴` (estimation, même forme que `ξ` de D61),
≤ 1 m au-delà de 0,23 au de Jupiter (Callisto) et 0,19 au de Saturne (Titan), ~200 m à 0,05 au. Passages plus proches : domaine de
`TOL-35b` (rencontre proche). Mesuré en B0 (`TOL-72`).

### 5.2 J2 des masses-tests (rayon d'application)

- Planète d'un sous-système : la masse-test ressent J2, J4 **si et seulement si elle voit les membres** (même décision, même
  sous-pas). Cohérent car `R_PB > R_app` pour les 4 géantes.
- Corps aplati du global (Terre, Mars, planète d'un système dissous) : la masse-test ressent son J2 (J4) si `|x − r_P| < R_app`
  au début du sous-pas, avec `R_app = (3 μ_P |J2| R_ref² / a_lim)^{1/4}` : Terre 4,79 × 10⁶ km (0,032 au), Mars 2,32 × 10⁶ km.
  Pour les corps massifs du global, même rayon, évalué à chaque évaluation de force (saut ≤ `a_lim`).
- **Effet attendu sur les masses-tests d'E1.1** : J2 terrestre pendant une rencontre proche (Apophis 2029 : `a_J2 ≈ 1,3 × 10⁻⁵ m s⁻²`
  à 38 000 km, estimation) change la trajectoire en aval. Le modèle de force des petits corps d'Horizons inclut-il J2 terrestre :
  **NON VÉRIFIÉ**. `TOL-38` à `TOL-40b` et `TOL-48` sont à **rejouer** en recette (Q) avec J2 actif ; un écart nouveau sur les
  géocroiseurs est attendu et sera présenté, pas absorbé.

## 6. Hiérarchie : critères de rupture et lune non liée (EF-45)

Évalués en fin de pas du sous-système et à l'instant `t_e` de tout événement massif (ADR-0029 § 4), pour chaque lune i
(pas la planète), sur l'état du sous-système et le polynôme global :

| Motif | Critère | Grandeurs |
|---|---|---|
| `Unbound` | `ε_i = ½ |ρ̇_i − ρ̇_P|² − (μ_P' + μ_i)/|ρ_i − ρ_P| ≥ 0` (strict ≥ ; un `ε` NaN rompt) | énergie osculatrice à deux corps, même définition que l'`osc` de D61 |
| `HillExit` | `|ρ_i − ρ_P| > f_H R_H`, `f_H = 0,5` | `R_H = |r_B − r_☉| (μ_S / 3μ☉)^{1/3}`, instantané |
| `Intrusion` | un corps massif j du global (≠ B) avec `|r_j − r_B| < R_H` | même `R_H` |
| `PlanetRemoved` | la planète est retirée (EF-20) | — |

Sans Soleil (retiré, ou GM nul) : `R_H` indéfini, seuls `Unbound` et `PlanetRemoved` s'appliquent. Un corps créé (EF-21) dans la
sphère de Hill est une intrusion (ADR-0029 § 4).

Justification des seuils :

- `f_H = 0,5` : ordre de grandeur classique de la limite de stabilité des orbites prograde (≈ 0,5 R_H, ≈ 0,7 R_H rétrograde ;
  Hamilton & Burns 1991, Icarus 92:118 : **NON VÉRIFIÉ**, référence non relue). Marge : la lune réelle la plus éloignée de D99 est à
  0,035 `R_H` (Callisto). C'est un seuil de bascule de schéma, pas une prédiction d'échappement.
- `Intrusion` à `R_H` : un intrus du global voit un point au lieu des membres ; à `R_H` de Jupiter (0,36 au) l'erreur est
  `3Q/d⁴ ≈ 4 × 10⁻¹¹ m s⁻²`, ~0,1 m sur un mois (estimation). Plus loin, le sous-système ressent l'intrus exactement (marée).
- Localisation : l'instant consigné est la fin du pas où le critère est vrai pour la première fois (pas de recherche de racine) ;
  retard ≤ un pas du sous-système (Io : ~1,2 h). La dissolution qui suit est un événement de simulation à cet instant exact.

**Lune non liée (EF-45)** : notification au premier instant où `Unbound` ou `HillExit` est vrai pour une lune (les deux veulent
dire « la planète ne la retient plus » ; le motif est porté). Après dissolution, le même critère reste évalué en fin de pas global
sur les anciens membres (couple planète–lune), pour les notifications suivantes (regroupement D75). Réarmement quand le critère
redevient faux.

**Marge « juste sous le seuil » d'EF-45 (1)** (pour CA-134). Une lune à la distance `r` portée à `k v_esc` (vitesse tangentielle,
`v_esc = √(2(μ_P' + μ_i)/r)`) a pour apocentre `r k²/(1 − k²)` (pour `k > 1/√2` ; en deçà, `r` est l'apocentre). Constat : **Europe à `k` < 1 croise les orbites de Ganymède
(dès `k` ≈ 0,78) et de Callisto (dès `k` ≈ 0,86)** ; les rencontres peuvent l'éjecter légitimement en 10 ans : le test « aucune notification sur 10 ans »
n'est pas déterministe au sens physique. Recommandation au PO :

| Cas | Lune | `k` | Attendu |
|---|---|---|---|
| Au-dessus | Europe | 1,01 | `Unbound` au premier pas après l'événement |
| Juste sous | **Charon** (seule lune de son système) | 0,99 | apocentre 49 r = 9,6 × 10⁵ km = 0,13 `R_H`, période ~2,2 ans : aucune notification sur 10 ans attendue (à confirmer en B0) |
| Juste sous, si Europe est imposée | Europe | 0,75 | apocentre 1,29 r = 8,6 × 10⁵ km, sous l'orbite de Ganymède (1,07 × 10⁶ km) ; marge 0,25 sous `k` = 1, pas « juste sous » |

## 7. Dissolution (repli en un bloc)

- Instant `t_d` = fin du pas du sous-système qui déclenche (ou `t_e`). Coupe dure du global à `t_d` (ADR-0029 § 4).
- États absolus `r_k = r_B(t_d) + ρ_k(t_d)`, `v_k = v_B + ρ̇_k` en f64 (une addition, arrondi ≤ ½ ulp par composante :
  `TOL-69`). Le corps B est remplacé par la planète (même indice, `μ_P'`), lunes en fin d'état dans l'ordre `(système, membre)`.
  `Σ GM` inchangé (exact par construction : `μ_S` était la somme).
- Forces dans le global après dissolution : la planète devient un corps aplati du global (zonal à `R_app`, J_n équivalents des
  repliées conservés pour ses anciens membres seulement), figure des Galiléennes et 1PN planète–lune conservés sur les couples
  planète–lune. **Même loi de force qu'avant la bascule**, aux termes de marée près (qui deviennent les forces mutuelles exactes).
- Puis reconstruction fraîche de l'IAS15 global (comme après un événement massif, P5b) et recalcul de `dt_max` (D61 sur le nouvel
  état global, qui contient alors les lunes : 4 j possible avec Io, coût accepté par D110).
- `TOL-68` : la suite est bit-identique à une intégration d'un bloc démarrée du même état avec la même reconstruction.

## 8. Niveau `Analytic` d'un membre

Règle 2 d'ADR-0013 précisée (ADR-0029 § 1) : le primaire d'un membre est sa planète.

- Barycentre B : conique autour du Soleil (règles P7 : `μ☉ + μ_S`, primaire en mouvement rectiligne uniforme à la vitesse du
  barycentre de région).
- Chaque lune m : conique **planétocentrique** de GM `μ_P' + μ_m`, éléments tirés de `ρ_m − ρ_P` à l'instant du passage.
- Planète : `ρ_P(t) = −Σ_m (μ_m/μ_S) d_m(t)`, `d_m = ρ_m − ρ_P` (vecteurs coniques) ; lune `ρ_m = ρ_P + d_m`. Le barycentre reste en
  `r_B(t)` exactement (à l'arrondi). Exact pour un seul membre (Pluton–Charon : problème à deux corps) ; pour plusieurs, ignore les
  interactions mutuelles (comme P7).
- Limites (à afficher « non modélisé ») : ni J2 ni marée solaire ni 1PN. Pour les Galiléennes réelles, la conique est fausse
  d'environ `3/2 J2 (R/a)²` en moyen mouvement : `6 × 10⁻⁴` pour Io, ~600 km par jour (estimation) : **le système solaire réel reste
  en N-corps** ; le niveau `Analytic` sert aux systèmes lointains ou fictifs. Orbite non liée : refusée comme en P7.
- Tolérance : `TOL-73`.

## 9. Précision : cible D103 traduite en km

**Traduction.** Une erreur de position le long de l'orbite `δs` décale un instant d'éclipse ou de transit de `δs / v`, `v` = vitesse
relative à la direction du Soleil (l'erreur radiale change surtout la géométrie, pas l'instant). Bornes prises avec la plus petite
vitesse de l'orbite :

| Corps | Cible D103 | `v` utilisée | Écart admissible à + 10 ans | Oracle + 1 an | Oracle + 10 ans |
|---|---|---|---|---|---|
| Lune (géocentrique) | ±1 min | 0,885 km s⁻¹ (apogée, moins le mouvement du Soleil) | **50 km** (`TOL-74`) | 3,9 km | 38,8 km (T0 2026) ; 37,2 km (T0 1976) |
| Io | ±2 min | 17,32 km s⁻¹ | **2 000 km** | 6,7 | 9,4 |
| Europe | ±2 min | 13,67 | **1 600 km** | 2,4 | 18,9 |
| Ganymède | ±2 min | 10,90 | **1 300 km** | 1,8 | 14,1 |
| Callisto | ±2 min | 8,22 | **950 km** | 9,3 | 93,9 |

Galiléennes : modèle complet du § 3 (J2, J4, figure, 1PN de Jupiter). Sans la figure ni le 1PN : Io 140 / 1 275, Europe 24 / 696,
Ganymède 0,9 / 75, Callisto 11 / 110 km. **Marge de la Lune : 1,3 seulement** (39 contre 50 km) ; un dépassement en B0 serait un
écart à présenter (C7), pas une raison de relâcher.

Autres lunes (pas de cible D103 ; seuils au banc, `TOL-63`) :

| Lune | Oracle + 1 an | Oracle + 10 ans | Cause connue du résidu |
|---|---|---|---|
| Titan | 161 | 1 558 | **Non identifiée** : avec Japet ajouté, 178 / 1 701 ; pôle SAT441 au lieu d'IAU, inchangé ; système complet (7 lunes) : 117 / 1 080 |
| Triton | 6,8 | 71,4 | — |
| Charon | 2,3 | 22,7 | — |
| Miranda (D112) | 13,8 | 129 | — |
| Ariel | 7,8 | 69 | — (Miranda repliée, avant D112 : 447 / 2 296) |
| Umbriel | 6,3 | 62 | — (avant D112 : 93 / 92) |
| Titania | 8,6 | 85 | — (avant D112 : 3,4 / 33) |
| Obéron | 0,4 | 4,7 | — (avant D112 : 1,2 / 11) |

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
60 268 km au niveau 1 bar, `R_ref` = 60 330 km). Contact :

- masse-test ou corps de rayon négligeable : point dans l'ellipsoïde, `(x² + y²)/a² + z²/c² ≤ 1` en coordonnées du pôle ;
- corps massif de rayon `R_s` : distance du centre à la surface de l'ellipsoïde ≤ `R_s`, distance calculée par la méthode
  itérative bornée de Eberly (bissection sur le paramètre de Lagrange, nombre d'itérations fixe, déterministe ; « Distance from a
  point to an ellipse, an ellipsoid, or a hyperellipsoid », Geometric Tools, 2013 : **NON VÉRIFIÉ**, référence non relue). L'ellipsoïde
  gonflé `(a + R_s, c + R_s)` n'est pas la surface parallèle : écart non chiffré, non retenu.
- Rayon de collision des lunes : sphère de rayon moyen [SATS] ; la convention « rayon moyen » du [README](README.md#conventions)
  reste pour les corps non aplatis.
- `TOL-24` (instant de contact) s'applique tel quel ; `TOL-78` porte la géométrie.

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
| Q1 | Miranda (D99 l'avait différée ; écart expliqué par le J2 d'URA184) | **D112** (owner, 2026-11-23) : Miranda entre comme 12ᵉ lune, sous réserve de B0 | Uranus à 5 membres (§ 2) ; oracle Ariel 447 → 7,8 km à + 1 an, 2 296 → 69 km à + 10 ans ; `TOL-63` figé avec Miranda. **Coût** : Uranus passe de 5 202 à 9 275 pas par an et devient le sous-système au plus grand nombre de pas (Jupiter : 7 411, avec 5 corps comme Uranus et des forces en plus) ; à mesurer en B0-1, B0-2. Correction de la première passe, qui disait Jupiter le plus coûteux |
| Q2 | J2 terrestre sur les masses-tests | **D113** (owner, 2026-11-23) : appliqué ; `TOL-38` à `TOL-40b` et `TOL-48` rejouées, écarts des géocroiseurs présentés à l'owner | Rayon d'application `R_app,Terre = (3 μ⊕ J2 R⊕² / 10⁻¹³ m s⁻²)^{1/4}` = **4,79 × 10⁶ km (0,032 au)**, décision par sous-pas sur l'état de début (§ 5.2) |
