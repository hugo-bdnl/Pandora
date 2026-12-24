# Masses-tests à pas découplés (D21, amendement physique d'ADR-0008)

_Version : 2026-10-12, révisée le 2026-10-13 après revue de l'implémentation (origine de la grille § 2.3, pas d'essai
initial, réinitialisations § 3, coût mesuré § 4, référence de CA-21 § 7, E5 § 6). Propriétaire : `astrophysicist`.
Statut : **référence pour l'implémentation** ; les valeurs mesurées viennent des expériences du § 6 et de la porte
physique du prototype (CA-17, CA-18, CA-21, arbre non commité du 2026-10-13). § 8 règle 4 mise à jour le 2026-11-04 (lot P5a)._

Ce fichier **remplace** la règle « sous-pas des masses-tests alignés sur les fins de pas massifs » de
[modele-dynamique.md § Validité de la propagation séparée](modele-dynamique.md#validité-de-la-propagation-séparée-adr-0008-bc--exigences-et-réserves)
(point 1). Les autres points de cette section restent valables. La partie architecture (protocole entre Workers,
snapshots, file d'événements) appartient à ADR-0008 (amendement du solution-architect) : ici ne figurent que les
exigences physiques qu'elle doit respecter.

## 1. Diagnostic et ordre de grandeur

- Cause mesurée (physics-dev, D21) : 10⁴ masses-tests alignées sur le pas massif (~1,6 j, imposé par la Lune et Mercure)
  font ~290 sous-pas par an chacune, alors que leur pas naturel IAS15 (critère PRS23, ε = 10⁻⁹) est de 30 à 61 j dans la
  ceinture principale et de 4,6 à 10 ans dans la ceinture de Kuiper. Coût par évaluation de force d'une masse-test :
  ~224 ns en mode B (mesure physics-dev, 14 corps + 1PN).
- Contrôle analytique du pas naturel : pour une orbite circulaire, PRS23 donne `τ = 1/n` exactement (dérivées
  `|y⁽³⁾| = n|y⁽²⁾|`, `|y⁽⁴⁾| = n²|y⁽²⁾|`, Pham et al. 2024 éq. 15–16), donc `dt = (7! ε)^{1/7} / n = 0,175 / n`, soit
  P/36 : 10,2 j à 1 au, 31 j à 2,1 au, 61 j à 3,3 au. C'est ce que physics-dev a mesuré.
- **Les masses-tests ne portent déjà aucune masse dans la dynamique** (réponse à la question de l'owner, § 4) : ce qui
  coûte est le calcul de la trajectoire de chacune (8 évaluations de la force des 14 corps par itération). Les leviers
  sont donc : le nombre de pas (découplage, § 2), le nombre d'évaluations par pas (§ 4, piste d1), le coût d'une
  évaluation (nombre de perturbateurs ressentis, terme 1PN : § 4, pistes a, b, c).

## 2. Schéma des masses-tests découplées

### 2.1 Intégrateur et repère

- **IAS15 mono-particule inchangé** (modele-dynamique.md § IAS15) : ε = 10⁻⁹, critère PRS23 calculé sur la seule
  masse-test, prédicteur–correcteur (seuil 10⁻¹⁶, arrêt sur oscillation, 12 itérations au plus), recalcul de b en fin
  de passe, sommation compensée de x, v et du temps. Newton (tous les corps massifs) + 1PN du Soleil (§ 4, piste b).
- **Repère : ICRF barycentrique, comme les corps massifs. Ne pas passer en héliocentrique.** Raison mesurée (§ 6,
  E3) : le Soleil oscille autour du barycentre avec la période de chaque planète. En barycentrique, une masse-test
  lointaine ne ressent cette oscillation qu'au travers d'un terme de marée (pour Mercure, ~5 × 10⁻¹¹ m s⁻² à 2,5 au) ;
  en héliocentrique, le terme indirect `μ_Me/r_Me²` ≈ 6,5 × 10⁻⁹ m s⁻² apparaîtrait en entier, avec une période de 88 j.

### 2.2 Positions massives aux nœuds : polynôme englobant, sans coupe aux frontières

- Pour chaque nœud de Gauss–Radau `t_n = t_A + h_n dt` d'un sous-pas de masse-test, lire la sortie dense (Rein &
  Spiegel 2015, éq. 6–7) **du pas massif accepté qui contient `t_n`** : indice k tel que `t0_k ≤ t_n < t0_k + dt_k`
  (le dernier pas inclut sa borne de fin). Positions de tous les corps massifs ; vitesse de la primaire en plus pour le
  terme 1PN.
- **Un sous-pas peut couvrir plusieurs pas massifs ; on ne le coupe pas aux frontières des pas massifs.** Justification :
  - positions et vitesses massives sont continues d'un polynôme au suivant (l'état de fin du pas k est l'état de début
    du pas k+1, à l'arrondi près) ; seules les dérivées d'ordre élevé sautent, d'une quantité de l'ordre de l'erreur
    locale du pas massif ;
  - l'erreur de quadrature due à une perturbation non lisse d'amplitude δa est bornée par ~δa dt², quel que soit l'ordre
    de la méthode. Pour le Soleil (erreur d'interpolation ~ε |a☉| dt_M² ≈ 4 × 10⁻⁶ m), δa ≈ 2 × 10⁻²⁰ m s⁻² à
    2,5 au, soit < 10⁻⁷ m par sous-pas de 30 j ;
  - **mesuré** (§ 6, E3) : schéma découplé (sous-pas à cheval, sans coupe) contre schéma aligné sur la même
    trajectoire massive, 250 masses-tests, 100 ans, `dt_max` = 16 j : écart max 0,07 m. Aucun effet mesurable.
- Précision des temps : calculer `h = (t_n − t0_k) / dt_k` à partir de temps exprimés relativement à l'origine de la
  grille `t_g` (§ 2.3), pas en temps TDB absolu (ulp de 3 × 10⁹ s ≈ 5 × 10⁻⁷ s). Exigence : erreur sur `t_n` ≤ 1 µs
  (≤ 0,06 m pour 60 km s⁻¹).
- Anneau de polynômes massifs : il doit couvrir l'intervalle entre l'instant le plus ancien encore requis par une
  masse-test et la fin de la fenêtre en cours (§ 3), soit ~`dt_max` / 1,3 j ≈ 25 polynômes par fenêtre de 32 j
  (dimensionnement : architecture).

### 2.3 Pas par blocs dyadiques (« block time steps »)

Principe (Dehnen & Read 2011, arXiv:1105.1082, § 2.3.3, vérifié ; qui cite Makino 1991, PASJ 43:859, non relu) : les pas
sont des puissances de deux d'un pas de base ; une particule peut descendre de niveau à tout moment et ne remonte
qu'aux instants où la fin du petit pas coïncide avec la fin d'un pas du niveau supérieur. Intérêt ici : toutes les
masses-tests d'un même niveau partagent les mêmes instants de nœuds, donc **une seule table des positions massives par
(niveau, instant de départ)**, et toutes se retrouvent à un état commun à chaque multiple de `dt_max`.

| Élément | Règle |
|---|---|
| Origine de la grille `t_g` | Époque du scénario (T0 ou saut de date EF-07), puis **ré-ancrée (`t_g = t_s`) à chaque synchronisation dure de toute la population** (§ 3 : événement massif, impact, événement sans effet sur les forces), comme ADR-0009 règle 6. **Jamais** ré-ancrée par un événement sur une seule masse-test (D5), une frame, un snapshot ou une lecture. `t_g` fait partie de l'état de reprise. (Révision du 2026-10-13 : la version du 2026-10-12 disait « inchangée par les événements » ; les deux sont déterministes et de même précision, le ré-ancrage évite la remontée de niveau après une coupe et garde les temps relatifs petits.) |
| Niveaux | `dt_ℓ = dt_max / 2^ℓ`, ℓ = 0 … ℓ_max ; points de grille `t_g + k dt_ℓ` (k entier). Avec `dt_max` = 32 j = 2 764 800 s = 675 × 2¹² s, `k dt_ℓ` est exact en float64 |
| `dt_max` | **32 j** en R1 (§ 2.4) |
| ℓ_max | 31 (`dt_31` = 1,29 ms ≥ `dt_min` = 1 ms d'EF-24). En dessous, on prend `dt_31` : le test intra-pas d'EF-24 couvre le franchissement |
| Pas visé | `dt_vis = min(dt_PRS23, dt_renc, dt_max)` : `dt_PRS23` suggéré par le pas précédent (Pham et al. 2024 éq. 17, facteur de croissance ≤ 4) ; `dt_renc` = limiteur de rencontre (§ 2.5) |
| Choix du niveau | Plus petit ℓ tel que `dt_ℓ ≤ dt_vis` |
| Fin du pas | Prochain point de la grille du niveau ℓ strictement après t : `t_fin = t_g + (⌊(t − t_g)/dt_ℓ⌋ + 1) dt_ℓ` ; si `t_fin − t` < 1 µs, prendre le point suivant. Si t n'est pas aligné sur ce niveau, le pas est plus court que `dt_ℓ` : c'est la règle « montée seulement aux points de synchronisation » |
| Pas d'essai initial (chargement, apparition d'une masse-test) | `dt_essai = 0,05 / n_local`, `n_local = √(μ☉ / r³)` (au lieu des 0,01 j fixes de modele-dynamique.md, qui restent la règle des corps massifs) ; `r` **héliocentrique** (distance à la primaire), pas barycentrique. Pour toute orbite liée au Soleil, le pas naturel au point courant est ≥ 0,124 / n_local (circulaire : 0,175 / n), donc l'essai est au moins 2,5 fois plus court ; PRS23 rejette s'il est trop long ; près d'un autre corps, le limiteur (§ 2.5) le borne |
| Rejet | Inchangé (PRS23) : si `dt_new < 0,25 dt`, refaire le pas depuis t avec le niveau issu de `dt_new` |
| Coupe à une synchronisation dure `t_s` (§ 3) | Si `t_fin > t_s` : `t_fin = t_s`. Le plafond de croissance ×4 du pas suivant s'applique à la longueur **prévue** (avant coupe), pas au pas coupé : une coupe ne doit pas faire repartir la particule de pas minuscules. Avec le ré-ancrage (ligne « Origine »), la particule repart alignée. Recommandé (non bloquant) : pour un départ non aligné sans ré-ancrage (apparition d'une masse-test à `t_e`), appliquer aussi le plafond à `dt_ℓ` plutôt qu'au pas raccourci d'alignement, sinon jusqu'à ~11 sous-pas de remontée (1 s → 32 j) pour cette particule |
| Temps négatif (CA-12, tir visé EF-23) | Mêmes règles avec `dt < 0` et la grille prolongée vers le passé |

Pourquoi des blocs plutôt que des pas libres (mesuré, § 6, E3) : les pas libres font 9 % de sous-pas en moins à
`dt_max` = 32 j (11,7 contre 12,8 par an et par masse-test ; 27 % de moins à 64 j, où le plafond mord moins), mais
chaque sous-pas doit alors remplir sa propre table de 8 × 14 positions massives : dans le prototype de schéma, ce
remplissage a plus que doublé le coût par pas. Avec les blocs, la table est partagée par toutes les masses-tests du
même niveau et son coût devient négligeable. **Retenu : blocs dyadiques.**

### 2.4 Pas maximal : imposé par le forçage de Mercure

PRS23 ne voit que les dérivées de la trajectoire de la masse-test. Un forçage de faible amplitude mais de courte
période lui est invisible : c'est le cas de l'oscillation du Soleil (et du terme direct) due à Mercure, période 88 j.
Mesure (§ 6, E3, 250 masses-tests, 100 ans, écart découplé contre aligné, max sur l'échantillon) :

| `dt_max` | 16 j | 22 j | **32 j** | 44 j | 64 j |
|---|---|---|---|---|---|
| Ceinture, écart max à + 100 ans | 0,07 m | 0,10 m | **5,3 m** | 35 m | 1,3 km |
| Sous-pas par an et par masse-test | 23,0 | 16,8 | **12,8** | 12,0 | 11,3 |

Isolement de la cause (même essai, la masse-test ne ressent que le Soleil) : avec Soleil seul ou Soleil + Jupiter ou
Soleil + Vénus dans l'intégrateur massif, écart max ≤ 0,14 m à 64 j ; dès que Mercure est présent, 213 à 335 m.
L'erreur croît comme ~`dt^8,5` (mesure entre 32, 44 et 64 j).

- **Règle R1 : `dt_max` = 32 j** (≈ P_Mercure / 2,75), constant. Marge contre `TOL-35` (1 km à + 100 ans) : ~190.
- Règle générale (pour R1.1 et les scènes futures ; à appliquer au chargement et après tout événement qui modifie les
  corps massifs) : **remplacée le 2026-11-04** par la forme à période et amplitude de
  [evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement), plafonnée à 32 j (`P/2,75` donnait 31,98 j à
  Mercure nominal, et l'amplitude n'y était pas prise en compte), puis le 2026-11-05 par la règle D61 du même paragraphe.
  Terme du primaire : amplitude de reflet solaire `(μ_j/μ☉) a_j` > 1 km (Mercure : 9,6 km), avec un facteur de
  péricentre `(1 − e)^1,5` normalisé à Mercure. Terme des paires liées hors primaire (Terre–Lune) : forçage
  quadripolaire, `∝ (μ_i μ_k/μ²) a⁵`, négligeable à la Lune nominale (32 j) mais qui fixe le pas dès Lune × 10. Le
  limiteur de rencontre (§ 2.5) reste seul juge quand une masse-test s'approche d'un corps. Avec une étoile compagne (D165), un
  plafond local par sous-pas s'ajoute : [§ 6.4](evenements-corps-massifs.md#64-étoile-compagne--plafond-local-des-paires-d165-2026-12-24).
- Option non retenue par défaut (piste d3, § 4) : palier `dt_max` = 128 j pour une masse-test à plus de 20 au du
  Soleil (Kuiper : écart max 4,6 m à + 100 ans, mesuré).

### 2.5 Rencontres proches : limiteur de rencontre généralisé (obligatoire)

Avec des sous-pas de 32 j, une masse-test parcourt 0,1 à 0,4 au en un pas. Une rencontre plus courte que l'écart entre
deux nœuds échappe aux 8 évaluations de force (repliement), donc à PRS23. **Mesuré** (§ 6, E3, sans limiteur) : des
rencontres avec Cérès, Pallas ou Vesta produisent des écarts jusqu'à 91 km (blocs) et 1 800 km (pas libres) à + 100 ans
contre le schéma aligné. Avec le limiteur ci-dessous : 1,3 km au pire à `dt_max` = 64 j (le reste est le forçage de
Mercure) et 5,3 m à 32 j.

Règle, évaluée au début de chaque sous-pas, pour chaque corps massif j autre que la primaire :

1. **Corps candidat** si les coquilles héliocentriques se recouvrent :
   `[q_p − m_j, Q_p + m_j] ∩ [q_j, Q_j] ≠ ∅`, où q, Q sont le périhélie et l'aphélie osculateurs (masse-test : de son
   état au début du pas, μ = μ☉ ; corps j : de son état massif, μ = μ☉ + μ_j, mis à jour à chaque pas massif ;
   orbite non liée : Q = ∞) et `m_j = 3 R_H,j + 0,01 au`, avec le rayon de Hill `R_H,j = a_j (μ_j / 3μ☉)^{1/3}`
   (formule classique ; source primaire non relue ici : **NON VÉRIFIÉ**).
2. Pour chaque candidat : `dt ≤ η (|d_j| − R_j) / |v_rel,j|`, η = 0,5 (`d_j`, `v_rel,j` : position et vitesse
   relatives au début du pas, positions massives lues dans le polynôme).
3. Ce limiteur **contient** celui d'EF-24 (même formule, appliquée à tous les candidats et non plus seulement à ceux
   dont le paramètre d'impact linéaire est faible). Le test intra-pas et la localisation du contact d'EF-24 sont
   inchangés ; les 16 échantillons du test intra-pas lisent eux aussi le polynôme massif qui contient chaque instant.

Domaine de validité : la vitesse relative est supposée à peu près constante sur un pas, ce qui est vrai pour deux
corps proches l'un de l'autre (accélération solaire différentielle faible). Pour un candidat lointain, la limite est
lâche mais réévaluée à chaque pas ; elle se resserre d'un facteur 2 par pas en approche. Coût mesuré : +0,4 % de pas
(ceinture, `dt_max` = 64 j). Ce qu'il ignore : le cas d'une masse-test proche de deux corps massifs eux-mêmes en
rencontre serrée (déjà signalé dans modele-dynamique.md, point 3).

### 2.6 Collisions masse-test → corps massif

Détection inchangée (EF-24, sur les polynômes). Un contact à `t_c` est une synchronisation dure (§ 3) : rejet des pas
massifs postérieurs à `t_c` et `stepTo(t_c)` côté massif ; **toutes** les masses-tests repartent de l'état commun
précédent (début de fenêtre, § 3) et sont propagées jusqu'à `t_c` sur le nouveau polynôme ; re-détection ; itération
jusqu'à stabilité, contact le plus précoce départagé par `(t_c, bodyId)` (règle d'ADR-0008, inchangée).

### 2.7 Ce que le schéma ignore ou approxime

- Erreur résiduelle due au forçage de Mercure : ≤ 5,3 m à + 100 ans (mesuré, `dt_max` = 32 j).
- Interpolation de la trajectoire massive : erreur de l'ordre de ε par pas massif (inchangé, ADR-0008).
- Le limiteur suppose une vitesse relative constante sur un pas (§ 2.5).
- Masse-test proche de deux corps massifs en rencontre mutuelle serrée : non couvert (inchangé).

## 3. Points de synchronisation

Définitions : un **état commun** est un instant où toutes les masses-tests ont un état de fin de pas. Une
**synchronisation dure** coupe les pas pour créer un état commun à un instant imposé. Le **temps validé** `T_v` est le
plus ancien des temps courants des masses-tests ; aucun état au-delà de `T_v` n'est montré ni n'est définitif.

| Instant | Type | Exigence physique |
|---|---|---|
| Multiples de `dt_max` sur la grille (`t_g + k × 32 j`) : **frontières de fenêtre** | État commun naturel, sans coupe | Toutes les masses-tests y arrivent par construction (niveau 0). Point recommandé pour les snapshots et pour l'état de repli d'une collision |
| Événement utilisateur qui modifie le champ massif (masse, position ou vitesse d'un corps massif, suppression, apparition d'un corps massif) ; impact massif–massif ; impact masse-test–massif | Synchronisation dure à `t_e` exact | Tous les sous-pas coupés à `t_e` ; état à `t_e` = vraie sortie d'intégrateur (EF-14) ; **réinitialisation de l'intégrateur massif** (règle 3 de [modele-dynamique.md § Application des événements](modele-dynamique.md#application-des-événements)) **et de toutes les masses-tests**, particules neuves pour un événement utilisateur (précision du 2026-11-04, [evenements-corps-massifs.md § 7](evenements-corps-massifs.md#7-prédicteurs-ias15)) ; grille ré-ancrée en `t_e` |
| Événement massif qui ne modifie aucune force (rayon d'un corps massif) | Synchronisation dure à `t_e` ; réinitialisation non nécessaire, permise (retenue pour garder un seul chemin, [evenements-corps-massifs.md § 2](evenements-corps-massifs.md#2-procédure-à-t_e), mesurée sans effet, `TOL-50`) | Coupe à `t_e` (la détection de contact utilise le nouveau rayon à partir de `t_e`) ; grille ré-ancrée en `t_e` |
| Événement sur une masse-test (apparition, suppression, modification) | Seule cette masse-test | Les autres masses-tests ne sont ni coupées ni modifiées (indépendance, D5) ; **pas de ré-ancrage** ; la nouvelle masse-test part de `t_e` avec b = 0 et le pas d'essai du § 2.3, et se réaligne seule sur la grille |
| Saut de date (EF-07) | Nouveau scénario | Nouvelle origine `t_g` |
| Snapshots | Pris à un état commun (frontière de fenêtre ou synchronisation dure) | Pour que restaurer puis rejouer soit identique bit à bit (EF-08, EF-15), l'état restauré doit contenir, par masse-test : x, v et leurs résidus compensés, b et e du prédicteur (21 + 21 valeurs), `dt` suggéré, `dt` précédent, indicateur « premier pas » (≈ 52 float64, soit ≈ 4,2 Mo pour 10⁴ ; le budget actuel suppose 1,2 Mo : **à arbitrer par l'architecture**, déjà prévu par ADR-0008, conséquence « état interne entre pas ») |
| Frames de rendu | Aucune coupe | Position par la sortie dense du sous-pas qui contient `t_frame` (masse-test) et du pas massif qui le contient. Précision : `TOL-37`. Une frame n'est montrée que si `t_frame ≤ T_v` : **l'avance du Worker (`lead`) doit couvrir au moins une fenêtre** (32 j de temps simulé, soit 88 ms réelles à 1 an/s), plus le temps de calcul d'une fenêtre (contrainte pour l'architecture) |
| Lecture d'un panneau (EF-10) | Aucune coupe | Sortie dense |
| Export d'état (EF-31), s'il exporte un état et non le scénario | État commun | Comme un snapshot |

## 4. Réponse à la question de l'owner et pistes de réduction

**« Est-ce que tous les objets ont besoin d'avoir une masse calculée à chaque pas ? »** Non, et c'est déjà le cas : une
masse-test ne tire sur rien. Son GM ne sert qu'à un impact (fusion EF-25) ; elle n'apparaît dans aucune accélération.
Ce qui coûte, c'est de calculer **sa** trajectoire : à chaque évaluation, la force des 14 corps massifs (et le terme
1PN), environ 25 évaluations par pas. Les réductions possibles portent sur le nombre de pas, le nombre d'évaluations
par pas et le nombre de corps ressentis. Mémoire : ~52 float64 par masse-test (≈ 4 Mo pour 10⁴) : pas un problème.

Tolérance de référence pour une simplification du **modèle** de force des masses-tests : l'erreur de modèle déjà
acceptée pour les petits corps massifs de la même région, `TOL-05` (Cérès, Pallas, Vesta : 3 / 60 / 6 000 km à + 1 /
+ 10 / + 100 ans, qui reflète les ~340 astéroïdes absents du modèle). Critère proposé : 99ᵉ centile de l'écart induit
≤ `TOL-05` à chaque horizon. Pour une modification **numérique** (même modèle) : `TOL-35`.

Projection du débit en mode B (un Worker, scène `r1`) : `coût/an ≈ N_pas/an × N_éval/pas × 224 ns`. Valeurs mesurées
(§ 6) : `dt_max` = 32 j, blocs, limiteur : 1,27 × 10⁵ sous-pas/an pour 10⁴ masses-tests (modèle E1 ; 12,8 par
masse-test mesuré en E3), 25,3 évaluations/pas (E3). Incertitude : le coût par évaluation (224 ns) a été mesuré dans le
régime aligné (15 évaluations/pas) ; ± 30 % à confirmer par CA-23.

**Mesure de l'implémentation (2026-10-13, `tools/perf-scene/measure-blocks.ts`, 2 ans, Node, indicatif, pas la
campagne)** : 13,1 sous-pas/an/masse-test (rampe de départ incluse ; 12,6 en régime établi), 25,4 évaluations/sous-pas,
**~295 ns par évaluation tout compris** (deux runs : 0,97 et 1,04 s/an), soit **~1,0 s de calcul par an simulé en
mode B** au lieu de 0,73 s ; mode C k = 2 : ~0,48 s par shard (mesure physics-dev). Les comptages (sous-pas,
évaluations) sont ceux du schéma ; l'écart vient du coût par évaluation, qui inclut les frais par sous-pas (limiteur,
PRS23, prédicteur, table), **sans effet physique**. Conséquence : le mode B seul ne tient plus CA-23 (≤ 80 %) ; C k = 2
le tient avec ~30 points de marge.

