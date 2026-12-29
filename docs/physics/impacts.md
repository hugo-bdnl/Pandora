# Impacts et conséquences

_Version : 2026-10-11, complété le 2026-11-11, le 2026-11-15 (préréglages U3, dernière section) et le 2026-12-03 (R-2 (b) sur les membres d'un système, lot 1f d'E1.2) (lot P6 : rôles survivant / cible des lois, masse d'impact d'une
masse-test, règle de Roche sans état ; questions A2, A3, A5). Décision d'entrée (non rediscutée) : la **dynamique** fusionne toujours les deux corps (masse et
quantité de mouvement conservées) ; énergie, cratère, régime et débris sont des **estimations affichées**, sans effet sur
la dynamique en R1._

**Conflit à connaître** : le régime calculé (L&S 2012) peut être « hit-and-run », « érosion » ou « super-catastrophique »,
alors que la simulation fusionne quand même. L'UI doit présenter le régime comme « régime estimé, non simulé » ; la
masse du corps fusionné reste `m_1 + m_2` même si l'estimation de débris est non nulle.

## Paramètres d'entrée

Évalués à l'instant de contact `t_c` ([modele-dynamique.md](modele-dynamique.md#détection-de-collision-continue-ef-24)).
Dans les lois de ce fichier, la cible `t` est le corps le plus massif et le projectile `p` l'autre. Ce rôle peut
différer du corps qui **subsiste** après la fusion : voir [§ Rôles et masse d'impact](#rôles-et-masse-dimpact-lot-p6-questions-a3-et-a5).

| Grandeur | Définition |
|---|---|
| `m_t, m_p` (kg) | `μ/G` (G CODATA 2022) |
| `R_t, R_p` (m) | rayons moyens |
| `ρ_p` | `m_p / (4/3 π R_p³)` |
| `ρ_t` (cratère) | densité de surface : Terre 2750 kg m⁻³ (cible cristalline, exemple de Collins et al. 2005, Table 6) ; Pluton 1853 kg m⁻³ ([PHYS], Pluton seul) ; autres corps : densité moyenne dérivée ([constantes.md](constantes.md#rayons-masses-affichées-densités)). Approximation : la croûte est moins dense que la moyenne des corps différenciés, d'où un diamètre sous-estimé de (ρ_moy/ρ_croûte)^{1/3}, ≤ ~10 % pour Lune, Mars, Mercure (estimation) |
| `n̂` | `(r_p − r_t)/|r_p − r_t|` au contact |
| `v_rel`, `V_i` | `v_p − v_t` ; `V_i = |v_rel|` (inclut l'accélération gravitationnelle d'approche, déjà dans la trajectoire) |
| `θ_C` (Collins) | angle à l'horizontale : `sin θ_C = |v̂_rel · n̂|` (90° = vertical) |
| `b` (L&S) | paramètre d'impact : `b = |v̂_rel × n̂|` = sin de l'angle entre la ligne des centres et la vitesse (0 = frontal). Relation : `b = cos θ_C` |
| `g_t` | `μ_t / R_t²` |
| `M_tot, μ_red, γ` | `m_t + m_p` ; `m_t m_p / M_tot` ; `γ = m_p / m_t` |

## Rôles et masse d'impact (lot P6, questions A3 et A5)

_2026-11-11._

### Deux rôles distincts (A3) : **confirmé avec modification**

La préséance du plan (primaire, puis massif devant masse-test, puis μ le plus grand, puis plus petit `ObjectId`) est
juste pour le corps qui **subsiste**. Elle ne convient pas aux lois d'estimation quand le corps qui subsiste est le
moins massif. On sépare donc les deux rôles :

| Rôle | Règle | Sert à |
|---|---|---|
| **Survivant** | (1) le primaire de la région s'il est l'un des deux ; (2) sinon le corps massif face à une masse-test ; (3) sinon le μ le plus grand ; (4) sinon le plus petit `ObjectId` | Identité, catégorie, texture et règle de rayon du corps fusionné ([§ Fusion parfaite](#fusion-parfaite-ef-25)) ; `RemoveObject` de l'autre ; « cible » de l'événement `impact` (`Payload.target`) |
| **Cible des lois** `t` | le corps de plus grande masse d'impact (μ, masse-test : [A5](#masse-dimpact-dune-masse-test-a5--confirmé-avec-modification)) ; à égalité, le survivant | `γ = m_p/m_t ≤ 1`, cratère (EF-27), régime et débris (EF-28, EF-29), `g_t`, densité de surface, matériau `c*`, mentions « cible glacée », « sans surface solide », « atmosphère non modélisée » |

Justification :
- (1) le primaire garde l'indice 0, son identité et le terme 1PN (règle 3 du primaire, [modele-dynamique.md](modele-dynamique.md)).
- (2) une masse-test n'a pas de gravité et n'est jamais promue en corps massif (EF-03, D55). Si elle survivait,
  la masse du corps massif absorbé sortirait du champ : la quantité de mouvement du champ massif ne serait plus
  conservée (EF-25).
- (3) et (4) reprennent la convention de ce fichier et assurent le déterminisme.
- Les lois de L&S 2012 sont calibrées pour `γ` de 1:1 à ~1:45 000 ([§ Régime](#régime-de-collision-ef-28)), donc `m_t ≥ m_p`. Collins et al.
  2005 décrivent un petit projectile qui creuse la surface d'une grande cible.
- `Q_diss = ½ μ_red V_i²`, le potentiel mutuel `G m_t m_p/(R_t + R_p)` et `ΔL = μ_red (r_p − r_t) × (v_p − v_t)` ne
  changent pas si l'on échange les rôles (μ_red est symétrique ; le produit vectoriel change deux fois de signe).
  L'ordre n'affecte donc que le cratère, le régime et les débris.

**Masse-test plus lourde qu'un corps massif** (D55 : jusqu'à 10³³ kg, sans gravité). Le corps massif survit et
garde son identité, avec `μ = μ_massif + μ_masse-test` (EF-25 : formules symétriques). Les lois prennent la masse-test
comme cible `t`. Son rayon doit être connu, sinon le cratère est sans objet. Sa densité de surface est sa densité
moyenne `m/(4/3 π R³)`. Le rapport porte la mention `impact-survivor-lighter` (« le corps qui subsiste est le moins
massif »). Si la fusion sort des bornes de la catégorie du survivant, on applique l'absorption du § 3.3 du plan P6, et
c'est inchangé. Sans masse connue (Q1), le survivant est le corps massif et les lois sont sans objet : seules la
vitesse et l'angle sont donnés.

### Masse d'impact d'une masse-test (A5) : **confirmé avec modification**

| Ordre | Règle | Source de la valeur |
|---|---|---|
| 1 | `μ_p = gm` si `gm > 0` | GM de [SBDB] dans l'index (ex. 433 Eros : 446 300 m³ s⁻², seul de l'échantillon), ou GM d'un événement |
| 2 | sinon `μ_p = G × mass` si `mass > 0`, avec `G = 6,674 30 × 10⁻¹¹` (CODATA 2022, [constantes.md](constantes.md#constantes-fondamentales)) | masse saisie (`spawn-body`, `modify-body`), ou diamètre et densité de [SBDB] (§ 2.2 de [masses-tests-donnees.md](masses-tests-donnees.md#22-masse-dune-masse-test-impacts-seulement-ef-25), cas 2) |
| 3 | sinon : masse **inconnue**, absorption sans transfert (Q1) | — |

- `gm = 0` est admis par les bornes pour une masse-test ([modele-dynamique.md](modele-dynamique.md#bornes-physiques-des-saisies)) et signifie « inconnu ».
- On préfère GM à `G × m` parce que GM est la grandeur que la dynamique mesure (sondes, rencontres). Passer par `m`
  ajouterait l'incertitude de `G`, 2,2 × 10⁻⁵ en relatif ([constantes.md](constantes.md#constantes-fondamentales)). L'incertitude propre
  d'un GM de [SBDB] varie selon l'objet ; elle n'est pas relue ici.
- **Modification exigée : un seul couple cohérent dans le magasin.** Sans elle, la règle 1 ignorerait en silence une
  masse saisie par l'utilisateur sur un objet qui a déjà un GM (Eros : `modify-body` `mass` = 10²⁰ kg n'aurait aucun
  effet sur l'impact). Règle : sur une masse-test, `modify-body` qui écrit `mass` écrit aussi `gm = G m`, et
  inversement (`mass = gm / G`) ; `mass` et `gm` ensemble sont refusés, comme pour un corps massif. `spawn-body` écrit
  déjà les deux. Invariant testable : si les deux existent, `|gm − G mass| ≤ 4 ε gm` (ε = 2⁻⁵², un produit arrondi).
- Masse estimée (cas 3 du § 2.2, point O-3 non sourcé) : aucune n'existe aujourd'hui. Si une masse de provenance
  `Estimated` apparaît, elle suit la règle 2 et le rapport porte la mention « estimation ».
- La même `μ_p` sert à la fusion (EF-25), aux lois et à la limite de Roche (`μ_S`, [§ Limite de Roche](#limite-de-roche-ef-29b)).

## Fusion parfaite (EF-25)

| Grandeur après fusion | Formule |
|---|---|
| Paramètre gravitationnel | `μ = μ_t + μ_p` |
| Position | `r = (μ_t r_t + μ_p r_p) / μ` (barycentre de la paire) |
| Vitesse | `v = (μ_t v_t + μ_p v_p) / μ` |
| Identité, type, texture | ceux de la cible, sauf fusion avec une étoile à neutrons ou un trou noir : le corps fusionné devient un reste ([evenements-astres.md § 1.9](evenements-astres.md#19-contact-avec-un-reste)) ; si l'un des corps est l'étoile primaire, elle garde son identité |
| Rayon | règle de la cible : « densité constante » → volumes additifs `R = (R_t³ + R_p³)^{1/3}` ; « rayon constant » → `R_t` ; étoile → [etoiles.md](etoiles.md) |
| Masse-test percutant un corps massif | même formules avec la masse d'impact de la masse-test |

- Conservés exactement (à l'arrondi près) : masse totale, quantité de mouvement totale, position du barycentre.
- **Non conservé** : moment cinétique orbital. La part `ΔL = μ_red (r_p − r_t) × (v_p − v_t)` (avec μ_red en kg) passe
  dans la rotation du corps fusionné, non simulée en R1. Elle est calculée et consignée dans le rapport d'impact.
- Après fusion, si la sphère du nouveau corps recouvre un troisième corps, un nouvel impact est déclaré au même `t_c`.
- Normalisation des tests (précision d'EF-25) : la quantité de mouvement totale barycentrique est voisine de zéro ; une
  erreur relative à zéro n'a pas de sens. On compare `|ΔP|` à `Σ_i |m_i v_i|` et `|ΔM|` à `M_total` ([tolerances.md](tolerances.md)).

## Bilan d'énergie (EF-26)

$$Q_{\text{diss}} = \tfrac12\, \mu_{\text{red}}\, V_i^2$$

- C'est l'énergie cinétique de la paire dans son référentiel du centre de masse au contact : une fusion parfaite la
  dissipe entièrement (chaleur, déformation, éjecta). Affichage en J et en tonnes de TNT : `Q_diss / 4,184 × 10⁹`
  ([NIST SP 811](constantes.md#constantes-fondamentales)).
- **Énergie N-corps** (`E = Σ ½ m_i v_i² − Σ_{i<j} G m_i m_j / r_ij`, corps massifs) : la fusion la change de
  `ΔE = −Q_diss + G m_t m_p / (R_t + R_p) + δ_3`. Le deuxième terme est l'énergie potentielle mutuelle, qui disparaît de
  la somme quand les deux points deviennent un seul ; `δ_3` est la variation, d'ordre quadrupolaire, du potentiel avec les
  autres corps (exemple Terre–Lune pour un impact lunaire : `|δ_3| ~ 10⁻⁷ Q_diss`, estimation). Les deux sont consignés.
- Ignoré : variation de l'énergie de liaison propre du corps fusionné (significative pour un impact géant), énergie de
  rotation. Le bilan affiché est `Q_diss` seul (EF-26).

## Cratère (EF-27)

Source : Collins, G. S., Melosh, H. J., Marcus, R. A. 2005, « Earth Impact Effects Program », Meteoritics & Planetary
Science 40(6):817–840, doi:10.1111/j.1945-5100.2005.tb00157.x — **vérifiée le 2026-10-11** (copie ADS, p. 823–825 ;
équations relues sur l'image des pages).

| Étape | Formule (SI sauf mention) | Réf. |
|---|---|---|
| Cratère transitoire | `D_tc = 1,161 (ρ_p/ρ_t)^{1/3} L^{0,78} V_i^{0,44} g^{−0,22} sin^{1/3} θ_C`, `L = 2 R_p` | éq. 21 (Terre : g = g_E) |
| Profondeur transitoire | `d_tc = D_tc / (2√2)` | Fig. 3 / éq. 25 |
| Volume transitoire | `V_tc = π D_tc³ / (16 √2)` | éq. 46 |
| Simple ou complexe | simple si `1,25 D_tc ≤ D_c` (Terre : `D_tc ≤ 2,56 km`) | texte p. 824 |
| Cratère final simple | `D_fr = 1,25 D_tc` | éq. 22 |
| Cratère final complexe | `D_fr = 1,17 D_tc^{1,13} / D_c^{0,13}` (D en **km**) | éq. 27 (McKinnon & Schenk 1985) |
| Diamètre de transition | Terre `D_c = 3,2 km` (Collins) ; autre corps `D_c = 3,2 km × g_Terre / g_t`, `g_Terre = 9,82 m s⁻²` (dérivé, [constantes.md](constantes.md#rayons-masses-affichées-densités)) | Pike 1980, Icarus 43, doi:10.1016/0019-1035(80)90083-4 : le diamètre d'apparition des cratères complexes varie comme 1/g (résumé vérifié) ; **l'ancrage 3,2 km × g_Terre/g est une extrapolation de l'astrophysicist**. Lune : 19,3 km |

Domaine de validité et limites :

- Cible rocheuse solide, régime de gravité (cratères de plus de « quelques centaines de mètres » sur Terre, Collins
  p. 823). Pour une cible d'eau la constante devient 1,365 ; les cibles glacées (Pluton, Cérès en partie) ne sont pas
  couvertes : résultat affiché avec la mention « extrapolation (cible glacée) ».
- Constantes « connues dans une plage de 0,8 à 1,5 » (Collins p. 823) : incertitude d'un facteur ~1,5 sur `D_tc`.
- **Généralisation à d'autres corps** : remplacement de `g_E` par `g_t` (loi π de Schmidt & Housen 1987, sur laquelle
  repose l'éq. 21) et de `D_c` par l'échelle en 1/g. Extrapolation consignée, affichée « estimation ».
- **Atmosphère ignorée** (point ouvert P2) : le diamètre et la vitesse sont ceux du projectile au contact. Pour la Terre,
  un petit corps pierreux (< ~100 m, ordre de grandeur NON VÉRIFIÉ) se fragmente en altitude et ne forme pas de cratère
  unique ; le résultat surestime alors le cratère. Mention « atmosphère non modélisée » pour Terre, Vénus, Mars.
- Cratère **non calculé** (« sans objet ») si : cible sans surface solide (Soleil, Jupiter, Saturne, Uranus, Neptune) ;
  `γ > 10⁻³` (impact géant, régime L&S seul) ; régime L&S ≠ fusion parfaite ou accrétion partielle ; `D_fr > R_t`.
  Les seuils `γ ≤ 10⁻³` et `D_fr ≤ R_t` sont des propositions de l'astrophysicist (pas dans la source).
- `θ_C < 15°` : mention « impact rasant, estimation peu fiable » (Collins discute le domaine angulaire pour la fusion,
  p. 825 ; seuil repris par prudence).

Cas de test publiés (Collins et al. 2005, Table 6 ; θ_C = 45°, V_i = 20 km s⁻¹, Terre, cible 2750 kg m⁻³, projectile
pierreux 2700 kg m⁻³, aucune atmosphère ne ralentit ces corps selon la source) :

| Projectile | `D_fr` publié | `D_fr` recalculé (g = 9,81) le 2026-10-11 | Type |
|---|---|---|---|
| 1,75 km | 23,7 km | 23,79 km | complexe |
| 18 km | 186 km | 185,6 km | complexe |

Énergies de la même table reproduites : 1,5 × 10²¹ J et 1,65 × 10²⁴ J. Le cas Barringer (fer, 40 m) dépend du modèle
d'entrée atmosphérique (vitesse réduite de 50 %) : non testable en R1.

## Régime de collision (EF-28)

Source : Leinhardt, Z. M., Stewart, S. T. 2012, « Collisions between gravity-dominated bodies. I. Outcome regimes and
scaling laws », ApJ 745:79, doi:10.1088/0004-637X/745/1/79, arXiv:1106.6084 — **vérifiée le 2026-10-11** (texte
intégral, éq. 1–53 et annexe 8.1).

### Paramètres matériau

| Cible | c* | μ̄ | Source |
|---|---|---|---|
| `R_t ≥ 1000 km` (« planètes hydrodynamiques ») | 1,9 ± 0,3 | 0,36 ± 0,01 | L&S 2012, §3.1.4 et §6.3 (« As bodies grow into protoplanets (~1000 km) ») |
| `R_t < 1000 km` (« petits corps ») | 5 ± 2 | 0,37 ± 0,01 | même source |

Le seuil de 1000 km traduit l'ordre de grandeur cité par la source ; ce n'est pas une frontière nette. R1 : Lune et
planètes → 1,9 ; Cérès, Vesta, Pallas, astéroïdes → 5.

### Calcul (annexe 8.1 de L&S 2012)

| # | Grandeur | Formule | Éq. |
|---|---|---|---|
| 1 | Énergie spécifique (CM) | `Q_R = ½ μ_red V_i² / M_tot` | 1 |
| 2 | Rayon équivalent | `R_C1 = (3 M_tot / (4π ρ_1))^{1/3}`, `ρ_1 = 1000 kg m⁻³` | déf. §3 |
| 3 | Disruption 1:1 | `Q*_RD,γ=1 = c* (4/5) π ρ_1 G R_C1²` | 28 |
| 4 | Rapport de masse | `Q*_RD = Q*_RD,γ=1 [ (γ+1)² / (4γ) ]^{2/(3μ̄) − 1}` | 23 |
| 5 | Masse en interaction | `B = (R_t + R_p) b`, `l = R_t + R_p − B` ; `α = (3 R_p l² − l³)/(4 R_p³)`, et `α = 1` si `l ≥ 2 R_p` | 7, 11 |
| 6 | Masse réduite en interaction | `μ_α = α m_p m_t / (α m_p + m_t)` | 12 |
| 7 | Correction d'angle | `Q'*_RD = (μ_red/μ_α)^{2 − 3μ̄/2} Q*_RD` | 15 |
| 8 | Paramètre critique | `b_crit = R_t / (R_t + R_p)` ; rasant si `b > b_crit` | 6 |
| 9 | Vitesse de fusion | `V'_esc = √(2 G M' / R')`, `M' = m_t + α m_p`, `R' = (3M'/(4π ρ_t,moy))^{1/3}` (densité moyenne de la cible) | 53 |
| 10 | Seuil d'érosion | `M_lr = m_t` dans la loi universelle → `Q_R,ero = 2 Q'*_RD m_p / M_tot` ; `V_ero = √(2 Q_R,ero M_tot / μ_red)` | 5, 1 |
| 11 | Seuil super-catastrophique | `M_lr = 0,1 M_tot` → `Q_R,sc = 1,8 Q'*_RD` ; `V_sc = √(2 Q_R,sc M_tot / μ_red)` | 5, 1 |

Classement (dans cet ordre) :

| Condition | Régime affiché |
|---|---|
| `V_i < V'_esc` | fusion parfaite |
| `V_i ≥ V_sc` | super-catastrophique |
| `V_ero ≤ V_i < V_sc` | érosion (disruption) |
| `V'_esc ≤ V_i < V_ero` et `b < b_crit` | accrétion partielle ; libellé « cratérisation » si `γ ≤ 10⁻³` (seuil proposé ; L&S : « M_p ≪ M_targ, M_lr ∼ M_targ ») |
| `V'_esc ≤ V_i < V_ero` et `b ≥ b_crit` | hit-and-run |

Masse du plus gros fragment (pour les débris) :

- fusion parfaite : `M_lr = M_tot` ; hit-and-run : `M_lr ≈ m_t` (L&S annexe) ;
- `Q_R/Q'*_RD < 1,8` : `M_lr / M_tot = −0,5 (Q_R/Q'*_RD − 1) + 0,5` (loi universelle, éq. 5 ; dispersion ~10 % pour
  b ≤ 0,35, plus pour les impacts obliques, §3.1.1) ;
- `Q_R/Q'*_RD ≥ 1,8` : `M_lr / M_tot = (0,1 / 1,8^η) (Q_R/Q'*_RD)^η`, `η = −1,5` (éq. 44).

Domaine de validité :

- Corps dominés par la gravité, sans gaz (§6.2 : aucun corps étudié ne contient de fraction gazeuse) ; sphériques, sans
  rotation préalable, sans effets de marée. Soleil et planètes géantes en cible : régime affiché « hors domaine (corps
  gazeux) », la fusion est quand même appliquée.
- Rapports de masse calibrés de 1:1 à ~1:45 000 (§6.2.1, cibles solides). Pour `γ < 2 × 10⁻⁵` (ex. météore sur la Lune,
  γ ~ 10⁻¹⁶), le classement reste défini (cratérisation) mais `Q'*_RD` est extrapolé de nombreux ordres de grandeur :
  mention « hors calibration L&S ».
- La transition rasant / non rasant à `b_crit` est artificiellement abrupte (§5.2).

Cas de test tirés de la publication (L&S 2012, Table 1) :

| Test | Entrée | Attendu | Tolérance |
|---|---|---|---|
| α (éq. 11) | `γ, b` de la Table 1 (cible PKDGRAV : M = 4,2 × 10¹⁵ kg, R = 10 km, même densité) | colonne α : γ=1 b=0,35 → 0,72 ; γ=1 b=0,70 → 0,22 ; γ=1 b=0,90 → 0,03 ; γ=0,25 b=0,35 → 0,93 ; γ=0,25 b=0,70 → 0,33 ; γ=0,25 b=0,90 → 0,05 ; γ=0,1 b=0,70 → 0,46 ; γ=0,1 b=0,90 → 0,07 ; γ=0,025 b=0,70 → 0,74 ; γ=0,025 b=0,90 → 0,12 | ± 0,005 (arrondi de la table). Reproduit le 2026-10-11 |
| Loi universelle (éq. 5) | `Q_R` et `Q'*_RD` empiriques de la Table 1 | colonne « M_lr/M_tot Predicted » (ex. γ=0,25, b=0, V=30 m/s : Q_R = 72, Q'* = 130 → 0,72) | ± 0,01 |
| Modèle complet (éq. 23, 28, 15) | cible PKDGRAV, c* = 5,5, μ̄ = 0,365 (meilleur ajustement PKDGRAV, §6.2.1), b = 0 | `Q'*_RD` empirique de la Table 1 : γ=1 → 110 ; γ=0,25 → 130 ; γ=0,1 → 160 ; γ=0,025 → 640 J kg⁻¹ | facteur 2 (L&S §3.1.2 : correction « usually within a factor of 2 ») ; mesuré le 2026-10-11 : rapports 1,33 / 1,19 / 1,54 / 1,03 |

## Débris indicatifs (EF-29)

Toutes ces grandeurs sont affichées avec la mention « estimation » / « estimate ». Aucune particule de débris n'est
simulée en R1.

| Grandeur | Formule | Source | Quand |
|---|---|---|---|
| Masse non liée au plus gros fragment | `M_deb = M_tot − M_lr` | L&S 2012, éq. 5 / 44 | tous régimes ; hit-and-run : `M_deb ≈ m_p` (le projectile repart, non simulé) |
| Deuxième plus gros fragment | `M_slr / M_tot = (3 − β)(1 − N_lr M_lr/M_tot) / (N_slr β)`, `β = 2,85`, `N_lr = 1`, `N_slr = 2` | L&S 2012, éq. 37 et annexe | érosion, super-catastrophique |
| Masse excavée du cratère | `M_ej = ρ_t V_tc` (retombe en majorité) | Collins et al. 2005, éq. 46 | si un cratère est calculé |

Ignoré : distributions de taille et de vitesse des fragments (L&S éq. 31, 39), masse s'échappant de la cible en
cratérisation (L&S annexe : ~0,01 m_p à V_i ~ v_esc, d'après Housen & Holsapple 2011, non relu).

## Limite de Roche (EF-29b)

Source : Murray & Dermott 1999, *Solar System Dynamics* (CUP), cité et écrit par Hesselbrock & Minton 2019,
arXiv:1811.11884, éq. 1–2 (vérifié dans le preprint le 2026-10-11 ; **Murray & Dermott non relu**).

$$a_{\text{fluide}} \approx 2{,}456\, R_P \left(\frac{\rho_P}{\rho_S}\right)^{1/3}, \qquad a_{\text{rigide}} = R_P \left(\frac{3\rho_P}{\rho_S}\right)^{1/3} \approx 1{,}442\, R_P \left(\frac{\rho_P}{\rho_S}\right)^{1/3}$$

`P` = primaire (plus massif), `S` = secondaire, densités moyennes.

- **Qui** (E2.2a, [evenements-astres.md § 2.1](evenements-astres.md#21-qui-quand), qui fait foi) : sous `a_fluide`, sans contact prévu,
  les **planètes, les lunes et Pluton sont rompus** ([§ 2](evenements-astres.md#2-rupture-par-marée)) ; les astéroïdes (Cérès, Pallas et Vesta compris),
  les comètes, les météores et les visiteurs sont **seulement avertis** ; les étoiles sont averties avec leur propre texte ; les restes, ni rompus ni avertis. Un amas de débris n'est
  ni rompu de nouveau ni averti.
- **Règle d'avertissement R1** (petits corps) : pour toute paire avec `m_S ≤ 0,1 m_P` (la formule suppose `m_S ≪ m_P`), avertissement
  « sous la limite de marée d'un corps fluide ; sa cohésion est inconnue, la rupture n'est pas calculée » quand la distance centre à centre
  devient inférieure à `a_fluide` (limite la plus large, adaptée aux agrégats et aux corps peu cohésifs ; Hesselbrock & Minton : la limite
  rigide est une borne inférieure pour un satellite sans cohésion). Un avertissement par entrée dans la zone ; réarmé à la sortie.
- Valeurs réelles (dérivées des densités de [constantes.md](constantes.md)) : Lune autour de la Terre, `a_fluide ≈ 18 500 km`
  (Lune à ~384 000 km : pas d'avertissement) ; Terre autour du Soleil, `a_fluide ≈ 1,08 × 10⁶ km`.
- **Problème signalé (P6)** : comme `2,456 (ρ_P/ρ_S)^{1/3} > 1 + R_S/R_P` dans presque tous les cas, tout impacteur
  franchit la limite de Roche de sa cible juste avant le contact : l'avertissement précéderait chaque impact.
  Recommandation : intégrer cet avertissement au rapport d'impact quand le contact suit dans la même rencontre.
- Domaine : les petits corps cohésifs (roche monolithique) résistent aux marées bien en deçà de `a_fluide` : leur cohésion est inconnue,
  aucune rupture n'est calculée pour eux (EVA § 2.1). Un filtrage par taille (Holsapple & Michel 2006, Icarus 183:331, **NON VÉRIFIÉ**) est
  possible mais non retenu.

### Règle sans état (lot P6, question A2, 2026-11-11) : **confirmé avec modification**

La règle « A » d'ADR-0023 est retenue : aucun état par paire, un avertissement par entrée, réarmé à la sortie. Trois
précisions et une extension :

**Forme en GM** (vérifiée par le calcul). Avec des densités moyennes `ρ = 3μ/(4π G R³)`, on a
`(ρ_P/ρ_S)^{1/3} = (μ_P/μ_S)^{1/3} R_S/R_P`, donc

$$a_{\text{fluide}} = 2{,}456\, R_P \left(\frac{\rho_P}{\rho_S}\right)^{1/3} = 2{,}456\, R_S \left(\frac{\mu_P}{\mu_S}\right)^{1/3}.$$

`G` disparaît : on n'utilise que des GM. Valeurs de test, calculées avec les GM et rayons de [constantes.md](constantes.md) et
`G` CODATA 2022 : Lune/Terre 18 485,28 km ; Terre/Soleil 1 084 495,7 km ; masse-test R = 1 km, ρ = 3000 kg m⁻³
(`μ_S` = 838,717 m³ s⁻²) autour de la Terre : **19 166,19 km** (validation.md : 19 166 km).

| # | Règle |
|---|---|
| R-1 Paire éligible | Rayons > 0 et GM > 0 des deux corps. Masse-test : `μ_S` = masse d'impact ([A5](#masse-dimpact-dune-masse-test-a5--confirmé-avec-modification)) ; sans rayon ou sans masse connue, **aucune limite**. `P` = le corps massif face à une masse-test (une masse-test est toujours `S`) ; entre deux corps massifs, `P` = le μ le plus grand. Éligible si `μ_S ≤ 0,1 μ_P` (R1 ci-dessus). Une masse-test plus lourde que `0,1 μ_P` n'a pas de limite : sa gravité n'est pas simulée et la formule suppose `m_S ≪ m_P` |
| R-2 Entrée | (a) passage de `d > a_fluide` à `d ≤ a_fluide` dans un pas ou sous-pas **avant** ; (b) **extension** : à `t_e` d'un événement qui crée `P` ou `S`, change l'état, le GM ou le rayon de `P` ou de `S`, si la paire est sous `a_fluide` recalculée avec les nouvelles valeurs. La reconstruction des masses-tests après un événement massif (`rebuild_for_field`) n'est pas une entrée, sauf pour les paires où le corps modifié est `P` (cas (b)) |
| R-3 Contact prévu | Contact prévu **si et seulement si** `r·v < 0` (approche) **et** `q ≤ R_P + R_S`, avec `r`, `v` l'état relatif de `S` par rapport à `P` et `q` le périastre osculateur à deux corps sous **`μ_rel = μ_P + μ_S,dyn`** : `μ_S,dyn = μ_S` si `S` est massif, **0 si `S` est une masse-test** (elle ne tire pas sur `P` dans la simulation) |
| R-4 Sortie | Contact prévu : aucun avertissement ni rupture (l'impact l'emporte) ; le rapport d'impact porte la mention de marée `impact-tidal-disruption-not-simulated` (si `roche_applies` et `a_fluide > R_t + R_p`). Sinon : une rupture, un avertissement `tidal-warning` ou rien, selon la catégorie de `S` (« Qui » ci-dessus). Réarmement quand `d > a_fluide` |

Raison de R-3 « approche » : un objet créé ou déplacé dans la zone en s'éloignant de `P`, avec un périastre
osculateur passé sous la surface, ne touchera pas `P` sur cette branche. Sans cette condition, il ne recevrait aucun
avertissement.
Raison de R-2 (b) : une augmentation de masse de `P` peut placer un satellite sous sa limite (Lune : `a_fluide`
dépasse 384 400 km pour `μ_Terre × 9 000`, calcul `(384 400 / 18 485,28)³` ≈ 8 993). C'est un scénario « et si »
attendu, que la règle « créé ou déplacé » seule laissait muet.

**R-2 (b) sur les membres d'un système** (lot 1f d'E1.2, passe 5, `fb852f4` ; règle P-B,
[lunes § 10](lunes-et-aplatissement.md#10-roche-impacts-forme-aplatie)). L'édition d'un membre (planète ou lune d'un sous-système)
à `t_e` est un événement de R-2 (b) pour ce membre :

- les masses-tests sont réexaminées « à l'instant » face aux **membres édités**, vus comme corps virtuels (un membre n'est examiné
  que si la masse-test est dans la couronne `R_out` de son système, où le système remplace son barycentre) ;
- seules les entrées dont un membre édité est partie sont retirées et recalculées ; les autres gardent leur instant (paires de
  membres non édités, entrées `(membre non édité, masse-test)`). Un membre retiré emporte ses entrées ;
- le **barycentre d'un système vivant n'est jamais traité comme un corps du global** pour les entrées : le système y est représenté
  par ses membres. Un événement qui touche le barycentre n'arme donc pas d'examen face à lui.

Mesures (`crates/world/tests/e12_1f_member_edit_roche.rs`, 2026-12-03 sur `283e312`, `--release`) : météore de 10⁶ kg et 10 m
de rayon. GM d'Io × 8 : `a_fluide` passe de 10 977 577 m à 21 955 154 m (× 8^{1/3} = 2) ; la masse-test, à `d` = 15 375 376 m,
reçoit une entrée `(Io, masse-test)` à `t_e` exactement (aucune avant le correctif). Europe éditée puis Io au même instant :
`a_fluide` d'Europe 17 849 624 m, `d` = 12 501 100 m, l'entrée `(Europe, masse-test)` de `t_e` reste après l'édition d'Io.
Déterminisme 1, 2 et 6 fils, retours et annulation : identité. Valeurs recalculées par l'astrophysicist avec `a_fluide = 2,456 R_S
(μ_P/μ_S)^{1/3}` et les GM de [constantes.md](constantes.md) : 1,098 × 10⁷ m (Io) et 8,92 × 10⁶ m (Europe) avant édition, cohérentes.

**Limites déclarées** : deux événements au **même instant**, dont un retrait de membre après l'armement d'un examen virtuel, ne
sont pas gérés (limite du code, aucun test). Un examen différé exécuté sur un état commun
dont l'instant s'écarte de plus de 1 ms de celui de l'examen est **refusé** avec une erreur (`f210adb`, garde-fou ; aucun chemin
actuel n'y mène) : jamais d'entrée datée sur un état périmé.

**Domaine de la prédiction à deux corps.** La prédiction de `q` ignore l'attraction des autres corps sur la branche
entrante. L'erreur relative est de l'ordre du rapport des accélérations de marée et centrale, `~3 (a_fluide / R_H,P)³`
(estimation, ordre de grandeur, **non mesurée**), avec `R_H,P` le rayon de Hill de `P` autour de son propre attracteur.
Valeurs R1 (calcul) : Lune avec une masse-test de 3000 kg m⁻³, `a_fluide` = 4 424 km et `R_H` = 61 524 km (rapport
0,072, erreur ~10⁻³, soit ~4 km sur `q`) ; Terre, 19 166 km contre 1 496 559 km (0,013) ; autour du Soleil, la
prédiction n'est limitée que par les planètes. Une paire avec `|q − (R_P + R_S)|` sous cette erreur peut être mal
classée : avertissement suivi d'un impact (les deux sont émis), ou impact prévu qui n'a pas lieu (aucun avertissement
pour ce survol). Ce cas est accepté en R1.

**Ce que la règle ignore** : pour les petits corps, la rupture elle-même (aucun fragment) et la cohésion (avertissement aussi pour un monolithe
de 1 m en orbite basse, sous 19 166 km) ; pour tous, la rotation et la forme des corps, et l'écart à `m_S ≪ m_P` jusqu'à `μ_S = 0,1 μ_P`.
La rupture des planètes, des lunes et de Pluton est décrite par [evenements-astres.md § 2](evenements-astres.md#2-rupture-par-marée).

## Cas de référence chiffrés

Calculés le 2026-10-11 avec les formules de ce fichier (implémentation de référence de l'astrophysicist, Python), pour
les tests unitaires de bout en bout. Tolérance : 10⁻⁶ relatif sur les grandeurs continues, égalité sur le régime.

| Cas | Entrées | Résultats |
|---|---|---|
| A — démo EF-30 | Météore pierreux R_p = 10 m, ρ_p = 3000 kg m⁻³ (m_p = 1,2566 × 10⁷ kg), Lune (μ, R de [constantes.md](constantes.md), ρ_t = 3343,88), V_i = 20 km s⁻¹, θ_C = 45° (b = 0,7071) | `Q_diss` = 2,5133 × 10¹⁵ J (600,7 kt TNT) ; g = 1,6242 m s⁻² ; D_c = 19,35 km (3,2 km × 9,82 / 1,6242, corrigé le 2026-11-11 : 19,33 venait de g_Terre = 9,81) ; D_tc = 724,2 m ; D_fr = 905,3 m (simple) ; V_tc = 5,274 × 10⁷ m³ ; M_ej = 1,763 × 10¹¹ kg ; régime : accrétion partielle (cratérisation) ; V'_esc = 2375,7 m s⁻¹ ; c* = 1,9 ; M_deb ≈ 0 |
| B | Corps de GM Mars-système sur la Terre, R_p = 3389,5 km, V_i = 1,1 × √(2G M_tot/(R_t+R_p)) = 10 461,7 m s⁻¹, b = 0,7 | α = 0,3985 ; b_crit = 0,6527 ; V'_esc = 11 343,6 m s⁻¹ → fusion parfaite |
| C | Corps de GM Vesta (R = 261,385 km) sur Cérès, frontal, V_i = 5 km s⁻¹ | c* = 5 ; Q'*_RD = 4,969 × 10⁵ J kg⁻¹ ; V_ero = 1592,6 m s⁻¹ ; V_sc = 3248,5 m s⁻¹ → super-catastrophique ; M_lr/M_tot = 0,02742 |
| C' | Idem à 0,5 km s⁻¹ | V'_esc = 560,1 m s⁻¹ → fusion parfaite |

Pour ces cas, G = 6,674 30 × 10⁻¹¹ et les GM et rayons de [constantes.md](constantes.md) (Lune : μ = 4,902 800 118 × 10¹²).

## Préréglages de l'interface (lot U3, relu le 2026-11-15)

Les préréglages du formulaire « Créer un corps » sont des valeurs de départ modifiables, pas des données d'objets réels.

| Type | Valeurs | Masse | Source et plausibilité |
|---|---|---|---|
| Météore | R = 10 m, ρ = 3 000 kg m⁻³ | 1,2566 × 10⁷ kg (masse-test) | Cas A ci-dessus (démo EF-30) |
| Astéroïde | R = 1 km, ρ = 3 000 kg m⁻³ | 1,2566 × 10¹³ kg, μ = 838,717 m³ s⁻² (masse-test, sous 10¹⁶ kg) | Valeur de test de la [§ Limite de Roche](#limite-de-roche-ef-29b) (19 166 km autour de la Terre). **Plausibilité** : densité moyenne des astéroïdes de type S, Carry, B. 2012, « Density of asteroids », Planet. Space Sci. 73, 98, arXiv:1203.4336, Table 3 (relue le 2026-11-15) : **2,72 ± 0,54 g cm⁻³** (11 estimations de précision ≤ 20 %) ; 3 000 kg m⁻³ est à +0,5 σ, une roche compacte. Un type C est bien moins dense (1,33 ± 0,58 g cm⁻³, même table), un petit agrégat aussi (Itokawa : 1,91 ± 0,21 g cm⁻³, Table 1) |

**Validé** : R = 1 km et ρ = 3 000 kg m⁻³ restent le préréglage « astéroïde ». La colonne « source » du plan U3 doit
citer Carry 2012 pour la densité, en plus de la valeur de test : une valeur de test n'est pas, à elle seule, une
justification physique. Garder la même densité que le météore rend les deux préréglages comparables (même matériau,
taille × 100).
