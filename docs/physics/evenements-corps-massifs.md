# Modification et retrait d'un corps massif (lot P5b)

_Version : 2026-11-04, décisions O-1 à O-5 et D55 reportées ; 2026-11-10, règle `dt_max` D61 (§ 6.3, § 10.1) ; 2026-11-23, révision D110 (§ 6.3 : état global seul, rejeu de `TOL-53`) ; 2026-11-24, D118 (§ 6.3 : justification de D110 corrigée, plafond intérieur sous `R_PB`, cas 3 et 4 du rejeu précisés ; § 5.3 : 1PN sans primaire ; seconde passe : raccord C², `TOL-53` = erreur de pas sur le modèle du produit, erreur de modèle rapportée à part) ; 2026-11-25 (§ 6.3 : D119 cité, résultat officiel du rejeu de `TOL-53` au banc B0) ; 2026-12-24, D165 (§ 6.4 : étoile compagne, plafond local des paires ; § 10.2), puis `TOL-53b` version 2 (la version 1 ne tenait pas à 5 au), autres masses d'étoile, V12 à V14, T19 (f). Propriétaire : `astrophysicist`. Exigences : EF-16, EF-17, EF-20, CA-41, CA-42. Complète
[modele-dynamique.md § Application des événements](modele-dynamique.md#application-des-événements) et
[masses-tests-pas-decouples.md § 3](masses-tests-pas-decouples.md#3-points-de-synchronisation). Aucune valeur de ce
fichier ne vient d'une publication nouvelle : les nombres sont des mesures du 2026-11-04 (§ 9), les constantes et
tolérances renvoient à [constantes.md](constantes.md) et [tolerances.md](tolerances.md)._

## 1. Règles

1. **Tout changement d'un corps massif passe par un seul chemin** : coupe exacte à `t_e`, nouvel état massif,
   intégrateur massif réinitialisé, masses-tests reconstruites à neuf sur le nouveau champ (§ 2).
2. **Les états des corps restants sont recopiés bit à bit à `t_e`.** Aucun recentrage (§ 3).
3. **Aucune redistribution.** Un retrait enlève la masse, l'impulsion, le moment cinétique et l'énergie du corps. Les
   invariants sautent d'une quantité exactement calculable, puis les nouvelles valeurs sont conservées (§ 4).
4. **Le primaire disparaît, ses dépendances aussi** : 1PN coupé avant la réinitialisation, `primary = None`, limiteur
   de rencontre élargi à tous les corps. Aucun corps n'est promu primaire (§ 5).
5. **Le champ des masses-tests change à `t_e` exactement** : coupe avec l'ancienne table, anneau vidé, puis nouvelle
   table, avant le premier polynôme du nouveau massif. Aucune donnée des masses-tests ne remonte vers le massif (§ 6).
6. `dt_max` des masses-tests est recalculé à chaque événement massif, sans dépasser 32 j (§ 6.3).

## 2. Procédure à `t_e`

| Étape | Action | Pourquoi |
|---|---|---|
| 0 | Valider la demande (§ 5.2) **avant** toute coupe | Un refus ne change rien (`state_hash` identique) |
| 1 | `advance_to(t_e)`, puis `hard_sync(t_e, true)` | Le massif a dépassé `t_e` par pas naturels, puis il est repris du pas qui contient `t_e` (§ 8, E1) |
| 2 | Lire `S = massive.state()` : `S.t_tdb_s == t_e` (EF-14), appliquer le changement sur une copie | Modification de GM, rayon, position, vitesse, ou retrait du corps de `bodies`, ordre des autres inchangé |
| 3 | Si le primaire est retiré : `primary = None`, `solar_1pn = false` **avant** `reset` | Règle 2 du primaire ([modele-dynamique.md](modele-dynamique.md#correction-post-newtonienne-1pn-du-soleil)) : sinon Mercure passe à l'indice 0 et porte le terme 1PN |
| 4 | `massive.reset(&S', forces)` | Seul moyen de changer GM ou le nombre de corps ; donne aussi le pas d'essai `dt_init` |
| 5 | Reconstruire le propagateur : positions et vitesses des masses-tests à `t_e`, particules neuves (`ParticleState::new`), table GM et rayons tirée de `S'`, `primary`, `solar_1pn`, `dt_max` (§ 6.3), `t_g = t_e`, anneau vide de taille `S'.bodies.len()`, tampons des fragments redimensionnés | § 6, § 7 |
| 6 | Remettre à jour `locals`, la table des constantes, `Engine::locals`, l'index du monde | Une seule source pour GM et rayons, § 8, E3 |
| 7 | Publier le changement dans le magasin, avec provenance « modifié (événement n) » | EF-44, ENF-24 |

Un retrait est donc, par construction, **une nouvelle simulation lancée depuis l'état à `t_e`** : c'est mot pour mot le
critère d'EF-20, et le test d'acceptation est une égalité bit à bit (T1, § 10).

Le même chemin sert à la masse, au rayon, à la position et à la vitesse. Pour le rayon seul, la force ne change pas et
la réinitialisation n'est pas nécessaire (§ 7), mais elle reste permise : mesurée sans effet (`TOL-50`), elle évite un
second chemin et une table de rayons à double source.

## 3. Repère : pas de recentrage

**Réponse : on garde le repère, on ne recentre jamais.** Le repère de simulation reste inertiel, axes ICRF, origine
inchangée. Après un événement, cette origine n'est plus le barycentre du système simulé ; elle reste un point en
mouvement uniforme, ce qui suffit.

Justification physique : les équations de Newton sont invariantes par transformation de Galilée, et le terme 1PN n'utilise
que `r` et `v` relatifs au primaire. Le test de boost galiléen du lot P1 le contrôle. Une vitesse du barycentre non nulle
n'a aucun effet dynamique.

Saut du barycentre après l'événement (mesuré, 14 corps, `t_e` = T0 + 137,3 j, T0 = 2026-01-01 00:00 TDB) :

| Événement | `|R'|` | `|V'|` | Dérive du barycentre à + 100 ans |
|---|---|---|---|
| Aucun (rappel) | 1,16 × 10⁵ m | 1,68 × 10⁻⁵ m/s | ~53 km ([README](README.md#repère)) |
| Retrait de la Lune | 1,11 × 10⁵ m | 1,04 × 10⁻³ m/s | 3 300 km |
| Retrait de la Terre | 3,66 × 10⁵ m | 0,088 m/s | 2,8 × 10⁵ km |
| Retrait de Jupiter, ou Jupiter × 2 | 7,5 × 10⁸ m | 12,3 m/s | 0,26 au |
| Soleil × 0,75, Soleil × 1,5 | 2,9 × 10⁸ m | 3,97 m/s | 0,08 au |
| Retrait du Soleil | 6,5 × 10¹¹ m (4,3 au) | 8,9 km/s | 188 au |

Effets d'un recentrage s'il était fait :

| Sujet | Sans recentrage (retenu) | Avec recentrage |
|---|---|---|
| Positions et vitesses affichées à `t_e` | Continues, bit à bit | Tous les corps sautent de `R'` et prennent `−V'` : 4,3 au et 8,9 km/s pour le Soleil retiré |
| EF-20 | Tenu tel quel | Faux : la trajectoire des autres corps n'égale plus celle d'une simulation lancée depuis leur état au même instant |
| Comparaison avec ou sans événement | Différence = effet de l'événement seul | Polluée par une translation et un boost |
| Précision f64 | Mesuré sans perte : 7,9 × 10⁻³ m à |r| = 9,5 × 10¹³ m (§ 9, `TOL-52`) | Gain nul |

**Éphémérides et Horizons.** L'état initial et les éphémérides de référence ne changent pas : ce sont des données, lues
une fois à T0 ou à un saut (EF-07). Avant `t_e`, la trajectoire reste celle du scénario sans événement, et `TOL-01` à
`TOL-06` s'y appliquent. Après `t_e`, comparer à Horizons n'a plus de sens : l'écart mesure l'effet de l'événement, pas une
erreur. Ces tolérances ne sont évaluées que sur un journal sans événement. Après `t_e`, les références sont l'oracle
REBOUND, les cas analytiques et les bilans (§ 10).

Un utilisateur peut vouloir une vue centrée sur le barycentre : c'est une translation d'affichage (rendu relatif à la
caméra, ADR-0010), sans effet sur l'état.

## 4. Conservation

### 4.1 Ce qui saute à `t_e`

Notation en poids GM (la masse ne sert qu'à l'affichage) : `E = ½ Σ μ_i v_i² − Σ_{i<j} μ_i μ_j / r_ij`,
`L = Σ μ_i r_i × v_i`, `P = Σ μ_i v_i`, `M = Σ μ_i`. Pour obtenir des joules, diviser par G ([constantes.md](constantes.md)).

Avec `U_k = Σ_{j≠k} μ_j / r_kj`, sommes sur l'état d'avant :

| Grandeur | Retrait du corps k | GM du corps k changé de `δμ` |
|---|---|---|
| Positions, vitesses des autres corps | Inchangées, bit à bit | Inchangées, bit à bit |
| Position, vitesse de k | Disparaissent | Inchangées (bit à bit) |
| `M` | `−μ_k` | `+δμ` |
| `P` | `−μ_k v_k` | `+δμ v_k` |
| `L` | `−μ_k r_k × v_k` | `+δμ r_k × v_k` |
| `E` | `−½ μ_k v_k² + μ_k U_k` | `+½ δμ v_k² − δμ U_k` |

Rien n'est redistribué : ni l'impulsion, ni l'énergie de liaison du corps ne passent aux autres. La masse retirée sort du
système avec tout ce qu'elle portait. Ces sauts sont voulus et rapportés, jamais dissimulés.

Un changement de GM garde la **vitesse** (règle existante) et non l'impulsion du corps. Garder l'impulsion donnerait
`v' = v μ/μ'` : l'orbite d'une Terre doublée changerait fortement, contre l'intuition d'EF-16.

L'accélération de chaque corps saute à `t_e`, et ses dérivées avec elle : c'est la raison d'être de la coupe.

`E`, `L` et `P` dépendent du repère : le bilan se lit dans le repère de simulation, sans recentrage.

### 4.2 Invariants testables

| Instant | Invariant | Seuil |
|---|---|---|
| Avant `t_e` | Exécution avec événement et exécution sans événement coupée à `t_e` : mêmes bits ; `t == t_e` exact | Égalité |
| À `t_e` | Positions et vitesses des corps restants et des masses-tests : mêmes bits avant et après l'application | Égalité |
| À `t_e` | Bilan du tableau du § 4.1 | `TOL-49` |
| Après `t_e`, Newton pur | `E'`, `L'`, `P'`, barycentre en mouvement uniforme depuis `R'`, `V'` | `TOL-10` à `TOL-13` sur les **nouvelles** valeurs |
| Après `t_e`, 1PN actif | `P'` et barycentre comme ci-dessus ; énergie newtonienne bornée | `TOL-12`, `TOL-13`, `TOL-14` si μ☉ n'a pas changé |

Domaine de ces seuils : aucun péricentre mutuel sous la somme des rayons, car la détection de contact relève du lot P6.
**Hors domaine, Terre × 1000** : la Lune garde 1 km/s et plonge (e ≈ 0,999, calcul), `|ΔE'/E'|` = 2,1 × 10⁻¹⁰ en 23 ans,
288 000 pas par an. Ce n'est pas un défaut, c'est un impact non encore géré.

`TOL-14` ne s'étend pas à un changement de μ☉ : l'amplitude de l'oscillation suit l'excentricité (mesuré 1,3 × 10⁻⁸ à
Soleil × 0,75, 4,7 × 10⁻⁸ à Soleil × 1,5, contre 1,4 à 2,6 × 10⁻⁹ pour les autres événements).

Mesures sur 100 ans, échantillon tous les 0,1 an, Newton pur :

| Événement | Bilan E / L / P (`TOL-49`) | Dérive `E'` | Dérive `L'` | Dérive `P'` | Barycentre |
|---|---|---|---|---|---|
| Retrait de Jupiter | 5,8 × 10⁻¹⁶ / 1,6 × 10⁻¹⁶ / 1,6 × 10⁻¹⁷ | 2,2 × 10⁻¹⁵ | 5,4 × 10⁻¹⁶ | 5,5 × 10⁻¹⁶ | 2,3 × 10⁻⁵ m |
| Retrait de la Terre | 8,2 × 10⁻¹⁷ / 0 / 2,0 × 10⁻¹⁷ | 3,0 × 10⁻¹⁵ | 5,9 × 10⁻¹⁶ | 2,0 × 10⁻¹⁶ | 2,2 × 10⁻⁶ m |
| Retrait de la Lune | 1,6 × 10⁻¹⁶ / 4,3 × 10⁻¹⁸ / 2,9 × 10⁻¹⁷ | 2,6 × 10⁻¹⁵ | 5,7 × 10⁻¹⁶ | 1,8 × 10⁻¹⁶ | 7,2 × 10⁻⁷ m |
| Retrait du Soleil | 4,9 × 10⁻¹⁶ / 0 / 1,3 × 10⁻¹⁶ | 9,9 × 10⁻¹⁶ | 3,2 × 10⁻¹⁵ | 3,9 × 10⁻¹⁶ | 1,2 × 10⁻² m |
| Jupiter × 2 | 4,6 × 10⁻¹⁶ / 1,7 × 10⁻¹⁶ / 6,2 × 10⁻¹⁸ | 3,9 × 10⁻¹⁵ | 5,4 × 10⁻¹⁶ | 4,0 × 10⁻¹⁶ | 1,9 × 10⁻⁵ m |
| Soleil × 0,75 | 8,1 × 10⁻¹⁶ / 6,9 × 10⁻¹⁷ / 4,3 × 10⁻¹⁷ | 3,9 × 10⁻¹⁵ | 4,6 × 10⁻¹⁶ | 2,0 × 10⁻¹⁶ | 9,6 × 10⁻⁶ m |
| Soleil × 1,5 | 2,2 × 10⁻¹⁶ / 0 / 3,0 × 10⁻¹⁷ | 7,6 × 10⁻¹⁴ | 5,0 × 10⁻¹⁶ | 2,7 × 10⁻¹⁶ | 5,9 × 10⁻⁶ m |

Normalisations du bilan : `E` par `|E_avant| + |E_après|`, `L` par `max(|L_avant|, |L_après|)`, `P` par `Σ|μ_i v_i|`
(comme `TOL-12`, `P` total étant voisin de zéro).

## 5. Cas limites

### 5.1 Tableau

« Valide » : le modèle reste dans son domaine ; l'événement lui-même reste non physique (une masse ne disparaît pas), ce
que la provenance « modifié » signale. « Hors domaine » : autorisé, simulé par extrapolation, marqué (D27).

| Cas | Verdict | Effet modélisé | Limites |
|---|---|---|---|
| Retrait de Jupiter | Valide | Newton + 1PN, même primaire. Le Soleil garde sa vitesse de reflet, ~12 m/s | Retire le **système** jovien : le corps simulé est le barycentre avec GM du système ([constantes.md](constantes.md#choix-barycentre-ou-corps)). Vrai aussi pour Mars, Saturne, Uranus, Neptune, Pluton |
| Retrait de la Terre | Valide | La Lune garde sa vitesse et part sur une orbite héliocentrique. Pas massif de ~1,3 j à ~2,3 j : 160 pas par an au lieu de 286, la Lune cessant d'imposer le pas | Aucun lien Terre–Lune n'existe dans la dynamique : rien à défaire |
| Retrait de la Lune | Valide | Même gain de pas | — |
| Retrait du Soleil | Valide pour la dynamique ; **sans primaire** (§ 5.3) | 1PN coupé, planètes et masses-tests presque en ligne droite, E > 0. La paire Terre–Lune reste liée. 483 pas massifs par an | Toutes les grandeurs héliocentriques n'ont plus de sens (§ 5.3) |
| Retrait du dernier corps massif | **Refusé** | — | `NBodyRegion::new` refuse déjà une région sans corps massif ; sans champ, la région n'a pas d'objet dynamique |
| Masse mise à zéro | **Refusée** (EF-16) | Message : utiliser le retrait | — |
| Masse très petite, ≥ 1 kg | Valide | Corps quasi test **qui reste massif** : son rôle ne change pas (EF-21 ne vaut qu'à la création). Lune à 1 kg : 277 pas par an ; Soleil à 1 kg : 487 pas par an | Soleil de très petite masse : avertissement de la règle 6 du primaire, car `max μ_i/μ_0 > 10⁻²` ; le terme 1PN est alors faux mais négligeable, puisque proportionnel à μ☉ |
| Masse sous 1 kg | **Refusée** (décision O-1) | `μ_i/μ_0` déborde : Soleil à GM = 10⁻³⁰⁰ m³ s⁻² donne un état non fini au premier pas (mesuré) | Borne numérique, pas physique |
| Masse d'un corps × 2 | Valide | Trajectoires différentes, orbites conservées | — |
| Soleil × 0,75 à × 2 | Valide | Orbites excentriques, `e' ≈ |μ/μ' − 1|` pour une orbite circulaire. `TOL-53` tenu à toute phase de `t_e` **sans contact massif sur les 20 ans** (D61). Dès × 1,5 la Lune quitte la Terre au premier périhélie (8 phases sur 8) ; à × 1,75 et × 2 elle **heurte la Terre** 72 à 86 j après `t_e` dans 3 des 20 phases mesurées (§ 5.5) | `dt_max` réduit selon l'excentricité de Mercure après l'événement : 32 j à × 0,75, 16 j à × 1,25, 8 j à × 1,5, 8 ou 4 j à × 1,75, 4 j à × 2, soit jusqu'à 6,7 fois plus de sous-pas (§ 6.3) ; au-delà de quelques décennies le système est chaotique (§ 9, X6) |
| Paire liée alourdie hors primaire (Lune × 10 à × 1000, Terre × 2) | Valide | La paire devient excentrique : Lune × 81, `e` ≈ 0,5 ; × 300, 0,78 ; × 1000, 0,92. `TOL-53` tenu (D61) | `dt_max` réduit par le terme des paires (§ 6.3) : 16 j à Lune × 10, 4 j à × 81, 1 ou 0,5 j à × 300, 1/8 j à × 1000, jusqu'à 200 fois plus de sous-pas. Lune × 1000 : péricentre ~15 000 km, sous la somme des rayons (rayon dérivé de la masse : ~17 400 km + 6 371 km, calcul), contact non détecté avant P6 (§ 5.4) |
| Soleil ≤ × 0,5 | Valide | Fuites : 7 corps sur 13 non liés à × 0,5, 13 sur 13 à × 0,1. Une orbite circulaire est libérée dès `μ' ≤ μ/2` (bilan d'énergie à r et v constants) | — |
| Soleil ≥ × 10 | **Hors domaine de `TOL-53`** (précision, pas modèle) | Simulé. Les planètes plongent : a' ≈ r/1,9, e' ≈ 0,9 | Écart sur les masses-tests non convergent (~20 km à + 20 ans) ; contacts avec le Soleil grossi non détectés avant P6 ; avertissement dès × 2 dépassé (D56, § 5.2) |
| Masse ≤ 10³³ kg, tout corps | Valide ou **hors domaine** selon § 5.2 | Terre à 10³³ kg : 26 000 pas par an ; Soleil à 10³³ kg : 122 000 pas par an, soit ~3 s de calcul par an simulé | Un corps non stellaire géant n'a pas de terme 1PN : le terme ne suit que le primaire |
| Masse > 10³³ kg, non finie | **Refusée** | Borne déjà en vigueur | — |

### 5.2 Validation et marquage

Refus, avant toute coupe et sans effet sur l'état :

| Demande | Refus si |
|---|---|
| Masse | Non finie, ≤ 0, > 10³³ kg (existant) ; < 1 kg (décision O-1) |
| Rayon, position, vitesse | [Bornes existantes](modele-dynamique.md#bornes-physiques-des-saisies) |
| Retrait | Dernier corps massif de la région |
| Sphères qui se recouvrent après l'événement | **Refus explicite, jusqu'au lot P6 seulement** (décision O-2) : test à `t_e` entre corps massifs, et entre corps massif et masses-tests ; hausse de rayon comprise, dérivée de la masse (EF-17). Si le test exige l'état à `t_e`, il suit la coupe : restaurer le snapshot pris juste avant et rendre le refus. À partir de P6 : impact à `t_e`, plus de refus |

Marquage « hors domaine » (D27), non bloquant. Les seuils 1 à 4 existent déjà ; le 5 ne fait que réutiliser la borne de
[etoiles.md](etoiles.md#domaines-de-validité-et-avertissements-ef-19) ; le 6 vient de D56 :

| # | Condition | Conséquence affichée |
|---|---|---|
| 1 | Étoile hors de 0,179 à 31 M☉ | EF-19 : relations stellaires extrapolées |
| 2 | `max_i μ_i / μ_0 > 10⁻²` | Termes 1PN omis non petits (règle 6 du primaire) |
| 3 | `max(μ☉/(c² r), v²/c²) > 10⁻³` | Hors domaine 1PN |
| 4 | Rayon < `2μ/c²` | Avertissement rayon existant |
| 5 | Corps non stellaire de masse > 0,179 M☉ | Rayon à densité constante sans fondement ; aucun modèle d'objet compact |
| 6 | Primaire à GM > 2 × GM☉ nominal | Précision des masses-tests non garantie : règle `dt_max` appliquée, `TOL-53` tenu jusqu'à × 2 seulement (D56, D61) |

### 5.3 Sans primaire

Les données ne sont **pas** héliocentriques : Horizons est lu en barycentrique (`CENTER = '500@0'`,
[validation.md](validation.md#extraction-horizons)), et les propagations de `testmass_start` sont finies avant `t_e`. Le
retrait du Soleil n'invalide donc aucun état stocké. Ce qui dépend du primaire :

| Dépendance | Comportement sans primaire |
|---|---|
| Terme 1PN (massifs et masses-tests) | Coupé (`solar_1pn = false`) dès que le primaire n'a plus de masse (retrait, ou GM nul dans un état modifié : primaire « absent » au sens de la règle `dt_max`). Coupure exacte : tous les termes du 1PN solaire sont proportionnels à `μ☉`, donc nuls à `μ☉ = 0` ; couper évite de lire un primaire qui n'existe plus. En E1.2, le 1PN planète–lune des sous-systèmes ([lunes-et-aplatissement.md § 3.6](lunes-et-aplatissement.md#36-1pn-de-la-planète)) **reste actif** : il ne dépend pas du Soleil |
| Coquilles et limiteur de rencontre | **À changer** : tout corps de GM > 0 devient candidat. Le code actuel désactive le limiteur (§ 8, E2) |
| Pas d'essai des masses-tests | `dt_essai` = 0,01 j (déjà en place, `DEFAULT_TRIAL_STEP_S`) |
| `dt_max` | Terme des paires liées seul (§ 6.3) : 32 j avec la Terre–Lune nominale ; aucun reflet solaire à résoudre |
| Vitesse et distance « héliocentriques » (EF-10) | **Sans objet.** `World::state_at` retombe aujourd'hui sur l'origine du repère et afficherait une fausse distance au Soleil (§ 8, E5) |
| `TOL-38`, `TOL-39`, `TOL-40`, `TOL-40b`, `TOL-48` | Sans objet après un événement massif : ces tolérances comparent à Horizons |
| Forces non gravitationnelles | **Non modélisées** : aucune force, donc rien à couper. `A1`, `A2`, `A3` et `g(r)` ne servent qu'à la borne de `TOL-39` et à la mention EF-44. La mention reste affichée. Si ces forces entrent un jour dans le modèle : `g = 0` sans primaire (pas d'insolation), et leur valeur devra suivre la luminosité, pas la masse |
| Impact avec le primaire (P6) | Inchangé pour les autres corps |
| Rendu | Noir physique, marqueurs seuls, sans lumière d'appoint (D58) |

**Masses-tests dont le primaire disparaît** : elles restent masses-tests, gardent état et vitesse, et subissent le champ
restant. Aucun rattachement à un autre corps, conformément à la règle « jamais de primaire déduit du plus massif ». Le cas
Terre retirée ne touche aucune masse-test : la Terre n'est le primaire de rien dans la dynamique.

Rétablir le Soleil relève de l'annulation (EF-15). Une seconde étoile créée plus tard (EF-21) ne devient pas primaire.

### 5.4 Ce que le modèle ignore

- La disparition est instantanée dans tout le système : aucun retard de propagation, aucune onde gravitationnelle. La
  relativité générale n'admet pas qu'une masse disparaisse ; il n'existe pas de cas réel à comparer.
- Un changement de masse n'a ni cause ni éjecta : pas de perte de masse progressive ni de vent stellaire.
- Le corps retiré ne laisse ni débris ni satellites : ceux des barycentres sont retirés avec lui.
- Le contact n'est pas détecté avant le lot P6, entre corps massifs comme avec le primaire. Conséquence mesurée (§ 5.5) :
  avant P6, à Soleil × 2, la Lune traversait la Terre sans être vue (centres à 1 500 km l'un de l'autre).

### 5.5 Soleil alourdi : perte de la Lune et contact Terre–Lune (mesure du 2026-11-11)

**Constat.** Depuis P6, `t16_c_sweep_sun_2` et `t16_c_sweep_sun_1_75` s'arrêtent sur un contact massif Terre–Lune
(corps 3 et 4). **Le contact est réel dans le modèle** : distance des centres ≤ R_T + R_L = 8 108,4 km (rayons de la
scène : 6 371,0084 + 1 737,4 km).

**Mesure.** Sonde hors dépôt (`q1lab`, scratchpad de session) sur `pandora-sim` et `pandora-world` à `adedbf4`. Scène
réelle de T16 : 14 corps Horizons, T0 = 2026-01-01 TDB, coupe à `t_e` = T0 + 137,3 j + 11 `k` j, GM du Soleil × `f`,
puis IAS15 de configuration par défaut (limiteur coupé, comme T16 c), 1PN, 20 ans. **Distance lue sans le détecteur**
(`collision.rs` non appelé) : 200 points de sortie dense par pas, section dorée autour du minimum, bissection au rayon.
Le détecteur de production (`occurrences_until`), rejoué sur la même scène, rend les mêmes instants à 10⁻⁴ s.

| `f` | `e'`, `q` de la Terre | `R_H(q)` | Phases `k` (Δ = 11 j) | Contact Terre–Lune | Lune à + 20 ans |
|---|---|---|---|---|---|
| 1,25 | 0,21 ; 0,66 au | 920 000 km | 0 à 7 | aucun (minimum 310 717 km) | liée, 8 sur 8 |
| 1,5 | 0,34 ; 0,50 au | 651 000 km | 0 à 7 | aucun (minimum 42 142 km) | non liée, 8 sur 8 |
| 1,75 | 0,44 ; 0,40 au | 496 000 km | 0 à 9 | `k` = 6 : `t_c − t_e` = 7 433 474,63 s (86,036 j) | non liée (9 phases sans contact) |
| 2 | 0,51 ; 0,33 au | 396 000 km | 0 à 9 | `k` = 0 : 6 386 351,70 s (73,916 j) ; `k` = 7 : 6 218 456,42 s (71,973 j) | non liée (8 phases sans contact) |

Témoin, Lune × 81 et Lune × 300 (Δ = 3,415 j, 8 phases, 20 ans) : aucun contact. Minima de 356 446 km pour le témoin, de
114 249 km pour × 81 et de 39 682 km pour × 300.

Le contact ne vient pas du schéma numérique : à ε = 10⁻⁹, 10⁻¹⁰ et 10⁻¹¹, les trois instants concordent à 10⁻⁶ j près.
Géométrie au contact, à × 2 : vitesse relative de 9,86 km/s, sous la vitesse de libération mutuelle (9,98 km/s), et
vitesse radiale de −8,8 km/s. C'est une chute presque radiale ; si l'on poursuit le calcul sans détection, les centres
passent à 1 500 et 1 650 km. À × 1,75, `k` = 6, le contact est rasant : vitesse radiale de −0,64 km/s, centres au plus
près à 8 073 km, soit 35 km de recouvrement.

**Attendu physiquement.** Juste après l'événement, la Terre garde sa vitesse : `t_e` devient l'aphélie d'une orbite de
`a' ≈ r/(2 − 1/f)`, de périhélie `q ≈ r/(2f − 1)`. Le périhélie survient une demi-période plus tard : 71 j à × 2 et 82 j
à × 1,75, ce qui concorde avec les instants de contact. Au périhélie, la sphère de Hill de la paire,
`R_H = q (μ_TL/(3 μ'☉))^{1/3}`, tombe à 0,97 fois la distance de la Lune à × 2 (0,78 fois à × 1,75, 0,59 fois à × 1,5,
0,41 fois à × 1,25). Le critère empirique de stabilité d'un satellite prograde,
`a_crit ≈ 0,49 R_H(a') (1 − 1,03 e' − 0,27 e_L)` (Domingos, Winter & Yokoyama 2006, MNRAS 373, 1227 ; **coefficients
NON VÉRIFIÉS dans l'article**, lus dans des articles qui le citent), donne avec `e_L` ≈ 0,055 : 438 000 km à × 1,25,
306 000 km à × 1,5, 231 000 km à × 1,75 et 182 000 km à × 2, pour une Lune à 358 000–406 000 km. La Lune reste donc liée à
× 1,25 et se perd dès × 1,5, comme mesuré. Le couple solaire au périhélie vide aussi le moment cinétique de l'orbite
lunaire, d'où la chute radiale. Qu'une fraction des satellites déstabilisés heurte leur planète au lieu de s'échapper est
l'issue attendue : 3 phases sur 20 ici. **Domaine** : les rayons sont ceux des données, sans rayon dérivé de la masse ;
la fusion qui suit le contact arrive en P6c2.
- Après un saut (EF-07), le monde repart de Horizons : les modifications et les objets ajoutés ne suivent pas, après avertissement et
  confirmation (D57, `World::jump_to`).

## 6. Masses-tests

### 6.1 Prise en compte à `t_e`

| Garantie | Mécanisme |
|---|---|
| Ancien champ jusqu'à `t_e` inclus | `hard_sync` coupe tous les sous-pas à `t_e` sur les polynômes d'avant, avec l'ancienne table |
| Nouveau champ dès `t_e` | Table remplacée **après** la coupe et **avant** le premier `push_polynomial` : `push_polynomial` calcule les coquilles avec la table courante |
| Aucun polynôme ancien lu après `t_e` | Anneau vidé par `truncate_ring_from(-inf)`, grille ré-ancrée, sorties denses abandonnées |
| Premier nœud exactement à `t_e` | `t_g = t_e`, donc temps relatif 0 |
| GM du primaire cohérent | Le 1PN et `dt_essai` lisent `gm_m3_per_s2[primary]`, même table |

Contrôle : `TOL-51`, sensible au retard. Pour `e₀ = 0,2`, retarder le changement d'**1 seconde** donne 5 à 9 × 10⁻⁶ en
`|Δr|/a'` à 100,37 P' ; pour `e₀ = 0`, 1,8 × 10⁻⁷ à 1,4 × 10⁻⁶. Le seuil est 10⁻¹⁰. **Ne jamais comparer à un nombre entier
de périodes** : à l'apoastre d'une orbite circulaire perturbée, le retard de phase et la rotation de l'orbite s'annulent
au premier ordre, car la vitesse angulaire y reste `n₀` (mesuré : 4,8 × 10⁻¹³ à 100 P', soit aucune sensibilité).

### 6.2 Cohérence et absence de rétroaction

- **Une seule source** pour GM et rayons : `S'`. La table de `TestMassConfig` et `massive_template` en sont des copies
  faites à la même étape ; contrôle après chaque événement et chaque `restore` : égalité bit à bit avec
  `massive.state()` et avec le magasin.
- **Ordre des indices** : celui de `S'.bodies`, le primaire en tête s'il existe.
- **Absence de rétroaction** : les masses-tests ne sont jamais dans `S'`, et le nouveau massif est calculé à partir du
  seul état massif. EF-03 tient donc à travers un événement : mêmes bits avec et sans masses-tests (T10). La table
  `radius_m` ne décrit que les corps massifs.
- GM d'une masse-test : hors du champ, il ne sert qu'aux impacts (lot P6). Le changer n'est pas un événement massif.
- La frontière masse-test / massif ne se franchit pas ici : une masse-test portée au-delà de 10¹⁶ kg reste acceptée, sans
  gravité, sous 10³³ kg (D55) ; le seuil d'EF-21 ne vaut qu'à la création, et cette masse ne sert qu'au bilan d'un impact.
  **Amélioration future** (D55) : promotion en corps massif à partir de 10¹⁶ kg.

### 6.3 `dt_max` après un événement

La règle générale de [masses-tests-pas-decouples.md § 2.4](masses-tests-pas-decouples.md#24-pas-maximal--imposé-par-le-forçage-de-mercure)
ne tient compte que de la période ; l'erreur dépend aussi de l'amplitude du forçage (0,29 m à Mercure nominal, 28,6 m à
× 100, 203 m à × 1000, à 32 j). La règle du 2026-11-04 (période et amplitude) avait deux défauts, mesurés le 2026-11-05 :
elle lisait la période de Mercure sans son excentricité, que l'événement change selon la phase de `t_e` (Soleil × 1,75 :
734,6 m au pire de 8 phases, contre 40 m) ; elle ignorait les paires liées sans le primaire (Lune × 81 : 32 j, 298 m).
**Règle D61**, qui la remplace (avec une étoile compagne : [§ 6.4](#64-étoile-compagne--plafond-local-des-paires-d165-2026-12-24)) :

**Révision D110 (owner, 2026-11-23), texte de l'astrophysicist.** La règle s'applique à l'**état global seul** : en E1.2, `S'`
contient les corps du global, dont le **barycentre** de chaque sous-système non dissous (GM système de DE440 `GM_B^glob` depuis le 2026-12-18, [lunes § 4.2](lunes-et-aplatissement.md#42-gm-du-barycentre-dans-le-global--gm-système-de-de440-révisé-le-2026-12-18-lot-4b) ; `μ_S` avant), et **jamais un membre** de
sous-système (planète au corps, lune). Les couples planète–lune internes en sont donc exclus par construction ; la paire
Jupiter–Io, qui imposerait 4 j (×8 sur le coût des masses-tests), n'y entre pas. Après une **dissolution** (ADR-0029 § 4), la
planète et ses lunes sont des corps du global et entrent dans la règle (4 j possible : coût accepté par D110, mesuré en B0-6).

Justification physique (**corrigée le 2026-11-24, D118**). Au-delà de `R_PB`, la masse-test ne voit que le barycentre : son champ
est lisse et les couples internes n'ont aucun effet sur le pas ; l'erreur de modèle est bornée par `TOL-72`. **En deçà de `R_PB`**,
elle voit les membres et leur quadripôle oscillant. La version du 2026-11-23 bornait l'erreur d'un pas non résolu par l'amplitude
forcée `ξ(d) = (μ_m/μ_S) a⁵/d⁴` (Io `1,3 × 10⁻⁶ m`, Callisto `2,7 × 10⁻³ m` à 1 au) et la jugeait « très en dessous de `ξ₀` » :
**c'était faux**. `ξ₀` n'est pas une borne d'erreur mais l'échelle du terme des paires, et ce terme, évalué à la distance réelle,
exige déjà 16 j pour Callisto à 1 au et 2 j pour Io à 0,65 au. Une quadrature qui ne résout pas un forçage fait une erreur d'ordre
`a_q dt` à chaque pas, sans lien avec `a_q/ω²`. Mesure du banc B0 : 351 m (Jupiter, 0,5 `R_PB`), 2 382 m (Saturne), 1 881 à 5 838 m
(Soleil × 1,5 à × 2, masses-tests qui entrent sous `R_PB`). D110 reste donc vrai **pour le `dt_max` global** (aucun membre dans
`S'`), et D118 le complète par un plafond intérieur `dt_in(d)`, appliqué par sous-pas aux seules masses-tests qui voient des
membres, plus les membres comme candidats du limiteur de rencontre (§ 2.5 de [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md#25-rencontres-proches--limiteur-de-rencontre-généralisé-obligatoire)).
Seconde passe du 2026-11-24 (décision technique de l'orchestrateur, amendement d'ADR-0029 § 5 par l'architecte) : la vue des
membres passe au barycentre seul par un **raccord C²** sur la couronne [`R_PB`, 1,25 `R_PB`], poids `w(d)` calculé à chaque nœud ;
`dt_in` s'applique jusqu'à 1,25 `R_PB` et se calcule sur la plus petite distance atteignable pendant le sous-pas candidat ; le
limiteur voit les membres de tout système retenu par ce calcul. Formule, valeurs et mesure du repliement :
[lunes-et-aplatissement.md § 5.1](lunes-et-aplatissement.md#51-r_pb).

Recalcul de `dt_max` : à chaque événement massif (inchangé) ; à un événement sur un **membre**, sur le nouvel état global (le GM,
la position et la vitesse du barycentre changent : [lunes § 6.1](lunes-et-aplatissement.md#61-événement-utilisateur-sur-un-membre-ef-16-ef-22--lot-1e-revue-du-2026-12-02)) ; à chaque **dissolution** (événement de simulation), sur l'état global qui contient alors les lunes.

**Entrées.** `S'` (positions, vitesses et GM juste après l'événement, à `t_e`, **état global seul**) et l'indice `p` du primaire, ou aucun.

**Grandeurs osculatrices d'un couple `(i, k)`**, `μ_i > 0` et `μ_k > 0`, tirées de `S'` seul :

- `r = r_k − r_i`, `v = v_k − v_i`, `μ = μ_i + μ_k`, `ε = |v|²/2 − μ/|r|` ;
- **lié** si `ε < 0` (strictement ; un `ε` NaN n'est pas lié) ;
- `a = −μ/(2ε)`, `h = r × v`, `e = √(max(0, 1 + 2ε|h|²/μ²))`, `P = 2π √(a³/μ)` ;
- facteur de péricentre `F(e) = min(1, (max(0, 1 − e)/(1 − e_M))^1,5)`.

**Terme du primaire** (si `p` existe et `μ_p > 0`). Pour chaque corps `j ≠ p` lié à `p` (couple `(p, j)`), avec
`A_j = (μ_j/μ_p) a` et seulement si `A_j > 1 km` :

$$C_j = \frac{P}{2{,}7}\ \min\big(1, (10\ \text{km}/A_j)^{1/8,5}\big)\ F(e)$$

**Terme des paires liées hors primaire.** Pour chaque couple `i < k`, `i ≠ p`, `k ≠ p`, lié. Sans primaire : tous les
couples liés.

$$\xi_{ik} = \frac{\mu_i\,\mu_k}{\mu^2}\ a\ \Big(\frac{a}{1\ \text{au}}\Big)^4, \qquad
D_{ik} = \frac{P}{2{,}7}\ F(e)\ \Big(\frac{\xi_0}{\xi_{ik}}\Big)^{1/8,5}$$

Ni plafond à 1, ni seuil de négligeabilité : un `ξ` petit donne un `D` grand, que le plafond de 32 j absorbe.

**Résultat.**

$$dt_{\max} = \Big\lfloor \min\big(32\ \text{j},\ \min_j C_j,\ \min_{i<k} D_{ik}\big) \Big\rfloor_{2^k\,\text{j}}$$

`⌊·⌋` : plus grande puissance de deux de jours inférieure ou égale, plancher `2⁻¹⁰` j (`DT_MAX_FLOOR_S`, garde-fou contre
une orbite dégénérée ; `F` = 0 à `e ≥ 1` y mène).

```text
dt_max(S', p):
  best = 32 j
  si p existe et μ_p > 0 :
    pour j ≠ p, μ_j > 0 :
      (lié, a, e, P) = osc(p, j)          ; r_j − r_p, v_j − v_p, μ = μ_p + μ_j
      si lié et A = (μ_j/μ_p)·a > 1 km :
        best = min(best, P/2,7 · min(1, pow(10 km/A, 1/8,5)) · F(e))
  pour i < k, i ≠ p, k ≠ p, μ_i > 0, μ_k > 0 :   ; sans primaire : tous les couples
    (lié, a, e, P) = osc(i, k)            ; r_k − r_i, v_k − v_i, μ = μ_i + μ_k
    si lié :
      x = a / AU_M
      ξ = (μ_i·μ_k/μ²) · a · x⁴           ; m
      best = min(best, P/2,7 · F(e) · pow(ξ₀/ξ, 1/8,5))
  rendre floor_power_of_two_days(best)    ; ≤ 32 j, ≥ 2⁻¹⁰ j
F(e) = min(1, pow(max(0, 1 − e)/(1 − 0,2056), 1,5))
pow = det_math::pow ; sqrt IEEE ; boucles en ordre croissant des indices de S'
```

| Constante | Valeur | Origine |
|---|---|---|
| Plafond | 32 j | Règle R1 ([masses-tests-pas-decouples.md § 2.4](masses-tests-pas-decouples.md#24-pas-maximal--imposé-par-le-forçage-de-mercure)) : 5,3 m à + 100 ans |
| Diviseur | 2,7 | `P/2,75` donnait 31,98 j à Mercure nominal, donc 16 j par arrondi. Mercure nominal : `C` = 32,58 j |
| Amplitude de référence, seuil | 10 km ; 1 km | Reflet solaire de Mercure, 9,6 km ; seuil de l'astrophysicist (2026-11-04) |
| Exposant d'erreur | 8,5 | Loi `~dt^8,5` mesurée en § 2.4 |
| `e_M` | 0,2056 | Excentricité de Mercure : 0,20563593 à J2000, Standish et Williams (1992), table 1 de [JPL, *Approximate Positions of the Planets*](https://ssd.jpl.nasa.gov/planets/approx_pos.html) (consulté le 2026-11-10), arrondie. Normalisation seule : `F` = 1 à Mercure nominal |
| Exposant de `F` | 1,5 | Durée du passage au péricentre : `√(r_p³/μ) = (P/2π)(1 − e)^1,5` |
| `1 au` | `AU_M` = 149 597 870 700 m | IAU 2012, résolution B2 ([constantes.md](constantes.md)) |
| `ξ₀` | 10 m | Calibré le 2026-11-10 (tableaux ci-dessous). Fenêtre admissible 3,9 à 43 m : Terre–Lune nominale à 32 j sur 16 phases, Lune × 81 à 4 j (8 j : 109 m). 10 m garde une marge ≥ 7 sur `TOL-53` ; à 43 m, Lune × 30 passerait à 16 j sur toutes les phases (15 m) |
| Plancher | 2⁻¹⁰ j | `DT_MAX_FLOOR_S`, existant |

**Forme du terme des paires.** Vu d'une masse-test lointaine, le dipôle d'une paire liée est nul autour de son
barycentre, qui se meut lentement. Le premier terme variable est le quadrupôle : accélération `~μ_red a²/d⁴` à la
pulsation `2n`, d'où un déplacement forcé `∝ μ_red a²/(n² d⁴) = (μ_i μ_k/μ²) a⁵/d⁴`. `ξ_ik` est cette grandeur à
`d` = 1 au, sans coefficient numérique (absorbé par `ξ₀`). Le facteur `F(e)` reprend la durée du péricentre, comme pour
le primaire : Lune × 81 (e ≈ 0,5) l'exige, 8 j y donnant 109 m. Le terme du primaire garde sa forme du 2026-11-04 et sa
calibration ; seul `F(e)` y entre.

**Propriétés.**

- Fonction pure de `S'` et de `p` : déterministe, recalculée à chaque événement, portée par le snapshot.
- Puissance de deux de jours, `2⁻¹⁰` à 32 j : les temps de grille restent exacts en f64. Garder `level_max` = 31 : un
  sous-pas de niveau plus court que 1 ms est sans effet, et `check_snapshot` compare ce champ.
- Plafond 32 j : `dt_max` n'augmente jamais au-delà, même après le retrait de Mercure.
- Témoin : Mercure `C` = 32,58 j (`F` = 1 tant que `e ≤ 0,2056` ; marge jusqu'à `e` = 0,2147), Terre–Lune nominale
  `D` = 35,7 à 36,3 j sur 16 phases. Résultat 32 j.
- Sans primaire : terme des paires seul. Retrait du Soleil : Terre–Lune nominale, 32 j.
- Coût : `n(n − 1)/2` couples, 91 à 14 corps, 351 à 27, une fois par événement.

**Ce que la règle ignore.**

- La distance réelle des masses-tests aux corps : la calibration vaut pour la population de mesure (ceinture, Kuiper,
  croiseuses de Mars de périhélie 1,3 à 1,6 au, donc à plus de 0,28 au de l'orbite terrestre). Une masse-test qui passe
  plus près d'une paire lourde, ou plus près du Soleil, ressent un forçage plus fort (`∝ d⁻⁴`) : **non mesuré**, hors du
  domaine de `TOL-53`, qui exclut déjà les rencontres proches. Exception en E1.2 : sous `R_PB` d'un sous-système, la distance
  réelle est prise en compte par le plafond intérieur `dt_in(d)` (D118).
- Les paires non hiérarchiques : aucun test de sphère de Hill. Un couple lié au sens de `ε` mais non isolé (cas extrêmes
  à corps géants) est compté quand même : excès de prudence, sans risque pour la précision, mais ruineux en
  calcul avec une étoile créée (D165, § 6.4).
- Au-delà de `e` ≈ 0,9, `F` est trop prudent pour une paire : Lune × 1000 (`e` = 0,92) reçoit 1/8 j alors que 1 j suffit
  (5,3 m). Coût accepté par D61.

**Mesure** (2026-11-10, sonde hors dépôt sur le code de `2aee654`, règle ci-dessus ajoutée dans la sonde). 40 masses-tests
(20 ceinture, 8 Kuiper, 12 croiseuses de Mars), massif de 14 corps, 1PN actif si le primaire existe. Pour chaque cas,
`t_e` = T0 + 137,3 j + `k` Δ, `k` = 0 à 7 : Δ = 11 j (une période de Mercure) pour les événements solaires et
planétaires, Δ = 3,415 j (un mois sidéral) pour la Terre et la Lune ; témoin balayé avec les deux. Écart max sur les
40 masses-tests à + 20 ans contre la référence `dt_max` = 1 j, ou une référence de pas au plus `dt_règle`/4 si la règle donne moins de 1 j.

| Événement | `dt_max` règle (selon la phase) | Pire écart à la règle | Règle du 2026-11-04, pire écart | Sous-pas/an/masse-test |
|---|---|---|---|---|
| Témoin (aucun), 16 phases | 32 j | 0,55 m | 0,55 m (même règle) | 14,3 |
| Retrait de Mercure | 32 j | 0,019 m | idem | 14,3 |
| Retrait de Jupiter | 32 j | 0,54 m | idem | 14,3 |
| Retrait de la Terre | 32 j | 0,54 m | idem | 14,3 |
| Retrait de la Lune | 32 j | 0,55 m | idem | 14,3 |
| Retrait du Soleil | 32 j | 0,0071 m | idem | 12,3 |
| Jupiter × 10 | 32 j | 0,60 m | idem | 14,3 |
| Soleil × 0,75 | 32 j | 0,23 m | idem | 12,0 |
| Soleil × 1,25 | 16 j | 0,69 m | idem | 26,2 |
| Soleil × 1,5 | 8 j | 0,42 m | 99,5 m (16 j à 5 phases sur 8) | 48,6 |
| Soleil × 1,75 | 8 j (3 phases), 4 j (5) | 0,41 m | 734,6 m | 53,9 ; 93,1 |
| Soleil × 2 | 4 j | 0,35 m | 44,4 m | 96,3 |
| Mercure × 100 | 16 j | 0,13 m | idem | 23,8 |
| Mercure × 1000 | 8 j | 0,0095 m | idem | 45,7 |
| Lune × 10 | 16 j | 0,11 m | 0,89 m (32 j) | 23,7 |
| Lune × 30 | 16 j (3 phases), 8 j (5) | 5,1 m | 70 m (32 j) | 23,7 ; 45,7 |
| Lune × 81 | 4 j | 0,96 m | 298 m (32 j) | 91,3 |
| Terre × 2 | 8 j | 1,3 m | — (32 j) | 45,7 |
| Lune × 300 (`e` ≈ 0,78) | 1 j (3 phases), 0,5 j (5) ; réf. 1/8 j | 1,5 m | 524 m (32 j) | 365 ; 730 |
| Lune × 1000 (`e` ≈ 0,92) | 1/8 j ; réf. 1/32 j | 0,069 m | ~90 m (32 j, une phase) | 2 922 |
| Soleil × 10 (hors domaine) | 1/4 j | 37 m (2 phases, réf. 1/16 j) | 17,9 km (8 j) | 1 520 |

Pire cas du domaine : 5,1 m (Lune × 30, 16 j), marge 7,8 sur `TOL-53` (40 m). Hors paires lourdes : 1,3 m, marge 30.

Contact non détecté dans ce tableau : à Soleil × 2 (`k` = 0 et 7) et à × 1,75 (`k` = 6), la Lune traverse la Terre
(§ 5.5). Remesure du 2026-11-11 (sonde `q1lab`, copie de `sweep_worst_m` à `adedbf4`), limitée aux phases sans contact
et complétée par `k` = 8 et 9 : × 2, pire écart de 0,354 m ; × 1,75, 0,407 m. Ce sont les mêmes pires valeurs, qui
venaient déjà de phases sans contact. À × 1,5 et × 1,25, rien ne change (0,419 m et 0,691 m, aucun contact).
Calibration de `ξ₀` (mêmes balayages, `dt` imposé) :

| Cas | 32 j | 16 j | 8 j | 4 j | 2 j | 1 j |
|---|---|---|---|---|---|---|
| Lune × 10 | 0,89 m | 0,11 m | 7,1 × 10⁻³ m | — | — | — |
| Lune × 30 | 70 m | 15 m | 0,088 m | 7,8 × 10⁻³ m | — | — |
| Lune × 81 | 298 m | 214 m | 109 m | 0,96 m | 5,5 × 10⁻³ m | — |
| Lune × 300 (réf. 1/8 j) | 524 m (réf. 1 j) | 270 m (réf. 1 j) | 128 m (réf. 1 j) | 33 m (réf. 1 j) | 11 m | 1,5 m |

`TOL-53` vaut 40 m : `TOL-35` ramené de 100 à 20 ans en supposant une croissance en t².

**Rejeu de `TOL-53` en B0 (D110, D118, CA-90 à CA-99).** Même protocole que la mesure du 2026-11-10 (40 masses-tests : 20 ceinture,
8 Kuiper, 12 croiseuses de Mars ; 8 phases `t_e = T0 + 137,3 j + k Δ` ; écart max à + 20 ans), sur la **scène E1.2** (global à
14 corps avec les barycentres de sous-systèmes, 12 lunes en sous-systèmes (D99, D112), J2 terrestre, 1PN), T0 = 2026-01-01.
**`TOL-53` mesure l'erreur de pas, sur le modèle de force du produit** : la règle et la référence intègrent exactement le même
modèle (raccord C² des membres, zonal, limiteur des membres, [lunes-et-aplatissement.md § 5.1](lunes-et-aplatissement.md#51-r_pb)) ;
seul le pas diffère. La **règle** est `dt_max` (D61 sur l'état global, D110) **plus** le plafond intérieur `dt_in` (D118, jusqu'à
1,25 `R_PB`). La **référence** plafonne chaque sous-pas à 1 j, ou au quart du plafond de la règle pour ce sous-pas (`dt_max`, ou
`dt_in` s'il est plus court) quand celui-ci est sous 1 j. L'erreur du **modèle** (barycentre seul au-delà de `R_PB`, contre les
membres toujours vus) n'est pas une erreur de pas : elle est rapportée à part, sans seuil, et publiée (**D119**, owner, 2026-11-24 ;
ADR-0029 amendement 2 ; [precision-annoncee.md § 8](precision-annoncee.md#8-lunes-et-planètes-au-corps-e12)) ; la piste (b) qui la
réduisait est mesurée et non retenue ([lunes-et-aplatissement.md § 5.3](lunes-et-aplatissement.md#53-piste-b--champ-lointain-quadripolaire-moyen-mesurée-non-retenue-d119)). Cas :

1. Les 21 cas du tableau ci-dessus (témoin, retraits, Soleil, Mercure, Lune, Terre, Jupiter × 10), `dt_max` attendu identique à
   celui d'E1.1 (le global ne contient aucun membre) ; seuil 40 m.
2. Événements sur un membre : Io × 10, Titan × 10, Charon retiré, Callisto × 0,1 : `dt_max` = 32 j attendu ; seuil 40 m.
3. Masses-tests proches d'un système : 4 masses-tests synthétiques, sans événement, une seule phase (`k` = 0). **État initial**, à
   T0 dans l'état de la scène (repère barycentrique ICRF), pour le système `S` ∈ {Jupiter, Saturne} et `f` ∈ {0,5 ; 1,5} :
   `d = f R_PB(S)` ; `ê = −r_B/|r_B|` (vers l'origine, donc vers le Soleil à mieux que 0,01 au) ;
   `t̂ = (−ê_y, ê_x, 0)/|(−ê_y, ê_x, 0)|` ; `x₀ = r_B + d ê`, `v₀ = v_B + √(μ_S/d) t̂`. Ces masses-tests ne sont pas liées à la
   planète (`d > R_H`) : celle à 0,5 `R_PB` de Jupiter passe ~8 % des 20 ans sous `R_PB` (calcul), puis s'éloigne. Seuil 40 m,
   règle contre référence. Colonnes rapportées en plus, **informatives, sans seuil** : (a) convergence de la référence (1 j contre
   0,25 j) ; (b) P-B contre « membres toujours vus » (`R_PB` infini), **les deux à `dt` imposé de 1 j** : c'est une différence de
   modèle (bornée en accélération par `TOL-72`), pas une erreur de pas. Mesurée au `dt` de la règle, elle mélange modèle et
   repliement (jouet du 2026-11-24 à 32 j : 177 m P-B, 197 m toujours vus).
4. Après dissolution de Jupiter (Callisto portée à 1,02 `v_esc`) : seuil 40 m ; coût consigné (B0-6). **`dt_max` attendu = valeur
   exacte de la règle D61 sur `S'` à chaque phase** (état global juste après la dissolution, Callisto comprise), calculée par une
   implémentation indépendante, comme en § 10.1 ; pas une constante. Le couple Jupiter–Io donne 4 j (`D` = 4,24 j), mais Callisto
   lancée à 1,02 `v_esc` part sur une orbite héliocentrique qui dépend de sa phase : non liée au Soleil si elle part dans le sens
   du mouvement de Jupiter, très excentrique sinon (`e` = 0,96 à 0,99 à 5,2 au, périhélie de quelques rayons solaires), et le terme
   du primaire (`A` ≈ 21 à 24 km > 1 km) donne alors 4 j, 1 j ou 0,5 j (calcul, angle de 240°, 255°, 270° par rapport au mouvement
   de Jupiter), jusqu'à 0,25 j mesuré au banc. C'est la règle qui fait son travail : le reflet solaire d'un corps de la masse de
   Callisto au périhélie a une échelle de temps de ~0,1 j.

Pass : tous les cas ≤ 40 m, et `dt_max` des cas 1, 2 et 4 égal aux valeurs attendues. Rapport : une ligne par cas (`dt_max`, pire
écart, sous-pas par an et par masse-test, part des sous-pas faits sous `dt_in`).

**Résultat de développement du 2026-11-24 (avant D118, mesure non officielle).** Échec : Soleil retiré 67 m, × 1,5 1 881 m,
× 1,75 5 838 m, × 2 1 591 m ; cas 3 : 351 m (Jupiter, 0,5 `R_PB`) et 2 382 m (Saturne, 0,5 `R_PB`). La même scène sans
sous-systèmes, ou avec P-B qui ne montre jamais les membres, donne 0,43 m à Soleil × 1,5 : cause isolée, repliement du forçage des
lunes sous `R_PB` (justification ci-dessus). Soleil retiré : mécanisme présumé identique (traversées de `R_PB` en ligne droite),
**à confirmer** par le même témoin.

**Après D118, avant le raccord (2026-11-24, mesure non officielle).** Rapport de physics-dev (`7795aa5`) : Soleil retiré 14,3 m,
× 1,5 37,0 m, × 1,75 149 m, × 2 66,5 m ; cas 3 : 2,7 m (Jupiter) et 3,6 m (Saturne). Sonde de l'astrophysicist sur une copie hors
dépôt de `438b2a7` (quatre calculs par phase, pire masse-test à + 20 ans, « vérité » = membres toujours vus au pas de la
référence) :

| Cas | Règle P-B contre référence P-B | Produit contre vérité | Référence P-B contre vérité (modèle seul) | Règle « toujours vus » contre vérité (pas seul) | Vérité 1 j contre 0,25 j |
|---|---|---|---|---|---|
| Témoin | 0,40 m | 27 m | 27 m | 0,08 m | 0,003 m |
| Soleil × 1,5 | 37 m | 622 m | 604 m | 0,81 m | 0,011 m |
| Soleil × 1,75 | 149 m | 515 m | 664 m | 1,73 m | 0,025 m |
| Soleil × 2 | 66,5 m | 807 m | 809 m | 1,31 m | 0,097 m |

Lecture : à modèle égal, l'erreur de pas est ≤ 1,73 m ; l'écart « règle P-B contre référence P-B » est le bruit de la bascule par
sous-pas, que le raccord supprime ; l'écart du produit à la vérité est l'erreur du modèle « barycentre seul » au-delà de `R_PB`,
dans sa borne de conception (`a_lim` = 10⁻¹³ m s⁻², soit jusqu'à ~2 × 10⁴ m en 20 ans par `½ a t²`) mais au-dessus des 40 m de
`TOL-53`. Suite : raccord C² (D118), puis D119 (erreur de modèle publiée, piste (b) non retenue).

**Résultat officiel, raccord C² (campagne B0 du 2026-11-25, commit `505303a`, machine de référence au repos,
`measurements/b0/runs/official/b0-5-tol53.md`) : PASS sur les cas 1 à 4.** Règle contre référence, pire masse-test à + 20 ans ;
dernière colonne : produit contre « membres toujours vus » au pas de la référence (information, sans seuil, D119) :

| Cas | `dt_max` de la règle (j) | Pire écart (m) | Sous-pas par an et par masse-test | Produit contre vérité (m) | Ligne du rapport |
|---|---|---|---|---|---|
| Témoin | 32 | 0,395 | 14,3 | 27,3 | 10 |
| Retraits : Mercure, Jupiter, Terre, Lune | 32 | 0,021 ; 0,542 ; 0,386 ; 0,391 | 14,3 | — | 11 à 14 |
| Retrait du Soleil | 32 | 0,140 | 12,4 à 12,6 | — | 15 |
| Jupiter × 10 | 32 | 0,602 | 14,3 | — | 16 |
| Soleil × 0,75 / × 1,25 | 32 / 16 | 0,235 / 0,678 | 12,1 à 12,2 / 26,8 à 26,9 | — | 17, 18 |
| Soleil × 1,5 | 8 | 0,637 | 49,9 à 50,6 | 367,4 | 19 |
| Soleil × 1,75 | 4 ; 8 (selon la phase) | 1,334 | 56,6 à 94,1 | 793,9 | 20 |
| Soleil × 2 | 4 | 1,727 | 97,0 à 97,4 | 806,1 | 21 |
| Mercure × 100 / × 1000 | 16 / 8 | 0,127 / 0,006 | 23,8 / 45,7 | — | 22, 23 |
| Lune × 10 / × 30 / × 81 | 16 / 8 ; 16 / 4 | 0,108 / **5,080** / 0,952 | 23,8 / 23,8 à 45,7 / 91,3 | — | 24 à 26 |
| Terre × 2 | 8 | 1,294 | 45,7 | — | 27 |
| Lune × 300 / × 1000 (référence 1/8, 1/4 j / 1/32 j) | 0,5 ; 1 / 0,125 | 0,050 / 0,068 | 365,2 à 730,5 / 2 922,0 | — | 28, 29 |
| Cas 2 : Io × 10, Titan × 10, Charon retiré, Callisto × 0,1 | 32 | 0,734 ; 0,547 ; 0,552 ; 0,546 | 14,3 à 14,4 | — | 30 à 33 |
| Cas 4 : dissolution de Jupiter, Callisto à 1,02 `v_esc` | 0,25 ; 0,5 ; 1 ; 4 (règle exacte sur `S'`, par phase) | 0,006 | 91,3 à 1 461,0 | — | 34 |
| Cas 3 : Jupiter 0,5 / 1,5 `R_PB` | 32 | 0,192 / 0,091 (référence 1 j contre 0,25 j : 0,000 / 0,001) | 18,2 | 160,8 / 42,4 | 42, 43, 47 |
| Cas 3 : Saturne 0,5 / 1,5 `R_PB` | 32 | 0,052 / 0,000 (0,000 / 0,000) | 18,2 | 198,1 / 104,5 | 44, 45, 47 |

`dt_max` égal à la valeur attendue dans tous les cas (colonne « attendu » du rapport). Pire écart 5,080 m (Lune × 30) contre
40 m : marge 7,9. Avant le raccord, Soleil × 1,5 / × 1,75 / × 2 et retrait du Soleil donnaient 37,0 / 149 / 66,5 / 14,3 m ; le
raccord les ramène à 0,637 / 1,334 / 1,727 / 0,140 m. Soleil × 10 (hors domaine) n'est pas rejoué (l. 36 du rapport).

### 6.4 Étoile compagne : plafond local des paires (D165, 2026-12-24)

**Règle en cinq lignes.** Un corps du global autre que le primaire, de `μ ≥ 0,08 (GM)☉ᴺ`, est une **étoile compagne**. Sans
compagne, le § 6.3 s'applique tel quel, au bit près. Avec une compagne : (1) `dt_max` = règle D61 avec `F(e) = 1` partout ;
(2) `dt_max ≤ 4 j` si le périhélie d'une compagne est à 5,5 au ou moins (réglage de coût) ; (3) chaque sous-pas de masse-test
respecte en plus un **plafond local** : le terme D61 évalué à la **séparation courante** de chaque couple massif, minimum sur
la durée du sous-pas. Aucun seuil d'excentricité.

#### Pourquoi

`F(e)` donne à **tous** les pas de 20 ans la durée du péricentre `√(q³/μ)`. Pour Mercure, le péricentre revient tous les 88 j et
le facteur vaut 1 : sans conséquence. Pour un couple formé avec une étoile créée, trois faits physiques le rendent absurde.

- **Le couple n'existe souvent pas.** `ε < 0` à `t_e` ne dit pas qu'il est isolé : le Soleil domine. Terre et étoile à 5 au :
  `a` = 10,4 au, `e` = 0,987, plus grand que leur distance au Soleil. Ces éléments ne décrivent aucun mouvement à venir.
- **Le péricentre calculé est parfois sous la surface.** Planète (2,5 au ; 0,4) et étoile à 2 au : `a` = 0,250 au,
  `e` = 0,99943, `q` = 2,1 × 10⁷ m, 33 fois moins que le rayon de l'étoile. La planète tombe dessus à + 0,064 an
  (`P/2` = 0,0625 an) : il n'y a pas de péricentre à résoudre, et la règle est réévaluée à la fusion.
- **Au péricentre, le couple agit le moins.** Vu de loin, le dipôle autour du barycentre est nul et le premier terme variable est
  le quadripôle `μ_red ρ²/d⁴` (§ 6.3), minimal quand la séparation `ρ` l'est. Seule son échelle de temps est courte, et
  seulement pendant le passage.

**Quand ce pas est nécessaire.** Un passage serré d'une planète **massive** près de l'étoile (ou du Soleil) change en quelques
heures la direction du mouvement de la planète. Un sous-pas de 4 à 32 j qui l'enjambe intègre un forçage faux, et PRS23 ne le voit
pas (repliement, comme en D118). Mesuré : jusqu'à 660 m à 4 j et 180 km à 32 j sur des orbites **régulières**, étoile à 10 au
(planète géante déviée ou capturée). Ignorer les paires très excentriques est donc faux ; le pas court est dû au moment du passage,
pas avant ni après. D61 a aussi le défaut inverse : fixé à `t_e`, il ne voit pas une planète envoyée vers l'étoile un an plus tard.

#### Formules

Compagne : `C(S', p)` vrai s'il existe `j ≠ p` avec `μ_j ≥ μ_*`. Sans primaire : dès qu'une étoile est présente. Couples, `μ`, `a`,
`P`, seuil de 1 km, `ξ₀` : § 6.3.

$$dt_{\max}^{*} = \Big\lfloor \min\big(32\ \text{j},\ \min_j C_j\big|_{F=1},\ \min_{i<k} D_{ik}\big|_{F=1},\ \underbrace{4\ \text{j}}_{\text{si } q_* \le 5{,}5\ \text{au}}\big)\Big\rfloor_{2^k\,\text{j}}$$

Plafond local d'un état massif, `ρ = |r_k − r_i|`, sur **tous** les couples de GM > 0, liés ou non :

$$c_{ik}(\rho) = \frac{2\pi}{2{,}7}\sqrt{\frac{\rho^3}{\mu_i+\mu_k}}\times
\begin{cases}
\dfrac{\min\big(1, (10\ \text{km}/A)^{1/8,5}\big)}{(1-e_M)^{1,5}},\ A = \dfrac{\mu_j}{\mu_p}\rho > 1\ \text{km} & \text{couple }(p, j)\\[2ex]
(\xi_0/\xi)^{1/8,5},\ \ \xi = \dfrac{\mu_i\mu_k}{\mu^2}\,\rho\,\Big(\dfrac{\rho}{1\ \text{au}}\Big)^4 & \text{sinon}
\end{cases}$$

C'est le terme D61 d'une orbite **circulaire** de rayon `ρ`. Pour une orbite circulaire réelle hors primaire, `c = D61`. Pour les
couples du primaire, la normalisation `e_M` est celle de `F` : `c = D61/(1 − e_M)^{1,5}`, soit **1,412 fois** le terme D61 en circulaire (V1, V2),
et au péricentre `c` retrouve `P/2,7 F(e)` (Mercure nominal : 32,6 j, inactif). Dans les deux cas `c ≥ D61` : sur une orbite circulaire, le
plafond local ne descend jamais sous `dt_max`. **Sans primaire** : tous les couples prennent la seconde ligne et le plafond de 4 j ne
s'applique jamais, car il n'y a pas de périhélie `q_*` (V9).

```text
à chaque polynôme massif ajouté à l'anneau, si C :  cap[k] = min_{i<l} c_il(positions au DÉBUT du polynôme k)   ; sinon +inf
niveau d'un sous-pas partant de t (après PRS23, limiteurs, dt_in) :
  tant que dt_l > min{ cap[k] : polynôme k touche la cellule de grille de niveau l qui contient t } et l < l_table : l = l + 1
(les polynômes finis avant le début du tronçon, ou commencés à sa fin ou après, sont ignorés)
l_table = 14 : pas local minimal dt_max/2^14, soit 169 s à 32 j ; PRS23 et le limiteur de rencontre peuvent descendre plus bas.
```

Le minimum est pris sur **toute la cellule** du sous-pas, avec la trajectoire massive déjà calculée (l'anneau couvre toujours le
bloc) : un péricentre ne peut pas être enjambé, même s'il n'est pas prévisible à `t`. Il ne dépend que de (`t`, niveau) : une
table par bloc, partagée par toutes les masses-tests, qui ne coûte qu'à la construction. Près d'un passage, le nombre de
sous-pas croît comme le logarithme de la durée enjambée (quelques dizaines par passage, estimation), au lieu d'un pas court pendant 20 ans.

| Constante | Valeur | Origine |
|---|---|---|
| `μ_*` | 0,08 `(GM)☉ᴺ` | Seuil de sélection, pas une grandeur physique du modèle : ordre de la masse minimale de fusion de l'hydrogène ([etoiles.md](etoiles.md), **NON VÉRIFIÉ**), 84 fois Jupiter. Même valeur que TX-09 |
| `q_*` ; plafond | 5,5 au ; 4 j | **Réglage de coût, pas de précision** : bord externe des masses-tests denses (ceinture, Hilda, troyens). Chaque impact rejoue un bloc de `dt_max`. Mesuré à 2 au sur 128 j : 32 j 0,015 an/s ; 8 j 0,030 ; 4 j 0,037 à 0,042 ; 2 j 0,032 à 0,048. À 5 au, un an : 32 j 0,083 ; 4 j 0,144 |
| `ξ₀`, 2,7, 8,5, 10 km, 1 km, `e_M` | § 6.3 | Inchangées, non recalées |

**Évaluation.** `dt_max` : aux mêmes instants que D61 (événement massif, fusion, dissolution, retrait), sur `S'` seul. Le plafond
local : à chaque polynôme. Conséquences : **choc**, la fusion crée un nouvel `S'` et tout repart ; **éjection**, `ρ` croît et le
plafond s'efface de lui-même, sans événement ; **capture**, il agit dès le premier passage, sans événement ; **compagne retirée ou
passée sous `μ_*`**, retour à D61 au même événement. Un corps ordinaire porté à `μ_*` ou plus par EF-16 devient une compagne.

**Déterminisme.** Fonction pure de `S'`, de l'anneau, de `t` et de la fin du tronçon : ni fil, ni fragment, ni cadence, ni
historique. Rien de plus dans un snapshot. `dt_max` reste une puissance de deux de jours (`is_test_mass_dt_max_s` inchangée).
Les polynômes hors du tronçon sont ignorés : le résultat ne dépend pas de ce que l'anneau contient de plus.

#### Scènes sans compagne et scènes d'E2.1

Le critère n'est pas une excentricité mais la présence d'une compagne. E1.2 : aucune, la plus grande masse hors Soleil est Jupiter,
84 fois sous `μ_*` ; le chemin de D61 est pris. Paires liées, état du produit au 1980-01-01 et deux ans après :

| Scène | Paires liées | `e` max (toutes) | Paires qui fixent le pas (`e` ; `D`) | `dt_max` D61 et D165 |
|---|---|---|---|---|
| E1.2 | 11 | 0,259 (Soleil–Pluton) | Mercure (0,2056 ; 32,58 j), Terre–Lune (0,038 à 0,051 ; 35,9 à 36,2 j) | 32 j |
| E2.1 référence | 21 | 0,259 | A–planète 1 (< 2 × 10⁻⁵ ; 16,64 j), A–planète 2 (< 6 × 10⁻⁵ ; 27,71 j) | 16 j |
| E2.1 serrée | 22 | 0,259 | A–planète serrée (< 10⁻⁵ ; 2,498 j), A–planète 1 (16,64 j) | 2 j |

En référence et en serrée, A est une compagne : la règle nouvelle est active et ne change rien, car `F` = 1 pour toutes les paires
qui comptent et le plafond local (≥ 16,64 et 2,498 j) reste au-dessus de `dt_max`. Marge : 3,9 % sur le plafond, soit `e` ≈ 0,04 pour
la planète 1. **Preuve** : 10⁴ masses-tests, 2 ans, positions et vitesses de tous les objets, D61 contre D165 : mêmes bits dans les
trois scènes.

#### Mesure de mise au point (étoile de 1 M☉ ; critère d'alors, version 1)

Sonde hors dépôt sur le noyau de `3fca55b` (2026-12-24) : scène d'E1.1 à 14 corps au 2026-01-01, étoile de 1 M☉ circulaire dans
l'écliptique, 8 phases (anomalie moyenne `k` × 45°), avec et sans planète (1 M⊕, 2,5 au, `e` = 0,4). Les 40 masses-tests du
§ 6.3, + 19,9 ans. Référence : `dt_max` = 1/16 j ; la colonne « bruit » compare 1/8 j à cette référence. Un contact massif fusionne les corps
(masse et quantité de mouvement conservées) et la règle est réévaluée, comme dans le produit : **aucune** des 16 phases à 2 au
n'est sans contact sur 20 ans (Vénus, la Terre, Mars ou Jupiter tombent sur l'étoile), la règle « phase remplacée » du § 10.1 est inapplicable.

**40 m à 20 ans n'est pas tenable à 2 et 5 au** : deux pas fins diffèrent eux-mêmes de plus de 40 m pour 21 % (2 au) et 7 % (5 au) des masses-tests.
Le système est chaotique : un déplacement initial de 1 m devient 10² à 10⁸ m. La version 1 de `TOL-53b` demandait que l'erreur de pas ne dépasse pas
ce que produirait un déplacement initial de 40 m, compte tenu de l'amplification `Λ` propre à chaque masse-test. Il redonne `TOL-53` quand `Λ` = 1.

Pire masse-test à + 19,9 ans, m. « Normalisé » : `|Δr|/max(1, Λ/Λ⁰)`, hors rencontre (domaine de la version 1), pire des cas avec et sans planète.

| Étoile | Règle D165, normalisé | Bruit, normalisé | 4 j imposés sans plafond local | 32 j imposés sans plafond local | D165 : masses-tests à ≤ 40 m bruts (bruit) | Médiane brute D165 |
|---|---|---|---|---|---|---|
| 2 au | **5,7** | 4,1 | 260 | 3,1 × 10³ | 75 % (79 %) | 0,03 m |
| 5 au | **15** | 49 | 890 | 1,5 × 10⁵ | 91 % (93 %) | 0,06 m |
| 10 au | **0,49** | 0,13 | 660 | 1,5 × 10⁵ | 100 % (100 %), pire 1,8 m hors rencontre | 0,03 m |
| 30 au | **0,64** | 0,003 | 0,008 | 0,65 | 100 % (100 %), pire 0,65 m hors rencontre | 0,01 m |
| Témoin sans étoile | 0,60 | 0,0007 | 0,005 | 0,60 | 100 % (100 %) | 0,01 m |

Masses-tests en rencontre comprises (2 520 vivantes sur 2 560), l'écart normalisé dépasse 40 m pour deux d'entre elles (84 et 44 m, étoile à 5 au), contre
cinq entre les deux références. Pour 1 M☉, `TOL-53` est tenue telle quelle à 10 et 30 au, pas à 2 et 5 au. Le domaine et la
normalisation ont été choisis après avoir vu que les références divergeaient, et mesurés sur les phases de la mise au point seulement.

**Ces 15 m à 5 au étaient faux comme pire cas** : le test du dépôt trouve **70,4 m** (5 au, 1 M☉, sans planète, `k` = 6), au-dessus des 40 m, là où
deux références diffèrent déjà de 42 m. La version 1 est remplacée ; la règle de pas ne change pas.

Sous-pas par an et par masse-test, D165 : 104 (2 au), 99 (5 au), 16 (10 au), 14,5 (30 au) ; 14,2 sans étoile. À 32 j avec le plafond local, sans le
réglage de 4 j : 30 à 58 à 2 au, même précision ; les 4 j n'ont donc qu'un rôle de coût.

Débit mesuré, monde du produit sans rendu, 10⁴ masses-tests, 12 fils (indicatif, un autre calcul pouvait tourner), an/s :

| Étoile | D61, 8 à 128 j | D165, première année | D165, années 2 à 5 |
|---|---|---|---|
| 2 au | 0,041 | 0,049 (290 impacts) | 0,13 à 0,30 |
| 2 au et planète | 0,00035 | 0,047 | non mesuré |
| 5 au | 0,99 (128 j, avant les impacts) | 0,147 ; avec planète 0,169 (81 impacts) | 0,24 à 0,34 |
| 10 au | 0,0030 | 0,82 ; avec planète 0,73 | 1,3 à 2,1 |
| 30 au | 0,00074 | 1,09 ; avec planète 1,02 | non mesuré |

Couples réellement hiérarchiques et étoiles excentriques (2 phases, mêmes réglages) : binaire 0,5 + 0,5 M☉ à 10 au (`a` = 0,3 au, `e` = 0 et
0,5 ; 0,5 au, `e` = 0,9), à 5 au (0,2 au, 0,5) ; planète de masse jovienne autour d'une étoile à 10 au (1 au, 0,9) et 5 au (0,5 au, 0,8) ;
étoile à 5 au (`e` = 0,6) et 10 au (0,9), avec `q_*` = 3,3 au : pire écart normalisé 2,0 m hors rencontre, 19 m avec.

#### Critère `TOL-53b`, version 2 (fixé le 2026-12-24, **avant** la validation qui suit)

La version 1 (`e_i ≤ 40 m × λ_i`) n'a pas tenu à 5 au (historique plus bas). Elle attribue à la règle tout l'écart à **une** référence, alors
que cette référence a son propre flou : dans un système chaotique, deux calculs fins divergent. `λ_i` seul ne le mesure pas, car il part
d'un déplacement **initial** : une erreur née plus tard, juste avant un passage serré, est amplifiée autrement.

Trois références sur la même trajectoire massive : `dt_max` = 1/8, 1/16 et 1/32 j. Pour chaque masse-test `i` :

- `e_i` : écart final de la règle à la référence 1/16 j ;
- `λ_i = max(1, Λ_i/Λ_i⁰)` : amplification d'un déplacement initial de 1 m, rapportée à la scène sans étoile (inchangé) ;
- `N_i` : **plancher de prévisibilité**, plus grand des trois écarts deux à deux entre références.

**(A) Par masse-test**, sans exception dans le domaine : `e_i ≤ max(40 m × λ_i, 10 N_i)`.
**(B) Ensemble**, tous cas réunis : `n_e ≤ n_N + 3 √(n_N + 1)`, `n_e` = nombre de masses-tests où `e_i > 40 m × λ_i`, `n_N` = nombre où `N_i > 40 m × λ_i`.

Pourquoi. (A) dit : la règle vaut `TOL-53`, sauf là où aucun calcul ne le vaut. Le facteur 10 vient de la statistique du plancher, pas des
mesures : `N_i` est une réalisation d'une grandeur aléatoire, surtout à une dimension (le long de l'orbite). Avec une seule paire de
références, le rapport de deux écarts gaussiens dépasse 10 dans 6 % des cas ; avec trois références, la probabilité tombe en `1/K²`, sous 1 %. (B) empêche
de cacher une dégradation derrière (A) : la règle ne doit pas rendre imprévisibles plus de masses-tests que les références
elles-mêmes, à trois écarts-types de Poisson près.

**Domaine** : compagne de 0,5 à 20 M☉ à 2 au ou plus ; + 20 ans ; masse-test vivante dans tous les calculs, jamais (lecture journalière des **trois
références**, pas de la règle) à moins de `0,3 au × (M/M☉)^{1/3}` de l'étoile (même temps dynamique `√(r³/μ)` pour toute masse), 0,1 au du Soleil, ou 3 rayons de Hill d'une planète.

**Plan de validation**, 72 cas annoncés d'avance, phases jamais vues (11,25° + 90° `j`, `j` = 0 à 3 ; les demi-phases de 22,5° avaient servi à la mise au
point) : {2, 5, 10, 30 au} × {0,5 ; 1 ; 3 ; 20 M☉} sans planète (64), plus 1 M☉ à 2 et 5 au avec la planète (8). La règle **sans plafond local** passe par le même
critère : elle doit échouer, sinon le critère ne détecte rien.

**Ce qui était connu en fixant la version 2** : les nombres du relecteur (70 m à 5 au ; 800 à 920 m à 10 au pour 3 et 20 M☉, avec un bruit égal), donc
le besoin d'un plancher et d'un domaine qui suive la masse. Aucun des 72 cas n'avait été calculé. Rien n'a été modifié depuis.

**Résultat** (72 cas, 2 880 masses-tests : 38 mortes, 135 en rencontre, 2 707 jugées). **(A) : aucune violation. (B) : `n_e` = 10, `n_N` = 10**, borne 19,9.
`e/λ`, `N/λ` : pires valeurs, m. « Brut » : masses-tests à plus de 40 m bruts pour la règle (entre références). « Sans plafond » : violations de (A) sans plafond local.

| Étoile | M☉ | Jugées | `e/λ` | `N/λ` | `n_e` / `n_N` | Brut | Sans plafond |
|---|---|---|---|---|---|---|---|
| 2 au | 0,5 | 151 | 134 | 182 | 1 / 1 | 32 (22) | 19 |
| 2 au | 1 | 139 | 21,6 | 50,7 | 0 / 1 | 30 (28) | 15 |
| 2 au, planète | 1 | 141 | 70,3 | 92 | 2 / 1 | 32 (28) | 15 |
| 2 au | 3 | 138 | 13,1 | 38,3 | 0 / 0 | 38 (34) | 7 |
| 2 au | 20 | 135 | 85,3 | 280 | 2 / 2 | 36 (35) | 4 |
| 5 au | 0,5 | 158 | 141 | 313 | 3 / 2 | 5 (6) | 15 |
| 5 au | 1 | 151 | 27,1 | 25,6 | 0 / 0 | 12 (15) | 6 |
| 5 au, planète | 1 | 150 | 23,5 | 21,9 | 0 / 0 | 9 (12) | 7 |
| 5 au | 3 | 146 | 13,4 | 153 | 0 / 1 | 12 (12) | 0 |
| 5 au | 20 | 145 | 151 | 106 | 1 / 1 | 27 (24) | 0 |
| 10 au | 0,5 | 160 | 0,39 | 0,009 | 0 / 0 | 0 (0) | 88 |
| 10 au | 1 | 160 | 0,92 | 2,5 | 0 / 0 | 0 (0) | 79 |
| 10 au | 3 | 143 | 16,2 | 18,1 | 0 / 0 | 1 (1) | 69 |
| 10 au | 20 | 150 | 87,9 | 47,1 | 1 / 1 | 11 (8) | 59 |
| 30 au | 0,5 | 160 | 0,62 | 0,002 | 0 / 0 | 0 (0) | 0 |
| 30 au | 1 | 160 | 0,64 | 0,002 | 0 / 0 | 0 (0) | 0 |
| 30 au | 3 | 160 | 0,73 | 1,3 | 0 / 0 | 0 (0) | 33 |
| 30 au | 20 | 160 | 1,02 | 1,3 | 0 / 0 | 1 (1) | 0 |

Lecture. La règle ne fait pas moins bien que les références : même nombre de dépassements. Le facteur 10 n'est pas ce qui la sauve : avec un facteur 5 il y aurait une
violation, avec 3 deux, avec 2 trois. Le cas le moins bon (10 au, 20 M☉, 11,25°) vaut 5,4 fois son plancher. **`TOL-53` brute (40 m)**
n'est tenue qu'à 10 au jusqu'à 1 M☉ et à 30 au jusqu'à 3 M☉ ; ailleurs, les références elles-mêmes ne la tiennent pas. Sans plafond local, 416 violations,
jusqu'à 350 km : le critère détecte le défaut, sauf à 5 au pour 3 et 20 M☉ et à 30 au hors 3 M☉, où aucun passage serré n'a lieu.

#### Ce que la règle ignore

- La distance réelle des masses-tests aux couples : `ξ` est pris à 1 au, comme en D61. Une masse-test à moins de ~0,3 au d'un couple serré
  est en rencontre et sort du domaine. À l'inverse, celles de Kuiper paient un pas dont elles n'ont pas besoin (négligeable en coût).
- L'interaction avec le raccord `R_PB` et avec un système dissous près de l'étoile n'est **pas mesurée** : la sonde n'a ni lunes ni zonal.
  Les deux plafonds se combinent par un minimum, donc aucun pas n'est allongé par rapport à D118.
- L'exposant 8,5 suppose un pas qui résout le forçage. Le réglage n'est validé que par les mesures ci-dessus : 0,5 à 20 M☉, 2 à 30 au,
  étoile circulaire dans l'écliptique (2 phases seulement pour les étoiles excentriques et les binaires, à la version 1 du critère). Entre 0,08 et 0,5 M☉, et sous 2 au : non mesuré.

## 7. Prédicteurs IAS15

**Résultat inattendu de la mesure : le prédicteur ne joue pas sur la précision.** Il ne fournit que le point de départ du
correcteur, qui itère jusqu'à convergence. Avec un GM changé sans aucune réinitialisation, l'écart à la conique reste au
niveau du bruit :

| Masse-test, conique, 100 P', 12 cas (`f` de 1 + 10⁻⁷ à 10, `e₀` = 0 et 0,2) | Pire `|Δr|/a'` | Rejets sur 3 P' | Itérations par pas |
|---|---|---|---|
| Sans réinitialisation | 1,9 × 10⁻¹² | 0 | 2,7 à 3,2 |
| `reset_predictors` (`dt` suggéré conservé) | 1,9 × 10⁻¹² | 0 | 2,7 à 3,2 |
| Particule neuve (`dt_essai` recalculé) | 1,8 × 10⁻¹² | 0 | 2,6 à 3,2 |

Massif, 14 corps, Jupiter × 2, écart à une référence ε = 10⁻¹¹ : réinitialisé 5,7 × 10⁻³ m à + 1 an, 0,028 m à + 10 ans ;
non réinitialisé 8,9 × 10⁻³ m et 0,23 m. Un seul cas, de l'ordre d'un tirage d'arrondi.

Elle reste exigée, pour d'autres raisons que la précision :

| Cas | `reset_predictors` | Raison |
|---|---|---|
| GM, côté massif | **Obligatoire** | `reset` est le seul moyen d'écrire GM dans l'intégrateur |
| Retrait, côté massif | **Obligatoire** | Le nombre de corps change |
| Position ou vitesse, côté massif | **Obligatoire** | `reset` est le seul moyen d'écrire l'état ; sans lui, le polynôme précédent décrit un autre état |
| Toute modification du champ, côté masses-tests | **Particule neuve obligatoire** (plus fort que `reset_predictors`) | EF-20 : le `dt` suggéré conservé dépend du passé. La particule neuve rend l'état fonction de `(x, v, champ)` seul, d'où l'égalité bit à bit avec une simulation lancée à `t_e` |
| Rayon seul | **Facultatif** | La force ne change pas. Retenu quand même, chemin unique (§ 2) |

**Pas d'essai** : `Ias15::reset` repart de `dt_init` = 0,01 j, ce que requiert aussi EF-20. La phrase « conserver le `dt`
courant comme essai » de la règle 3 de [modele-dynamique.md](modele-dynamique.md#application-des-événements) est remplacée
en conséquence. Coût : quelques pas massifs, 1 à 2 sous-pas supplémentaires par masse-test en moyenne.

**Perte de précision à la coupe.** Coupe et reconstruction **sans aucun changement physique** contre exécution continue,
scène 14 corps + 40 masses-tests, 1PN, 5 valeurs de `t_e`, pire écart :

| Horizon | Massifs | Masses-tests | Perturbation de contrôle : 1 ulp sur x de la Lune | `TOL-50` |
|---|---|---|---|---|
| + 1 an | 1,5 × 10⁻³ m | 0,010 m | — | 0,1 m |
| + 10 ans | 0,22 m (Lune) | 0,50 m | 0,30 m (Lune) | 5 m |
| + 100 ans | 10,9 m (Lune) | 5,1 m | 3,7 m (Lune) | 100 m |

Cause : `reset` et `ParticleState::new` perdent les résidus de sommation compensée, soit ≤ ½ ulp sur x et v, et le pas
coupé redémarre la suite des pas. L'effet a l'ordre de grandeur **d'une erreur d'un ulp sur un seul corps**, et il est
négligeable devant toute tolérance (`TOL-04` : 5 000 km à + 100 ans). La croissance est quadratique en temps (phase).
La coupe seule ne dégrade pas la précision de façon mesurable.

## 8. Écarts du code actuel à corriger

Commit `f98a7a7`.

| # | Lieu | Constat | Conséquence | Correctif |
|---|---|---|---|---|
| E1 | `crates/world/src/region/nbody.rs:350`, `crates/sim/src/ias15.rs:374` | Si le massif n'a pas dépassé `t_e`, `hard_sync` avance par `step_toward(t_e)`, qui **coupe en deux** dès que `2 dt > reste` ; s'il l'a dépassé, il repart du pas naturel qui contient `t_e`. Deux suites de pas différentes selon l'avance de production | Bits dépendants de la cadence (ENF-08, EF-03) dès que le premier chemin est pris et que l'avant-dernier pas naturel laisse un reste dans `(dt, 2 dt)` | Toujours `advance_to(t_e)` d'abord (§ 2, étape 1), ou produire des pas naturels au-delà de `t_e` dans `hard_sync` avant de reprendre. Test T11 |
| E2 | `crates/sim/src/testmass/particle.rs:303`, `crates/sim/src/testmass/encounter.rs` (`body_shells`) | Sans primaire, le limiteur rend l'infini | Limiteur obligatoire (§ 2.5) inactif après retrait du Soleil. Mesuré sur 2 ans, masses-tests hors rencontre visée : 14 m contre 2,4 × 10⁻⁴ m, à `dt_max` = 32 j | Sans primaire, tout corps de GM > 0 est candidat. Coût mesuré : 26,6 contre 26,1 sous-pas par an et par masse-test. La marge de coquille n'a plus de sens |
| E3 | `crates/world/src/region/nbody.rs:535`, `crates/sim/src/testmass/propagator.rs:827` | `restore` remet le massif mais ni `forces`, ni `massive_template`, ni table GM et rayons, ni `primary`, ni `solar_1pn`, ni la taille de l'anneau et des tampons | Annuler (EF-15) un retrait ou un GM : masses-tests sur le mauvais champ, corps et indices incohérents | Le snapshot porte le champ complet : GM, rayons, primaire, `ForceModel`. `restore` reconstruit l'anneau et les tampons à la bonne taille. Champs obligatoires, jamais de défaut |
| E4 | `crates/world/src/region/nbody.rs:551` | `hash_into` ne hache ni GM ni rayons, alors que [validation.md](validation.md#déterminisme-enf-08) les exige. Le magasin les couvre seulement au niveau de `state_hash` | Une table de propagateur désynchronisée du magasin passe inaperçue | Ajouter GM, rayons, primaire, `solar_1pn`, `dt_max` au hachage de la région |
| E5 | `crates/world/src/world.rs:501`, `crates/model/src/state_vector.rs:19` | Sans primaire, référence = origine du repère ; `distance_to_sun_m` reste un `f64` fini | Fausse distance au Soleil affichée (EF-10) | `Option` ou état « sans objet » pour le panneau |
| E6 | [masses-tests-pas-decouples.md § 2.4](masses-tests-pas-decouples.md#24-pas-maximal--imposé-par-le-forçage-de-mercure) | `P/2,75` donne 31,98 j | La règle générale donnerait 16 j au nominal | Corrigé dans ce lot documentaire (§ 6.3) |

## 9. Expériences (2026-11-04)

Sonde hors dépôt sur un export de `f98a7a7`, hors arbre de travail, `--release`, avec trois crochets de mesure dans la copie :
écriture de GM sans réinitialisation, particule neuve, limiteur sans primaire. Scène : 14 corps Horizons, T0 = 2026-01-01
00:00 TDB, ε = 10⁻⁹. Découpage de référence : `t_e` = T0 + 137,3 j.

| Exp. | Objet | Résultat |
|---|---|---|
| X1 | Coupe neutre, 5 `t_e` (+ 3,21, 33, 137,3, 512,77, 1001,9 j) | § 7 |
| X2 | Bilans et dérives, 1PN coupé, 100 ans | § 4.2 |
| X3 | Coniques après changement de GM : `f` = 0,75, 1,5, 2, 10, `e₀` = 0 et 0,2, Soleil seul + masse-test, ou Soleil + corps de GM 10⁻³ μ☉ | Masse-test : ≤ 2,8 × 10⁻¹² à 100,37 P', ≤ 9,2 × 10⁻¹¹ à 1000,37 P'. Massif : ≤ 4,3 × 10⁻¹² et ≤ 6,6 × 10⁻¹⁰ |
| X4 | Mouvement rectiligne après retrait du seul corps attracteur, corps seul | 1,5 × 10⁻⁵ m à + 1 an ; 7,9 × 10⁻³ m à + 100 ans, |r| = 9,5 × 10¹³ m ; 108 pas (plafond `dt_max` massif) |
| X5 | Convergence en `dt_max` | § 6.3 |
| X6 | **REBOUND 5.2.2**, IAS15 par défaut, G = 1, masses = GM, état de départ à `t_e` identique, 1PN coupé | Tableau ci-dessous |
| X7 | Masses extrêmes, 1PN actif, 15 s de calcul au plus | § 5.1 |

| Cas REBOUND contre Pandora, pire corps | + 1 an | + 10 ans | + 20 ans | + 50 ans | + 100 ans | `TOL-20` |
|---|---|---|---|---|---|---|
| Retrait de Jupiter | 6,3 × 10⁻³ m | 0,19 m | 0,12 m | 0,72 m | 2,2 à 4,5 m | PASS |
| Retrait du Soleil | 1,8 × 10⁻³ m | 2,1 m | 14 m | 107 m | 187 à 305 m | PASS |
| Jupiter × 2 | 6,0 × 10⁻³ m | 0,26 m | 0,64 m | 3,0 m | 7,2 à 10 m | PASS |
| Soleil × 1,5 | 2,7 × 10⁻³ m | 144 m | 132 m | 7,5 × 10⁴ km | 1,9 × 10⁸ km | + 1 an seulement |

Les fourchettes à + 100 ans viennent de deux lancements REBOUND avec des points d'arrêt différents. À Soleil × 1,5, le pire
corps est la Lune : orbites croisées, régime chaotique. Au-delà de ~20 ans, deux intégrateurs corrects divergent ; ce
n'est pas une erreur. `TOL-20` ne s'y applique qu'à + 1 an.

**NON VÉRIFIÉ** : réglage explicite d'ε dans REBOUND 5.2.2 (l'API de cette version n'a pas été retrouvée) ; la valeur par
défaut ε = 10⁻⁹ et le critère de pas PRS23 sont supposés.

## 10. Tests d'acceptation

Tolérances : [tolerances.md](tolerances.md), statut P. Sauf mention, scène réelle 14 corps + 18 masses-tests de
l'échantillon, `t_e` non aligné sur un pas ni un bloc, 1PN actif si le primaire existe.

| # | Exigence | Protocole | Critère |
|---|---|---|---|
| T1 | CA-42, EF-20 | Retraits de Jupiter, Terre, Lune, Soleil. Comparer à `NBodyRegion::new` construite à `t_e` depuis l'état à `t_e` sans le corps, à + 1 an, massifs et masses-tests. Refaire avec 1 et 4 fragments | **Égalité bit à bit** |
| T2 | CA-42 | Après retrait : absent de `publish`, `state_of` rend `None`, plus sélectionnable | Exact |
| T3 | EF-14 | Tronçon `[T0, t_e]` avec et sans événement ; `S.t_tdb_s == t_e` ; états des corps restants égaux avant et après application | Égalité bit à bit |
| T4 | ENF-07 | Les 7 événements du tableau du § 4.2 : bilan à `t_e` | `TOL-49` |
| T5 | ENF-07 | Mêmes cas, 1PN coupé, 100 ans, tous les 0,1 an : `E'`, `L'`, `P'`, barycentre | `TOL-10` à `TOL-13` |
| T6 | EF-14 | Conique : `f` et `e₀` de X3, massif et masse-test, à `t_e + 100,37 P'` et `t_e + 1000,37 P'`. Mutation : retard de 1 s doit échouer | `TOL-51` |
| T7 | EF-20 | Soleil + un corps, retrait du Soleil : mouvement rectiligne uniforme, + 1 et + 100 ans. Corps seul : aucune division par accélération nulle | `TOL-52` |
| T8 | ENF-08 | Coupe neutre contre continu, 5 `t_e` de X1, 40 masses-tests | `TOL-50` |
| T9 | ENF-15 | REBOUND : retrait de Jupiter, retrait du Soleil, Jupiter × 2, + 1 et + 100 ans ; Soleil × 1,5, + 1 an. Fixture avec paramètres en en-tête, jamais régénérée par le simulateur | `TOL-20` |
| T10 | EF-03 | Massifs avec et sans masses-tests, à travers un retrait puis un GM | Égalité bit à bit |
| T11 | ENF-08 | Même journal avec tranches d'avance différentes, 1, 2, 4, 7 fragments, dont un `t_e` à un reste `(dt, 2 dt)` du pas naturel précédent (écart E1) | `state_hash` identique |
| T12 | EF-15, EF-08 | Annuler un retrait et un GM, du Soleil compris : état, GM, rayons, primaire, 1PN, `dt_max`, indices, puis rejeu. Snapshot pris avant, restauré après | Égalité bit à bit, hachage compris |
| T13 | EF-20 | Sans primaire : 1PN réellement coupé sur massifs et masses-tests (mutation : le laisser actif fait échouer T1) ; limiteur actif sur une masse-test en rencontre (compteur de sous-pas) | Exact |
| T14 | EF-16 | Masse 0, −1, NaN, 2 × 10³³ kg, retrait du dernier corps massif, recouvrement avant P6 | Refus, `state_hash` inchangé |
| T15 | § 6.2 | Après chaque événement et chaque `restore` : tables du propagateur, gabarit, état massif, magasin | Égalité bit à bit |
| T16 | § 6.3, D61 | (a) Table unitaire U1 à U14 ; (b) scène réelle, 21 événements à `t_e` = T0 + 137,3 j, et le chemin d'événement rend la même valeur ; (c) balayage en phase, masses-tests à la règle contre la référence, + 20 ans (§ 10.1) | (a), (b) valeurs exactes ; (c) `TOL-53` |
| T17 | ENF-07 | 1PN actif, retrait d'une planète, Jupiter × 2, 100 ans | `TOL-14`, `TOL-12`, `TOL-13` |
| T18 | § 5.2 | Conditions 1 à 6 de marquage : marquées si vraies, non marquées sinon, simulation non bloquée | Exact |

`TOL-16`, `TOL-17` et `TOL-18` ne sont pas concernées : elles portent sur l'intégrateur, sans événement.

### 10.1 T16 : valeurs exactes de la règle `dt_max`

Assertion exacte sur `dt_max` (égalité de f64, `2^k × DAY_S`). La colonne « brut » (minimum avant arrondi, sans le
plafond de 32 j) n'est qu'un diagnostic : marge ≥ 1,8 % à la puissance de deux inférieure, la plus faible étant Mercure
nominal (32,58 j, propriété de la règle du 2026-11-04). Valeurs calculées le 2026-11-10 par la formule du § 6.3 (Python,
f64), et pour (b) par la sonde Rust sur la scène.

**(a) Unitaire, configurations synthétiques.** Primaire d'indice 0 : Soleil de GM `GM_SUN_M3_PER_S2`, au repos à
l'origine. `a_M` = 0,387098 au ; `μ_M` = 2,2031868551400003 × 10¹³ m³ s⁻² (valeur des tests existants) ;
`μ_T` = 4,0 × 10¹⁴ m³ s⁻² (valeur de test, pas une constante physique).

- `circ(μ, a)` : corps en `(a, 0, 0)`, vitesse `(0, √((μ☉ + μ)/a), 0)`.
- `peri(μ, a, e)` : corps en `(a(1 − e), 0, 0)`, vitesse `(0, √((μ☉ + μ)(1 + e)/(a(1 − e))), 0)`.
- `pair(μ₁, μ₂, s, e)` : barycentre de la paire en `(1 au, 0, 0)`, vitesse `(0, √((μ☉ + μ₁ + μ₂)/1 au), 0)` ; séparation
  `s` le long de x, corps 1 à `−s μ₂/(μ₁ + μ₂)`, corps 2 à `+s μ₁/(μ₁ + μ₂)` du barycentre ; vitesse relative
  `w = √((μ₁ + μ₂)(1 + e)/s)` le long de y, corps 1 à `−w μ₂/(μ₁ + μ₂)`, corps 2 à `+w μ₁/(μ₁ + μ₂)` (péricentre de
  l'orbite relative). Corps d'indices 1 et 2.

| # | Configuration | Primaire | `dt_max` | Brut |
|---|---|---|---|---|
| U1 | `circ(μ_M, a_M)` | 0 | 32 j | 32,58 j |
| U2 | `circ(100 μ_M, a_M)` | 0 | 16 j | 19,04 j |
| U3 | `circ(1000 μ_M, a_M)` | 0 | 8 j | 14,52 j |
| U4 | `peri(μ_M, a_M, 0,2056)` | 0 | 32 j | 32,58 j |
| U5 | `peri(μ_M, a_M, 0,6)` | 0 | 8 j | 11,64 j |
| U6 | `peri(100 μ_M, a_M, 0,6)` | 0 | 4 j | 6,80 j |
| U7 | `peri(10¹⁸, a_M, 0,999999)` | 0 | 2⁻¹⁰ j (plancher) | ~0 |
| U8 | `pair(μ_T, μ_T/81, 3,844 × 10⁸ m, 0)` | 0 | 32 j | 35,99 j |
| U9 | `pair(μ_T, μ_T/2,7, 3,844 × 10⁸ m, 0)` | 0 | 16 j | 22,26 j |
| U10 | `pair(μ_T, μ_T, 3,844 × 10⁸ m, 0)` | 0 | 16 j | 17,92 j |
| U11 | `pair(μ_T, μ_T, 1,922 × 10⁸ m, 0,5)` | 0 | 8 j | 8,95 j |
| U12 | U10 sans le Soleil (corps 1 et 2 seuls) | aucun | 16 j | 17,92 j |
| U13 | U8 sans le Soleil | aucun | 32 j | 35,99 j |
| U14 | U10, vitesse relative × 3 (paire non liée) | 0 | 32 j | 71,9 j (terme du primaire) |

Les tests existants de `dt_max.rs` restent vrais : sans primaire, corps seul : 32 j ; amplitude 0,5 km : 32 j ; corps non
lié : 32 j ; résultat puissance de deux.

**(b) Scène réelle**, 14 corps Horizons, T0 = 2026-01-01 00:00 TDB, état coupé à `t_e` = T0 + 137,3 j
(`cut_massive`), puis l'événement. Indices : 0 Soleil, 1 Mercure, 3 Terre, 4 Lune, 6 Jupiter.

| Événement | `dt_max` | Brut | Terme qui fixe |
|---|---|---|---|
| Témoin ; retraits de Mercure, de Jupiter, du Soleil, de la Terre, de la Lune ; Jupiter × 10 ; Soleil × 0,75 | 32 j | ≥ 32 j | Plafond |
| Soleil × 1,25 | 16 j | 19,58 j | Mercure (`e` = 0,036) |
| Soleil × 1,5 | 8 j | 14,40 j | Mercure (`e` = 0,196) |
| Soleil × 1,75 | 8 j | 9,38 j | Mercure (`e` = 0,311) |
| Soleil × 2 | 4 j | 6,53 j | Mercure (`e` = 0,397) |
| Soleil × 10 | 1/4 j | 0,432 j | Vénus (`e` = 0,899) |
| Mercure × 100 | 16 j | 19,04 j | Mercure |
| Mercure × 1000 | 8 j | 14,52 j | Mercure |
| Lune × 10 | 16 j | 24,32 j | Paire Terre–Lune |
| Lune × 30 | 16 j | 17,48 j | Paire Terre–Lune |
| Lune × 81 | 4 j | 6,74 j | Paire Terre–Lune |
| Lune × 300 | 1 j | 1,074 j | Paire Terre–Lune |
| Lune × 1000 | 1/8 j | 0,1375 j | Paire Terre–Lune |
| Terre × 2 | 8 j | 10,25 j | Paire Terre–Lune |

Pour chaque événement de (b), `apply_massive` rend le même `dt_max` que la fonction appliquée à `S'`.

**(c) Balayage en phase.** Masses-tests : les 40 du § 6.3. `t_e` = T0 + 137,3 j + `k` Δ, `k` = 0 à 7. Δ = 11 j :
Soleil × 1,5, × 1,75, × 2. Δ = 3,415 j : témoin, Lune × 81, Lune × 300. Pour chaque `t_e`, la règle contre une
référence de `dt_max` ≤ min(1 j, `dt_règle`/4) : 1 j, sauf Lune × 300 : 1/8 j ; + 20 ans. Critère : `TOL-53` sur les 40
masses-tests. Mesuré (§ 6.3) : pires écarts 0,42, 0,41, 0,35, 0,55, 0,96 et 1,5 m. Soleil × 10 exclu (hors domaine).

**Phases avec contact massif (règle du 2026-11-11, § 5.5).** Le domaine de `TOL-53` exclut toute phase où un contact
massif survient sur [`t_e`, `t_e` + 20 ans]. Après un contact, la suite dépend de la fusion (P6c2), qui n'existe pas
encore, et une comparaison arrêtée à `t_c` (72 à 86 j) ne dit rien d'une tolérance à 20 ans. Ces phases sont donc
remplacées par les phases suivantes, jusqu'à en avoir 8 sans contact. Le critère de choix est le contact, jamais
l'écart mesuré. Pour chaque phase, le test appelle d'abord `rule.occurrences_until(t_e + 20 ans)` :

| Balayage | Phases comparées à `TOL-53` | Phases avec contact : assertion |
|---|---|---|
| Soleil × 2 | `k` = 1, 2, 3, 4, 5, 6, 8, 9 | `k` = 0 : contact (3, 4) à `t_e` + 6 386 351,70 s ; `k` = 7 : (3, 4) à `t_e` + 6 218 456,42 s |
| Soleil × 1,75 | `k` = 0, 1, 2, 3, 4, 5, 7, 8 | `k` = 6 : contact (3, 4) à `t_e` + 7 433 474,63 s |
| Soleil × 1,5, témoin, Lune × 81, Lune × 300 | inchangées (`k` = 0 à 7) | aucune |

- Phase comparée : `occurrences_until` ne rend aucun contact massif–massif (les deux indices locaux sont des corps
  massifs, `< s.bodies.len()`) ; si elle en rend un, le test échoue. Sinon, comparaison à + 20 ans contre `TOL-53`, comme
  avant.
- Phase avec contact : la première survenue est `Contact { a: 3, b: 4 }`, avec `|t_c − t_e − Δ| ≤ 1 s` (Δ de la table).
  Aucune comparaison de masses-tests. Le 1 s est un contrôle de non-régression, pas une tolérance physique : l'accord
  mesuré entre la sonde indépendante et le détecteur est de 10⁻⁴ s, et 1 s représente 10 km de course, petit devant
  R_T + R_L. Pires écarts attendus dans les phases comparées : 0,354 m (× 2) et 0,407 m (× 1,75).
- Après P6c2 : comparer les phases avec contact après fusion serait un **nouveau** test (deux événements enchaînés,
  `dt_max` recalculé après la fusion), **non mesuré**. Il ne remplace pas la règle ci-dessus.
Lune × 300 (référence à 1/8 j, environ 110 s pour 8 phases) : la suite ordinaire exécute les phases `k` = 0 et 2, une
par valeur que prend la règle (1 j et 0,5 j) ; les 8 phases sont dans un test lent marqué `#[ignore]`, à rejouer quand la
règle ou le propagateur change (décision orchestrateur, 2026-11-10).
Les autres lignes du tableau du § 6.3 peuvent entrer dans un test lent marqué `#[ignore]`.

### 10.2 T19 : étoile compagne (§ 6.4, D165)

**(a) Table unitaire, valeurs exactes de `dt_max`.** Soleil d'indice 0 au repos à l'origine, `μ☉` = `GM_SUN_M3_PER_S2`. `S(d ; e)` :
étoile de GM `μ☉`, au péricentre `d(1 − e)` au sur +x, vitesse sur +y, `μ` = somme des GM. `J(a ; e)` et `T(a ; e)` : corps de GM
`1,267 × 10¹⁷` et `4,0 × 10¹⁴` m³ s⁻² (valeurs de test), posés de la même façon **autour de l'étoile**, position et vitesse de l'étoile ajoutées.
« Local » : plafond local à cet état. Calculé par `tools/physics-lab/e21_dt_max_close_star.py` (indépendant), identique à tous les
chiffres affichés à une implémentation Rust d'essai.

| # | Configuration | Primaire | `dt_max` | Brut (sans plafonds) | `dt_max` D61 seule | Local (j, relatif 10⁻⁶) |
|---|---|---|---|---|---|---|
| V1 | `S(2 ; 0)` | 0 | 4 j | 35,71 j | 32 j | 50,429149 |
| V2 | `S(10 ; 0)` | 0 | 32 j | 330,3 j | 32 j | 466,557184 |
| V3 | `S(10 ; 0)` + `J(0,34 ; 0,99)` | 0 | 4 j | 7,281 j | 2⁻⁷ j | 0,109314 |
| V4 | V3, étoile de GM 0,079 `μ☉` (pas une compagne) | 0 | 2⁻⁶ j | 0,0271 j | 2⁻⁶ j | +∞ |
| V5 | `S(5 ; 0,5)` | 0 | 4 j | 126,7 j | 32 j | 68,650781 |
| V6 | `S(5,51 ; 0)` | 0 | 32 j | 144,9 j | 32 j | 204,684536 |
| V7 | `S(1000 ; 0)` + `T(0,05 ; 0)` | 0 | 2 j | 2,497 j | 2 j | 2,497256 |
| V8 | `S(1000 ; 0)` + `T(0,4 ; 0)` | 0 | 16 j | 16,63 j | 16 j | 16,629093 |
| V9 | V3 sans le Soleil | aucun | 4 j | 7,281 j | 2⁻⁷ j | 0,109314 |
| V10 | `S(1000 ; 0)` + corps `J` autour du **Soleil** (5,2 ; 0,99) | 0 | 32 j | 428,5 j | 0,5 j | 1,040479 |
| V11 | V10 sans l'étoile | 0 | 0,5 j | 0,605 j | 0,5 j | +∞ |
| V12 | `S(2 ; 0)`, étoile de 0,5 `μ☉` | 0 | 4 j | 44,73 j | 32 j | 63,178062 |
| V13 | V3, étoile de 20 `μ☉` | 0 | 2 j | 2,317 j | 2⁻⁹ j | 0,034779720 |
| V14 | `S(2 ; 0)`, étoile de 3 `μ☉`, + `T(0,1 ; 0)` | 0 | 2 j | 3,087 j | 2 j | 3,086761 |

Plafond local de V3 et V9 en entier : 0,109313680676 j (l'arrondi du tableau est trop court pour 10⁻⁶).

U1 à U14 (§ 10.1) et la table (b) restent exactes : aucune compagne.

**(b) Choix du niveau.** Anneau synthétique, `dt_max` = 32 j, un polynôme de plafond 1 j couvrant [20,0 j ; 20,1 j], les autres à +∞ : un
sous-pas partant de 0 j avec un pas visé de 32 j prend 16 j ; partant de 16 j, 4 j ; partant de 20 j, 1 j ; partant de 21 j, 1 j,
puis la montée de la grille. Tronçon coupé à 19 j : le polynôme est ignoré. Plafonds tous à +∞ : niveaux et bits d'avant.

**(c) Non-régression au bit près.** E1.2, E2.1 référence et serrée : `state_hash` à + 1 an identique avec et sans la règle, 1, 2 et 6 fils.

**(d) `TOL-53b`, version 2.** Trois références (1/8, 1/16 avec les copies de `Λ`, 1/32 j), domaine lu sur les trois, rayon d'exclusion `0,3 au × (M/M☉)^{1/3}`.
Rayon de l'étoile dans la sonde : `R☉ (M/M☉)^{0,8}` jusqu'à 1 M☉, `^{0,57}` au-dessus (valeurs de test : il ne sert qu'aux fusions).
**Suite lente**, six cas, chacun avec la règle (0 violation de (A)) **et la mutation** plafond local à +∞ (au moins une violation de (A), sinon échec) :

| Cas | Phase | Pire `e/λ` règle | Violations, mutation | Raison |
|---|---|---|---|---|
| 5 au, 1 M☉ | 270° | 70,4 m | 6 | Le défaut de la version 1 |
| 2 au, 1 M☉, planète | 101,25° | 70,3 m | 10 | Planète, impacts |
| 5 au, 0,5 M☉ | 11,25° | 141 m | 15 | Étoile légère, plus de dépassements |
| 10 au, 1 M☉ | 90° | 0,39 m | 32 | Ancien cas de mutation ; exiger aussi `TOL-53` brute, 40 m |
| 10 au, 20 M☉ | 11,25° | 87,9 m | 19 | Étoile lourde, plus grand `e/N` (5,4) |
| 30 au, 3 M☉ | 11,25° | 0,65 m | 33 | Loin ; exiger aussi `TOL-53` brute, 40 m |

Les 72 cas du § 6.4, avec (A) et (B), en `#[ignore]` (banc). (B) ne se juge que sur les 72 : les six cas lents sont choisis parmi les pires. Un changement de
`dt_max`, du plafond local, de PRS23 ou de la reconstruction rejoue le banc.

**(e) Déterminisme.** Étoile à 2 au, planète, 200 masses-tests, un an : même `state_hash` pour 1, 2, 3 et 6 fragments, pour des tranches
de 1 h, 8 j et 1 an, et après retour arrière puis rejeu à travers un impact.

**(f) Rattrapage d'une masse-test ajoutée.** Une masse-test ajoutée à un instant déjà passé est propagée seule jusqu'à l'état commun ; ce tronçon doit porter
le plafond local. Soleil au repos à l'origine (rayon 6,957 × 10⁸ m) ; étoile de GM `μ☉` à 3 au, `e` = 0, anomalie moyenne 0 ; corps `J` (GM 1,267 × 10¹⁷)
autour d'elle (0,34 au ; 0,99), péricentre à `t0` + 21,3 j ; rayons de 1 m pour l'étoile et `J` (aucun contact). `dt_max` **imposé** à 32 j ; polynômes massifs jusqu'à + 33 j ; état commun
amené à + 32 j avec une masse-test témoin (30 au ; 5 km/s). Ajout à `t0` + 4,3 j : 2,5 au, `e` = 0,1, anomalie moyenne 1 rad autour du Soleil. Étalon : même ajout avec
`dt_max` = 1/16 j, état commun coupé à + 4,3 j puis propagé à + 32 j. Attendu à + 32 j : écart ≤ **1 m** (mesuré : nul à l'affichage, 1,5 × 10⁻⁵ m avec l'étoile à 5 au) ; 17 sous-pas pour la masse
ajoutée. **Mutation** (sans plafond) : écart > 40 m (mesuré 67,6 m, 3 sous-pas). À 10 au la mutation ne donne que 0,8 m : garder 3 au.

## 11. Décisions

Points tranchés le 2026-11-04 : O-1 et O-2 par l'orchestrateur, O-3 à O-5 par l'owner. Le recentrage n'en fait pas partie : EF-20 et la
physique le tranchent.

| # | Sujet | Options | Décision |
|---|---|---|---|
| O-1 | Plancher de masse (EF-16 ne refuse que ≤ 0) | A. Refus sous 1 kg, borne simple, et le retrait couvre le besoin. B. Refus seulement si GM n'est pas normal : le Soleil à GM = 10⁻³⁰⁰ échoue quand même au premier pas. C. Passer la masse-test ou la réaction en régime protégé : code en plus pour un cas sans usage | **A** : refus sous 1 kg, sur le chemin des corps massifs |
| O-2 | Recouvrement créé par un événement, avant le lot P6 | A. Refus explicite, levé par P6. B. Accepter sans détection : un corps traverse une sphère, et une masse-test dans un corps donne l'erreur de simulation de la règle 5 de [masses-tests-pas-decouples.md § 8](masses-tests-pas-decouples.md#8-mise-en-œuvre-native-lot-p3-2026-10-28) | **A** : refus explicite, levé par P6 |
| O-3 | Coût après un Soleil lourd : réalisme contre performance | A. Appliquer la règle `dt_max` : `TOL-53` tenu jusqu'à × 2. Sous-pas par masse-test : × 3,4 à Soleil × 1,5, × 4,2 à × 2, × 18 à × 10 (pas massifs × 21 à × 10). B. Garder 32 j : coût des sous-pas ~× 3 à Soleil × 2 quand même, mais 3,3 km à + 20 ans, `TOL-53` non tenu. C. Retirer des masses-tests après l'événement : perte de contenu | **A (D56)** : règle `dt_max` appliquée, avertissement « précision des masses-tests non garantie » au-delà de Soleil × 2 |
| O-4 | Saut de date (EF-07) après un événement massif | A. Le saut repart de Horizons, les modifications sont perdues, avec avertissement et confirmation. B. Refus tant que le journal contient un événement. C. Intégrer depuis l'état modifié : jusqu'à 100 ans de calcul | **A (D57)** : avertissement et confirmation, puis le saut repart de Horizons ; les modifications et objets ajoutés ne suivent pas |
| O-5 | Rendu sans Soleil | A. Noir physique : pas de source, marqueurs seuls. B. Lumière d'appoint marquée non physique | **A (D58)** : noir physique, marqueurs seuls ; rendu hors de ce lot |

**D61 (owner, 2026-11-05), corrige D56** : excentricité de Mercure prise en compte et paires liées couvertes, `TOL-53`
tenu jusqu'à Soleil × 2, plus de calcul accepté dans ces scénarios. Règle au § 6.3. Les facteurs de coût d'O-3
(× 3,4 à Soleil × 1,5, × 4,2 à × 2) deviennent × 3,4 et × 6,7 ; Soleil × 10 passe de 8 j à 1/4 j (× 106).