| Piste | Gain estimé | Erreur physique induite (mesurée) | Tolérance | Recommandation |
|---|---|---|---|---|
| **Découplage** (D21) : blocs dyadiques, `dt_max` 32 j, limiteur de rencontre | Sous-pas ÷ 22 (286 → 12,8 /an) ; évaluations/pas 15 → 25 ; projeté ~0,73 s par an simulé, **mesuré ~1,0 s** (2026-10-13) | Écart max 5,3 m à + 100 ans contre le schéma aligné (médiane 0,3 m) ; 5,79 m contre A (CA-21) | `TOL-35` (1 km) | **Retenir** (décidé). Mode B seul : échec probable de CA-23 (~100 %) ; C k = 2 : ~48 % |
| `dt_max` = 64 j au lieu de 32 | −12 % de sous-pas | 1,3 km à + 100 ans (Mercure) | `TOL-35` | **Rejeter** |
| Pas libres (non dyadiques) | −9 % de sous-pas | Identique | — | **Rejeter** : table massive non partagée, coût par pas plus que doublé (§ 2.3) |
| (a) Masses-tests insensibles à Cérès, Pallas, Vesta | −3/14 du terme de Newton (~6 % d'une évaluation) | Ceinture : médiane 0,2 / 39 / 2 200 km, 99ᵉ centile 10 / 940 / 35 000 km, max 81 / 11 000 / 143 000 km à + 1 / 10 / 100 ans (rencontres) | `TOL-05` au 99ᵉ centile | **Rejeter** |
| (a') Terre + Lune vues comme un point au barycentre Terre–Lune | −1/14 du terme de Newton (~2 %) | Max 0,6 m / 6 m / 200 m à + 1 / 10 / 100 ans | `TOL-05` | **Rejeter** : erreur acceptable mais gain négligeable ; la démo EF-30 (météore → Lune) et toute masse-test proche de la Terre exigent la Lune séparée |
| (b) Pas de terme 1PN pour les masses-tests | −12 % d'une évaluation (part 1PN mesurée) | Ceinture : médiane 5,5 / 124 / 1 220 km, 99ᵉ centile 14 / 302 / 2 920 km à + 1 / 10 / 100 ans ; Kuiper ≤ 49 km à 100 ans | `TOL-05` (60 km à + 10 ans) | **Rejeter** : dépasse à + 10 ans ; incohérent avec les corps massifs (un astéroïde réel issu d'une orbite JPL inclut la relativité) |
| (c1) Scène `bench` : masses-tests insensibles aux 286 corps synthétiques (ne ressentent que les 14 corps R1) | Évaluation ÷ ~5,6 sur `bench` (terme de Newton × 21 à 300 corps) : ~4,1 → ~0,75 s/an | Ceinture : 99ᵉ centile 5,6 / 480 km à + 1 / 10 ans (§ 5) | `TOL-05` : dépassé | **Décision owner** (définition du banc) ; physiquement non neutre |
| (c2) Scène `bench` : corps synthétiques semi-actifs (ils attirent les 14 corps R1 et en subissent l'attraction, pas entre eux) | Paires massives 44 850 → 4 095 (÷ 11) : intégration massive ~1,1 → ~0,1 s/an | Corps R1 : ≤ 8 m à + 100 ans (Vesta 1,9 km) ; seuls les synthétiques changent entre eux (§ 5) | `TOL-01` à `TOL-06` : respectés | **Décision owner** (définition du banc) ; physiquement neutre pour les corps R1 |
| (d1) Seuil du correcteur 10⁻¹⁰ (au lieu de 10⁻¹⁶) pour les masses-tests | Évaluations/pas 25,3 → 19,2 (−24 %) : ~0,56 s/an | Aucune mesurable sur `r1` (5,26 m contre 5,26 m à + 100 ans) ; Kepler, chemin masse-test, 1000 P, 5 orientations : e = 0 max 5,0 × 10⁻¹¹ → 8,2 × 10⁻¹¹ ; e = 0,9 max 1,16 × 10⁻⁹ → 1,44 × 10⁻⁹ | `TOL-16` (marge réduite à 1,2), `TOL-17` | **Seulement si l'objectif n'est pas atteint** : écart à l'algorithme publié (Rein & Spiegel 2015 §2.2), marge de CA-10 mince |
| (d2) ε des masses-tests 10⁻⁸ ou 10⁻⁷ | Nul : `dt_max` = 32 j borne déjà la plupart des pas de la ceinture (pas naturel 31–61 j) et les itérations augmentent (Kepler e = 0,2 : 25,8 → 29,4 → 35,5 évaluations/pas) | Kepler : inchangée (cm à 100 ans) | — | **Rejeter** (sans gain) |
| (d3) Palier `dt_max` = 128 j au-delà de 20 au | −8 % des évaluations (Kuiper : 11,6 → 3,0 sous-pas/an) | Kuiper : max 4,6 m à + 100 ans (256 j : 31 m ; 512 j : 2,7 km) | `TOL-35` | **Seulement si l'objectif n'est pas atteint** |
| (d4) Mode C, k Workers de masses-tests | Coût par Worker ÷ k (k = 2 : ~37 %) | Aucune (identité bit à bit, D5) | CA-22 | **Recommandé pour la marge** (sans coût physique ; décision d'architecture) |

**Synthèse pour la marge** (« optimiser jusqu'à l'objectif avec marge, pas au-delà ») : projeté à ~73 %, le mode B
seul est mesuré à ~100 % d'occupation (2026-10-13) ; C k = 2 à ~48 %. Ordre recommandé, inchangé : (1) mode C, k = 2
(sans coût physique) ; (2) d1 puis d3 **seulement si C échoue aussi** à CA-23 (pire des 3 runs). Ne pas appliquer d1/d3
pour « sauver » B : avec le coût mesuré, B + d1 ≈ 76 % et B + d1 + d3 ≈ 70 %, à l'intérieur de la dispersion entre runs
(~7 % mesurés), donc sans marge, au prix de la marge de `TOL-16` (1,2). Les pistes a, a', b et d2 restent rejetées.
Avant d1, toute réduction des frais par sous-pas (sans effet physique, résultats bit à bit inchangés) est préférable.
Le niveau de marge exigé relève de l'orchestrateur ou de l'owner.

## 5. Scène `bench` (300 corps) : effet physique des corps synthétiques

Corps synthétiques : 286 corps de 10¹⁷ à 10²⁰ kg (log-uniforme, ~4 × 10²¹ kg au total, soit ~4 masses de Cérès), dans
la ceinture principale. Massifs d'après le seuil EF-21 (≥ 10¹⁶ kg). Mesures REBOUND (§ 6, E4), 100 ans :

| Effet | + 1 an | + 10 ans | + 100 ans |
|---|---|---|---|
| Effet des 286 corps sur les corps R1 (`r1` contre `bench`) : Mars | 0,50 km | 9,9 km | 358 km |
| idem : Terre / Jupiter | 0,07 / 0,31 km | 1,5 / 29 km | 15 / 231 km |
| idem : Cérès / Vesta | 1,1 / 0,97 km | 160 / 51 km | 2 900 / 5 700 km |
| (c2) Semi-actifs contre actifs : corps R1 | ≤ 2 × 10⁻⁶ km | ≤ 1,5 × 10⁻⁴ km | ≤ 8 m (Vesta : 1,9 km) |
| (c2) idem : corps synthétiques eux-mêmes | médiane 1,1 km | médiane 56 km, max 1 300 km | médiane 2 300 km, max 27 000 km |
| (c1) Masses-tests de ceinture insensibles aux synthétiques : médiane / 99ᵉ centile / max | 1,0 / 5,6 / 32 km | 60 / 480 / 1 370 km | 2 200 / 22 000 / 58 000 km (¹) |

(¹) À + 100 ans, valeur du run semi-actif : dans REBOUND, les masses-tests y sont au-delà de `N_active` et ne
ressentent pas non plus les corps synthétiques ; les deux runs donnent des écarts identiques à + 1 et + 10 ans.

Lecture :
- Les corps synthétiques **ne sont pas négligeables** pour les planètes : Mars dépasse `TOL-01` (100 km) à + 100 ans.
  Les rétrograder en masses-tests changerait la physique de la scène de façon visible (comme retirer la ceinture
  d'astéroïdes réelle, que DE440 modélise avec 343 corps, Park et al. 2021).
- **c2 (semi-actifs) est physiquement neutre pour les corps R1** (≤ 8 m, sauf Vesta 1,9 km à 100 ans) : seules les
  trajectoires des corps synthétiques entre eux changent, et elles sont synthétiques.
- c1 change les trajectoires des masses-tests au-delà de `TOL-05` (99ᵉ centile 5,6 km à + 1 an, 480 km à + 10 ans),
  comme la piste (a) : ce n'est pas neutre physiquement ; acceptable seulement comme choix de définition du banc.
- `bench` est un **test de charge** défini par la spec 001 (« 300 corps massifs ») ; le transformer (c1, c2) change
  ce qu'il mesure. **Décision owner** : (i) garder `bench` tel quel (coût massif ~1,1 s/an sur un cœur, d'après le
  micro-banc CA-31 : 187 M paires/s ; échec probable de CA-24 en TypeScript → go conditionnel, D19) ; (ii) adopter
  c2 (physiquement neutre pour les corps R1) ; (iii) c1 + c2. Recommandation de l'astrophysicist : (ii) si l'owner
  veut que `bench` reflète la future scène R1.1 de petits corps ; sinon (i).

## 6. Expériences (2026-10-12)

Scripts locaux non versionnés (consigne de la tâche : écriture limitée à `docs/physics/`) ; à verser dans
`tools/physics-lab/`. Données : `public/data/perf/scene-r1.json` et `scene-bench.json` (commit aee03e9).

| # | Expérience | Configuration |
|---|---|---|
| E1 | Modèle de comptage des sous-pas | Python/numpy ; orbites képlériennes héliocentriques issues de l'état `r1` (10⁴ masses-tests, 13 corps) ; PRS23 analytique ; blocs ou pas libres ; limiteur (§ 2.5) ; 10 ans. Résultat à `dt_max` 32 j, blocs, limiteur : ceinture 12,98, Kuiper 11,5 sous-pas/an ; total 126 812 /an. À 64 j : 110 959 (blocs), 81 157 (libres) |
| E2 | Chemin masse-test sur Kepler | `ParticleShard` de Pandora (aee03e9), Soleil fixe, un seul « pas massif » de 100 ans (pas naturels) ; copie locale instrumentée pour les seuils du correcteur. Kepler e = 0,2, a = 2,5 au, 100 ans, ε = 10⁻⁹ : erreur finale 0,09 m, sortie dense max 0,12 m sur la dernière orbite ; 3,5 itérations par pas en moyenne (25,8 évaluations) |
| E3 | Découplé contre aligné | Trajectoire massive `r1` par `Ias15Integrator` de Pandora (Newton + 1PN, 100 ans) ; masses-tests 0–199 (ceinture) et 8000–8049 (Kuiper) de `r1` ; schéma aligné = `ParticleShard` du dépôt ; schéma découplé = copie locale (nœuds lus dans le polynôme englobant, blocs ou pas libres, limiteur) ; coupes à + 1 et + 10 ans incluses ; écarts de position à + 1 / 10 / 100 ans |
| E4 | Variantes de modèle de force | REBOUND 5.2.2 (IAS15, ε = 10⁻⁹, SI, G = 6,6743 × 10⁻¹¹), 14 corps (Newton + 1PN avec réaction sur le Soleil, `additional_forces`), masses-tests de `r1` : 2000 ceinture + 500 Kuiper ; `bench` : 300 corps, 500 + 100 masses-tests. Plancher d'intégration (ε 10⁻¹⁰ contre 10⁻⁹) : ceinture médiane 0,6 m, max 0,19 km à + 100 ans (une rencontre) |
| E5 (2026-10-13) | Attribution des écarts de rencontre de CA-21 | `tools/physics-lab/ca21-encounter-attribution.ts` : rencontres de CA-21 (même plan, graines 1003, 1004, 1008, 1009), chacune **seule** dans `r1`, Pandora ; écart à périastre + 1 an contre A(ε = 10⁻¹¹). Vesta, périastre 0,0010 au, 3,4 km/s : **A(10⁻⁹) 3 481 m**, B(10⁻⁹) 0,72 m, B(10⁻¹¹) 0,72 m (`TOL-35b` : 1 150 m). Cérès, Vesta à 0,004 au, Mars : tous < 0,06 m. Cause : en A, PRS23 est relatif à l'accélération totale (solaire) et le limiteur EF-24 n'agit que si `b_lin < 2 R_cap` (~530 km pour Vesta) ; le pas global (~1,3 j) dépasse la durée de la rencontre (`d/v` ≈ 0,5 j). B, avec le limiteur généralisé, est le plus exact des deux |

## 7. Tolérances et validation du schéma découplé

Aucune valeur de seuil existante n'est modifiée. Ajout : `TOL-37` (à reporter dans `tests/physics/helpers/tolerances.ts`
pour que `tests/physics/tolerances-sync.test.ts` suive). Mise à jour de la seule colonne « Mesuré » de `TOL-35`.

| Test | Adaptation au schéma découplé | Seuil |
|---|---|---|
| CA-21 (D4) : B (et C) contre A, 100 ans | B = schéma découplé (§ 2). Composition imposée des 100 masses-tests : 90 sans rencontre (< 0,01 au), tirées de `r1` (ceinture et Kuiper), dont ≥ 10 croisant l'orbite de Mars (q < 1,67 au) ; 10 en rencontre (périastre < 0,01 au), dont ≥ 3 avec Mars ou la Terre et ≥ 3 avec Cérès, Pallas ou Vesta, chacune avec un pas naturel ≥ 16 j avant l'approche (le limiteur doit agir). Le run inclut une synchronisation dure avec réinitialisation du prédicteur à un instant non aligné (p. ex. modification de la masse de Jupiter à sa propre valeur à T0 + 3,3 ans) | `TOL-35` sans rencontre ; `TOL-35b` avec rencontre (inchangés). **Référence de la classe « rencontre » à corriger** (E5) : A à ε = 10⁻⁹ n'est pas convergé pour le survol d'un petit corps (3,5 km mesurés, au-delà de `TOL-35b`) ; utiliser A à ε = 10⁻¹¹ jusqu'à périastre + 1 an (≤ 1,2 an, coût faible). En B/C, la synchronisation dure avec réinitialisation doit réinitialiser aussi l'intégrateur massif (§ 3), comme en A |
| CA-10, CA-11, CA-12 en modes B/C | La sonde est une masse-test : chemin découplé, pas naturels en blocs. Mesuré sur le chemin masse-test (E2, pas libres, 5 orientations, 1000 P) : e = 0 : 6,8 × 10⁻¹² à 5,0 × 10⁻¹¹ ; e = 0,9 : 1,9 × 10⁻¹⁰ à 1,16 × 10⁻⁹. CA-12 exige des pas négatifs sur le chemin masse-test (§ 2.3) | `TOL-16`, `TOL-17`, `TOL-18` (inchangés) |
| Sortie dense (rendu) | Nouveau | `TOL-37` |
| CA-15 (découpage de l'avance) | Inchangé ; il vérifie aussi que le rendu ne coupe aucun sous-pas de masse-test | Égalité bit à bit |
| CA-22 (D5) | Les tables de positions massives partagées ne doivent dépendre que du niveau, de l'instant de départ et des polynômes, jamais de l'ensemble des masses-tests du fragment | Égalité bit à bit |
| Indépendance (nouveau, proposé à qa) | Faire apparaître, modifier ou supprimer la masse-test P₁ à `t_e` : la trajectoire de P₂ est inchangée | Égalité bit à bit |
| Alerte de comptage (nouveau, proposé, comme CA-16) | Scène `r1`, 1 an : sous-pas par an et par masse-test hors de [10 ; 16], ou évaluations par pas > 30 → revue astrophysicist avant les mesures | Informatif |

## 8. Mise en œuvre native (lot P3, 2026-10-28)

Règles ajoutées par l'implémentation Rust (`sim::testmass`, `world::NBodyRegion`) ; elles précisent le § 3 sans changer
le schéma. Propriétaire de la relecture : `astrophysicist`.

1. **Validation par blocs entiers.** Valider un instant `t` propage toutes les masses-tests jusqu'à la fin du bloc qui
   le contient (une frontière est sa propre fin) ; le massif est produit, par pas naturels jamais coupés, jusqu'à
   couvrir cette fin. L'état interne (sous-pas, `t_M`, anneau) est donc fonction du seul plus grand `t` demandé : ni la
   cadence des demandes, ni le nombre de fragments, ni la taille de l'anneau ne comptent (testé : 1, 2, 3, 7 fragments,
   anneau purgé ou non, avance du massif de 0 à 9 pas, tranches de 11 j, bit à bit). La région alterne production du
   massif et validation d'un bloc à la fois, avec élagage de l'anneau et des états de reprise entre deux blocs : la
   mémoire est bornée par la fenêtre retenue (pic de l'anneau constant de 0,5 à 6 ans, testé), pas par la longueur de
   l'avance ; les bits sont ceux d'une production en un seul tenant (mêmes pas naturels, mêmes blocs).
2. **Ancre.** Les états de la construction sont à l'ancre (nœud Horizons `grid_epoch`) ; le massif est intégré jusqu'à
   `T0` (dernier pas coupé exactement à `T0`), les masses-tests le sont sur les polynômes de ce massif avec une coupe à
   `T0`, puis la grille est ré-ancrée : `t_g = T0` (§ 2.3, ligne « Origine »).
3. **Snapshot.** Pris à l'état commun qui commence le bloc contenant l'instant courant (§ 3, « frontière de fenêtre ») ;
   la région garde un instantané de l'intégrateur massif avant chaque pas de la fenêtre retenue (trois blocs), et
   `restore` rejoue le massif puis les blocs jusqu'à l'instant du snapshot. Le snapshot contient aussi la
   correspondance indice local -> objet (un retrait suivi d'un ajout, à nombre égal, ne la laisse pas intacte) et les
   événements sur masses-tests du bloc (règle 4 : états d'injection `(t_e, x, v)`, retraits), rejoués après la
   propagation du bloc ; restaurer à n'importe quel instant du bloc redonne les mêmes bits qu'avant, événements compris.
4. **Événement sur une masse-test sans coupe** (§ 3, dernière ligne du tableau d'événements) : la nouvelle masse-test part
   de `t_e` avec `b = 0` et le pas d'essai du § 2.3, puis rejoint seule l'état commun ; aucune autre masse-test n'est
   touchée (bit à bit, testé). L'événement est gardé avec le bloc courant : une masse-test ne dépend que de son état à
   `t_e` et de l'anneau, donc le rejeu de l'événement APRÈS la propagation du bloc rend les mêmes bits que son
   application en cours de bloc (c'est ce qui permet le snapshot et la synchronisation dure `hard_sync` juste après un
   événement). Depuis P5a, changer une propriété d'une masse-test (masse, rayon, GM) est accepté : le changement
   n'écrit que le magasin, le propagateur n'en reçoit rien et la trajectoire garde ses bits (EF-03, D55,
   [ADR-0022](../adr/0022-evenements-masses-tests-sans-synchronisation-globale.md)). Ajouter un objet dont la catégorie n'a pas le rôle de
   masse-test reste refusé jusqu'aux lots P5b et P6.
5. **Une masse-test sur la surface d'un corps massif** (limite du limiteur nulle) est une erreur de simulation explicite
   jusqu'au lot P6 (impacts) : sans elle, le niveau le plus profond (1,29 ms) ferait ~2 x 10^9 sous-pas par bloc.
6. **Limiteur, précision.** `e = sqrt(1 + 2 E h^2 / mu^2)` est connue à ~sqrt(epsilon machine) = 10^-8 près pour une orbite
   circulaire (amplification de l'arrondi) ; sans effet sur les marges de coquille (l'ordre de l'au).

Mesures du lot (scène `r1`, 1PN, ε = 10^-9, machine de développement à 12 fils logiques, indicatif, pas la campagne Q3) : 12,4 à 13,2 sous-pas par an et par masse-test,
26,0 à 27,7 évaluations par sous-pas, 262 à 274 ns par évaluation ; 10^4 masses-tests : 0,85 s par an simulé avec un
fragment, 0,60 / 0,40 / 0,31 s avec 2 / 4 / 6 ; massif seul 13 ms par an (304 pas, 44 µs par pas, anneau compris).

### 8.1 Revue de l'astrophysicist (2026-10-29)

Relecture du code (`sim::testmass` : `blocks`, `ring`, `encounter`, `particle`, `propagator` ; `sim::forces`,
`sim::constants` ; `world::region::{nbody, testmass_start}`) et des tests `p3_*`, tous relancés en release (résultats
reproduits à l'identique). **Les six règles ci-dessus et la règle de rétropropagation de
[masses-tests-donnees.md](masses-tests-donnees.md) (ligne « Propagation à T0 ») sont physiquement correctes.**

| Règle | Verdict | Précision |
|---|---|---|
| 1. Blocs entiers | Correcte | Le massif n'est coupé que par T0 ou une synchronisation dure : EF-03 et ADR-0009 règle 9 tiennent par construction |
| 2. Ancre | Correcte | Pas de réinitialisation des prédicteurs à T0 : la force y est continue (seule la coupe est exigée) |
| 3. Snapshot | Correcte | Rejouer un événement de masse-test après la propagation du bloc est exact : la masse-test ne dépend que de `(t_e, x, v)` et de l'anneau |
| 4. Événement sans coupe | Correcte | C'est le § 3. **Écart de rédaction** : ADR-0009 règle 6 (« toutes les masses-tests terminent un pas en t_e ») ne vaut que pour un événement qui touche le champ massif ; appliquée à un événement de masse-test, elle romprait l'indépendance du § 7. À préciser dans l'ADR (solution-architect) |
| 5. Surface = erreur | Correcte jusqu'à P6 | 2 × 10⁹ sous-pas par bloc confirmé (32 j / 1,29 ms). Le limiteur exclut le primaire : une masse-test qui entre dans le Soleil n'est pas signalée ; à couvrir en P6 (EF-24 inclut le primaire) |
| 6. Précision du limiteur | Correcte | Erreur sur `q`, `Q` ~10⁻⁸ a, soit ≤ 1,5 km à 1 au, contre une marge ≥ 0,01 au = 1,5 × 10⁶ km |
| Rétropropagation (données) | Correcte | Cas « époque antérieure à l'ancre » : à l'ancre, le massif de la propagation diffère de celui de la scène par l'erreur de propagation massive du § 3.3 de masses-tests-donnees.md (planètes ≤ 0,16 km, Lune ≤ 12,2 km sur 183 j). Hors fenêtre de rencontre (> 0,05 au), l'effet de marée sur une masse-test est ≤ ~10⁻¹³ m s⁻² (Lune, 12 km, 0,05 au) : négligeable devant `TOL-38`/`TOL-40`. Cas symétrique pour la rétropropagation |

Force et constantes : le 1PN d'une masse-test est la même fonction que celui des corps massifs (IERS TN36 éq. 10.12,
β = γ = 1, `r` et `v` relatifs au primaire lus dans le polynôme, sans réaction : la masse-test n'a pas de masse) ;
cohérent avec [modele-dynamique.md](modele-dynamique.md). Les constantes ajoutées sont des paramètres du schéma qui
renvoient à ce fichier (§ 2.3 à 2.5) ou au cœur IAS15 ; seul `3 R_H` reste **NON VÉRIFIÉ** en source primaire (formule
`R_H = a (μ_j / 3μ☉)^{1/3}` concordante dans plusieurs articles qui citent Murray & Dermott 1999 ; c'est un choix de marge,
pas une constante physique).

Mesures reproduites (release, 2026-10-29) : `TOL-16` 1,69 × 10⁻¹¹ ; `TOL-17` 2,61 × 10⁻¹⁰ ; `TOL-18` 1,09 × 10⁻¹³ ;
`TOL-37` 0,088 m ; `TOL-35` 1,10 m à + 100 ans (40 masses-tests), 1,01 m à + 20 ans avec synchronisation dure ;
`TOL-35b` ≤ 0,027 m (7 rencontres) ; `TOL-40` 0,80 km (3122, arrière, 365 j) ; comptage 13,16 sous-pas par an et par
masse-test, 27,7 évaluations par sous-pas (alerte du § 7 non déclenchée).

Réserves (non bloquantes pour le code, à lever avant de déclarer CA-26 prouvé) :

1. **`TOL-35b` : le cas que le limiteur doit résoudre n'est pas exercé.** Les 7 masses-tests partent à 0,05 au du corps
   (17 à 29 j avant le périastre), avec le pas d'essai (~3 à 5 j) : aucune n'est au pas naturel ≥ 16 j avant l'approche,
   condition du § 7 (« le limiteur doit agir »). Le repliement d'une rencontre dans un sous-pas de 32 j, cause des 91 km
   mesurés sans limiteur (§ 2.5), n'est donc pas testé. Correction : obtenir l'état de départ en rétropropageant l'état
   d'approche d'au moins 3 blocs (96 j) par le chemin masse-test (pas négatifs, CA-12 ; le générateur n'a pas à être
   indépendant, seule la référence A(ε = 10⁻¹¹) l'est), vérifier que le pas avant l'approche est ≥ 16 j (statistique
   `max_substep_s`),    et ajouter le cas critique d'E5 (Vesta, périastre ≈ 0,0010 au, 3,4 km/s).
   **Levée (P3, 2026-10-29).** `p3_testmass_scheme` : départ remonté de 128 j (4 blocs) par `propagate_back_to` depuis
   l'état d'approche à 0,05 au, huit rencontres dont le cas critique ; le pas naturel est lu comme le plus long sous-pas
   (`max_substep_s`) de la croisière `[T0, T0 + 96 j]`, soit jusqu'à 32 j avant l'état d'approche, et vaut 16 j (32 j
   pour Cérès et Pallas) pour les huit (les graines de Mars et de la Terre ont été choisies pour cela : un départ
   rétropropagé donne 4 à 8 j pour la moitié des graines, la dynamique héliocentrique de Mars et de la Terre limitant le
   pas). Écart B − A(ε = 10⁻¹¹) à périapse + 1 an : 0,001 à 0,436 m (Vesta, 0,00111 au) pour des seuils de 1,17 à 1,74 km.
   Le « pas naturel » est le plus long sous-pas sur [T0, T0 + 96 j] et vaut exactement 16 j pour 6 cas sur 8 (32 j pour
   Cérès et Pallas) ; les graines de Mars et de la Terre ont été retenues parmi un balayage de 40 (six graines écartées,
   mesurées : 0,003 à 0,75 m, [tolerances.md](tolerances.md), TOL-35b). Le contrôle de mutation ne prouve le limiteur
   indispensable que pour le cas critique Vesta E5, pas pour les sept autres.
   Contrôle de mutation permanent (`without_the_encounter_limiter_the_critical_case_exceeds_the_tolerance`) : avec
   `limiter_eta` démesuré, le cas Vesta donne 1 070 929 m (plus petit sous-pas 4 j) > seuil.
2. **`TOL-39` non vérifiable** (levée le 2026-10-29 : l'index porte désormais A1, A2, A3, AMRAT, DT, ALN, NK, NM, NN, R0 ;
   `stored_epochs_close_forward_and_backward` asserte la borne, voir [tolerances.md](tolerances.md)) : voir [masses-tests-donnees.md](masses-tests-donnees.md) (ligne « Propagation à T0 ») et
   [tolerances.md](tolerances.md).
