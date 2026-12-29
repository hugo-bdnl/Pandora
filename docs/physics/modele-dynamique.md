# Modèle dynamique

_Version : 2026-10-11, complété le 2026-10-23 (indice du primaire dans `sim`, lot P1) et le 2026-11-04 (événements sur un corps massif, lot P5b ; bornes de GM, décisions O-1 et D55) et le 2026-11-11 (lot P6 : confirmation d'un contact après la coupe, domaine du tir visé, questions A1 et A4) et le 2026-12-02 (lot 1f d'E1.2 : tir visé sur une planète aplatie ou sur une lune, bac à sable avec J2, figure et 1PN ; passes 2 et 3 : limiteur de rencontre d'un sous-système, contacts internes, oracle de la chute de Titan ; passe 4 : couverture des sous-systèmes par pas naturels avant la coupe d'un contact en attente) et le 2026-12-03 (passe 5 : pas naturel non refait, entrées de Roche sur le polynôme coupé, limiteur massif au rayon équatorial, tir massif accepté sur une planète aplatie). Décisions d'entrée (non rediscutées) : Newton N-corps + correction 1PN du Soleil, IAS15 par défaut
derrière l'interface `Integrator` (ADR-0002, ENF-10), détection de collision continue, événements appliqués entre deux
pas (ADR-0005), SI float64, TDB, ICRF barycentrique (ADR-0003)._

## Équations du mouvement

Notation : corps massifs `j = 0…N−1` (index 0 = Soleil tant qu'il existe), masses-tests `k`. `μ_j = GM_j` (m³ s⁻²).
`r_ij = r_j − r_i`.

### Terme newtonien (corps massifs)

$$\ddot{\mathbf r}_i^{\,N} = \sum_{j \ne i} \mu_j \frac{\mathbf r_j - \mathbf r_i}{|\mathbf r_j - \mathbf r_i|^3}$$

- Somme directe O(N²), **sans adoucissement** (pas de softening : les rencontres serrées finissent en collision).
- Accumulation par paires `i < j` : on calcule `d = r_j − r_i`, `s = 1/|d|³`, puis `a_i += μ_j s d`, `a_j −= μ_i s d`.
  L'ordre des paires est fixé par l'index (déterminisme).

### Correction post-newtonienne (1PN) du Soleil

Terme de Schwarzschild (champ du Soleil, coordonnées harmoniques), appliqué à chaque corps `i ≠ 0`, massif ou masse-test,
avec `r = r_i − r_0`, `v = v_i − v_0` (position et vitesse **héliocentriques**), `r = |r|` :

$$\Delta\ddot{\mathbf r}_i = \frac{\mu_\odot}{c^2 r^3}\left[\left(2(\beta+\gamma)\frac{\mu_\odot}{r} - \gamma\, v^2\right)\mathbf r + 2(1+\gamma)(\mathbf r\cdot\mathbf v)\,\mathbf v\right], \qquad \beta=\gamma=1$$

soit, en relativité générale : `Δa = μ☉/(c² r³) · [ (4 μ☉/r − v²) r + 4 (r·v) v ]`.

- **Source** : IERS Conventions 2010 (Petit & Luzum, IERS TN 36), éq. 10.12, première ligne (terme de Schwarzschild),
  p. 155, https://iers-conventions.obspm.fr/content/chapter10/tn36_c10.pdf — vérifiée le 2026-10-11 ; le terme y est
  écrit pour un satellite terrestre, la forme est celle de tout corps test dans le champ d'une masse centrale.
- **Réaction sur le Soleil** (choix du projet) : `a_0 −= Σ_i (μ_i/μ☉) Δa_i` sur les **corps massifs** seulement. Ce choix
  conserve exactement la quantité de mouvement newtonienne totale `Σ μ_i v_i` (le barycentre ne dérive pas). Effet sur
  le Soleil ~ (m_Jupiter/M☉) × |Δa| ≈ 10⁻³ |Δa|, négligeable.
- **Ce que le terme ignore** : termes 1PN planète–planète et effets du mouvement du Soleil (équations EIH complètes de
  DE440), Lense–Thirring, de Sitter. Mesuré le 2026-10-11 : avec ce seul terme, l'écart aux éphémérides reste de
  l'ordre du kilomètre à 10 ans pour les planètes telluriques ([validation.md](validation.md#résultats-du-banc-préliminaire-2026-10-11)).
- **Contrôle analytique** : précession du périhélie par orbite `Δϖ = 6π μ☉ / (c² a (1 − e²))` (Will 2014, Living Rev.
  Relativ. 17:4, éq. 64 avec β = γ = 1, terme de masse réduite négligé), 42,98 ″/siècle pour Mercure (même source, éq. 65).
  Reproduit à 4 × 10⁻⁶ près le 2026-10-11 (REBOUND IAS15 + ce terme, Soleil–Mercure, 100 ans).
- **Domaine de validité** : champ faible et vitesses lentes, `μ☉/(c² r) ≪ 1` et `v²/c² ≪ 1` (erreur relative du
  terme omis d'ordre (v/c)⁴). Avertissement « hors domaine 1PN » si `max(μ☉/(c² r), v²/c²) > 10⁻³` pour un corps
  (seuil proposé par l'astrophysicist, pas tiré d'une publication). Cas réel le plus fort : Mercure, ~2,5 × 10⁻⁸.
- **Corps qui porte le terme** : le corps « étoile primaire » (le Soleil, id stable). S'il est supprimé (EF-20), le terme
  est désactivé. S'il fusionne, le corps résultant reste la primaire. Une seconde étoile créée (EF-21) ne reçoit pas de
  terme 1PN (limite R1, documentée dans l'UI).
- **Indice du primaire dans `sim` (règle du 2026-10-23, lot P1, astrophysicist)** : `sim` lit le primaire à l'indice 0
  (`PRIMARY_BODY_INDEX`) ; l'état ne porte pas d'identifiant. Physiquement équivalent à la règle « id stable » ci-dessus
  tant que les règles suivantes sont tenues par les appelants :
  1. `world` (P7) place l'étoile primaire (id stable) à l'indice 0 à **chaque** `reset` ; jamais de primaire déduit
     de « le plus massif », jamais de réordonnancement silencieux. Un fichier de scène avec `primaryIndex ≠ 0` est
     refusé (comportement de `sim-cli`, à garder).
  2. Suppression du primaire (EF-20) : `world` passe `solar_1pn = false` **avant** le `reset`. Le garde de `sim`
     (`PrimaryWithoutMass`, refus si 1PN actif et `!(GM_0 > 0)`) ne le détecte pas : le corps suivant (Mercure) prendrait
     l'indice 0 avec un GM > 0 et porterait à tort le terme, en coordonnées « mercuriocentriques ».
  3. Fusion avec le primaire (P6) : le corps résultant reste à l'indice 0. Une seconde étoile (EF-21) va à un indice > 0.
  4. Masses-tests (P3) : jamais dans l'état massif passé au noyau de force. Leur terme 1PN utilise `r`, `v` relatifs à
     l'état du corps 0 lu sur la même sortie dense que la gravité newtonienne ; aucune réaction sur le primaire (le code
     de réaction somme `μ_i/μ_0` sur **tous** les corps de l'état : une masse-test de GM > 0 qui y serait placée
     fausserait la conservation de `Σ μ_i v_i`). Une masse-test n'est jamais à l'indice 0.
  5. Tout état importé (snapshot exporté, EF-31) repasse par la même validation que `reset`.
  6. Domaine : refus seulement si `!(GM_0 > 0)` (déjà en place). Avertissement (non bloquant, seuil proposé par
     l'astrophysicist, pas tiré d'une publication) si `max_i μ_i / μ_0 > 10⁻²` : les termes EIH omis, d'ordre
     `μ_i/(c² r)`, ne sont plus petits devant le terme gardé ; l'erreur absolue reste d'ordre `v²/c²` de l'accélération
     newtonienne. S'ajoute à l'avertissement `max(μ☉/(c² r), v²/c²) > 10⁻³` ci-dessus.

### Masses-tests

$$\ddot{\mathbf r}_k = \sum_{j} \mu_j \frac{\mathbf r_j - \mathbf r_k}{|\mathbf r_j - \mathbf r_k|^3} + \Delta\ddot{\mathbf r}_k^{\,1PN}$$

- Une masse-test subit la gravité des corps massifs et le terme 1PN du Soleil, sans réaction : elle n'apparaît jamais
  dans l'accélération d'un corps massif. Elle porte une masse (`gmM3PerS2` > 0) utilisée **uniquement** pour les impacts.
  À partir de P5/P6, ce GM est lu de l'index des masses-tests (`gm_m3_per_s2`, [masses-tests-donnees.md § 2.2](masses-tests-donnees.md#22-masse-dune-masse-test-impacts-seulement-ef-25)) ;
  P6 devra refuser une fusion EF-25 sans GM. Dans l'échantillon de 18 objets, seul 433 Eros a un GM (446 300 m³ s⁻²,
  SBDB, `data/testmasses/index.json`) ; la masse estimée des autres objets dépend du point ouvert O-3 du même fichier.
- Masses-tests entre elles : aucune interaction, aucune collision.
- **EF-03 dépend de la stratégie de propagation** (ADR-0008, point ouvert P4) — correction du 2026-10-11 :

| Stratégie (ADR-0008) | EF-03 bit-identique ? | Pourquoi |
|---|---|---|
| A. Masses-tests dans l'IAS15 global | **Non** | Trois quantités globales dépendent des masses-tests : le `min_p τ_p` du critère PRS23, l'estimateur de convergence `max_i |δb_6,i| / max_i |y''_i|`, et le limiteur de rencontre. Ajouter, retirer ou changer une masse-test change la suite des pas, donc les trajectoires massives au niveau de l'arrondi. Pour rétablir l'identité, il faudrait exclure les masses-tests de ces trois contrôles : leur précision ne serait plus contrôlée et la garantie de détection d'EF-24 serait perdue. **Non recommandé.** |
| B / C. Propagation à part, sur la sortie dense de chaque pas massif accepté | **Oui, par construction**, tant que la masse-test ne percute aucun corps massif | Les corps massifs sont intégrés sans aucune donnée des masses-tests ; le pas massif ne dépend que des corps massifs. Un impact fusionne la masse-test dans le corps percuté (EF-25) et modifie donc sa trajectoire, ce qui est voulu |

- **Formulation recommandée pour EF-03** : « Étant donné une masse-test qui ne percute aucun corps massif pendant
  l'intervalle simulé, quand on l'ajoute, la supprime ou change sa masse, alors les trajectoires des corps massifs sont
  bit-identiques à celles obtenues sans elle (propagation séparée des masses-tests, ADR-0008 B/C). » Si l'option A
  était retenue, EF-03 devrait devenir : « … écart de position des corps massifs ≤ `TOL-36` », et ne serait plus un test
  d'identité bit à bit.

#### Validité de la propagation séparée (ADR-0008 B/C) : exigences et réserves

1. **Schéma de la masse-test** : IAS15 mono-particule (mêmes ε, PRS23, itération et sommation compensée), avec son
   propre pas. Les positions et vitesses des corps massifs (vitesse du Soleil comprise, pour le terme 1PN) sont lues à un
   instant quelconque du pas massif par la sortie dense (Rein & Spiegel 2015, éq. 6–7). **Remplacé le 2026-10-12
   (D21)** : les sous-pas ne sont plus alignés sur les fins de pas massifs ; pas par blocs dyadiques, lecture du
   polynôme massif qui contient chaque nœud, `dt_max` = 32 j, limiteur de rencontre généralisé et points de
   synchronisation : [masses-tests-pas-decouples.md](masses-tests-pas-decouples.md).
2. **Précision de l'interpolation** : la sortie dense hérite de l'erreur locale du pas massif, de l'ordre de
   `ε · |a| · dt²`, soit ~0,07 m pour la Terre avec `dt` ≈ 1,3 j (estimation de l'astrophysicist, à mesurer par le
   test D4). C'est négligeable devant les rayons et les tolérances Horizons. Mais B ne reproduit pas A bit à bit : une
   rencontre proche amplifie les écarts. Le test D4 compare donc à tolérance (`TOL-35`), pas à l'identité.
   `TOL-35` compare deux schémas numériques (propagation séparée contre IAS15 global), pas Pandora à Horizons : seuil
   1 km à + 100 ans, mesuré 1,10 m (natif, P3, [tolerances.md](tolerances.md)).
3. **Rencontres proches** : le limiteur de pas et le test dans le pas d'EF-24 s'appliquent au **sous-pas de la
   masse-test**, avec les positions massives interpolées ; avec les pas découplés, le limiteur est étendu à tous les
   corps candidats ([masses-tests-pas-decouples.md § 2.5](masses-tests-pas-decouples.md#25-rencontres-proches--limiteur-de-rencontre-généralisé-obligatoire)). Le pas massif n'est pas réduit, et la sortie dense reste
   valable puisque la trajectoire massive est lisse sur le pas. Le seul domaine non couvert est une masse-test très proche
   de deux corps massifs en rencontre mutuelle serrée ; la trajectoire massive y est alors contrôlée par IAS15.
4. **Impact masse-test → corps massif** :
   - le contact est détecté sur le polynôme ;
   - le pas massif est rejeté puis refait avec `stepTo(t_c)` ;
   - **toutes** les masses-tests de l'intervalle sont repropagées sur ce nouveau polynôme, qui diffère de l'ancien à
     l'arrondi près ;
   - le contact est **redétecté** : `t_c` peut bouger légèrement, et un contact rasant peut disparaître ou apparaître ;
   - on itère jusqu'à stabilité, en retenant le contact le plus précoce, départagé par `(t_c, bodyId)`.

   Le procédé reste déterministe. Il est coûteux s'il y a beaucoup d'impacts, mais ceux-ci sont rares.
5. Les masses-tests n'interagissent qu'avec des corps massifs ; aucune donnée ne remonte vers l'intégrateur massif
   hors des impacts.

### Lunes, sous-systèmes et aplatissement (E1.2)

À partir d'E1.2 (D99 à D111, ADR-0029), les équations ci-dessus sont celles du **global** (Soleil, planètes telluriques, Lune,
Cérès, Pallas, Vesta, Mars au corps 499, barycentres des 5 systèmes à lunes), complétées par le **J2 terrestre** sur la Lune et par
le zonal des corps aplatis du global à moins de leur rayon d'application. Chaque système à lunes est intégré à part, dans son
repère barycentrique, forcé en sens unique par le global : équations, conditions initiales, règle P-B des masses-tests, critères
de rupture et dissolution dans [lunes-et-aplatissement.md](lunes-et-aplatissement.md) ; ombres dans
[ombres-eclipses.md](ombres-eclipses.md) ; `dt_max` après un événement (D61 révisée par D110) dans
[evenements-corps-massifs.md § 6.3](evenements-corps-massifs.md#63-dt_max-après-un-événement).

## Intégrateur IAS15

**Référence d'implémentation** : Rein & Spiegel 2015, MNRAS 446:1424, arXiv:1409.4779 (schéma, itération, contrôle du
pas, sommation compensée) ; Everhart 1985 (coefficients de Gauss–Radau) ; Pham, Rein & Spiegel 2024, Open Journal of
Astrophysics 7, doi:10.21105/astro.2401.02849, arXiv:2401.02849 (critère de pas). **Implémentation « en salle blanche »** :
écrire le code à partir des articles ; ne pas traduire le code de REBOUND (GPL, ADR-0002), qui ne sert que d'oracle.

### Schéma

- Développement de l'accélération sur le pas : `y''(h) = a_0 + b_0 h + b_1 h² + … + b_6 h⁷`, `h ∈ [0, 1]`, `t = t_0 + h·dt`.
  Positions et vitesses par intégration analytique de ce polynôme (Rein & Spiegel 2015, éq. 6–7).
- 8 évaluations de force aux nœuds de Gauss–Radau (ordre 15). Nœuds `h_n` (racines de `P₇(x) + P₈(x)` sur [−1, 1],
  ramenées par `h = (x + 1)/2`), recalculés indépendamment le 2026-10-11 en précision 40 chiffres (mpmath) ;
  accord avec les 4 chiffres de Rein & Spiegel 2015 (note 4) :

| n | h_n |
|---|---|
| 0 | 0 |
| 1 | 0,056 262 560 536 922 146 465 652 191 032 |
| 2 | 0,180 240 691 736 892 364 987 579 942 809 |
| 3 | 0,352 624 717 113 169 637 373 907 770 171 |
| 4 | 0,547 153 626 330 555 383 001 448 557 652 |
| 5 | 0,734 210 177 215 410 531 523 210 608 307 |
| 6 | 0,885 320 946 839 095 768 090 359 762 932 |
| 7 | 0,977 520 613 561 287 501 891 174 500 429 |

  Les autres coefficients (conversion g ↔ b, intégration) se déduisent de ces nœuds par l'algèbre de Rein & Spiegel
  2015 §2 et Everhart 1985 ; physics-dev les calcule (script de génération versionné) et ne les recopie pas d'un code tiers.
- **Prédicteur–correcteur** : itérer jusqu'à `max_i|δb_6,i| / max_i|y''_i| < 10⁻¹⁶` (estimateur « global », éq. 8), ou
  arrêt si la suite oscille ; **12 itérations au maximum** (Rein & Spiegel 2015, §2.2). Au premier pas, `b = 0` ;
  ensuite, prédiction des `b` à partir du pas précédent avec correction `e_k`.
- **Recalcul de b en fin de passe** : à la fin de chaque passe du correcteur, `b_j = Σ_k c_jk g_k` est recalculé à
  partir des sept `g_k` de la passe. La mise à jour incrémentale `b += δg·c` conserve `b − C g` ; or l'estimation
  initiale (`g = D b` en double, avec C·D ≠ I à 10⁻¹⁶ près, les coefficients étant arrondis) laisse un résidu
  ~10⁻¹⁶ |b|, cohérent d'un pas à l'autre sur une orbite circulaire, d'où une dérive de phase quadratique. Mesuré le
  2026-10-12 (Kepler e = 0, 1000 P, 5 orientations du plan) : 1,2 × 10⁻¹² à 1,25 × 10⁻¹¹ avec recalcul,
  2,5 × 10⁻¹¹ à 1,1 × 10⁻¹⁰ sans. Le point fixe et l'estimateur de convergence (b₆ = g₇, car c₆₆ = 1) sont inchangés ;
  coût négligeable (itérations moyennes inchangées à 0,3 % près). S'applique aussi à l'IAS15 mono-particule (B/C).
- **Sommation compensée** (Kahan) pour toutes les mises à jour de position et de vitesse, en fin de pas et aux
  sous-pas (Rein & Spiegel 2015, §3.2) : indispensable pour que l'erreur d'arrondi suive la loi de Brouwer. Le projet
  l'étend **au temps** `t` (ajout de l'astrophysicist : `t` atteint ~3 × 10⁹ s, où le pas de 10⁵ s perd 5 chiffres).

### Contrôle du pas (critère PRS23, défaut)

Après un pas `dt` accepté, pour chaque particule `p` (corps massif ou masse-test) dont l'accélération initiale est finie
et non nulle, on évalue en fin de pas les dérivées du polynôme (dérivation directe de `y''(h)` ci-dessus, en h = 1) :

- `y⁽²⁾ = a_0 + b_0 + b_1 + b_2 + b_3 + b_4 + b_5 + b_6`
- `y⁽³⁾·dt = b_0 + 2b_1 + 3b_2 + 4b_3 + 5b_4 + 6b_5 + 7b_6`
- `y⁽⁴⁾·dt² = 2b_1 + 6b_2 + 12b_3 + 20b_4 + 30b_5 + 42b_6`

puis `τ_p² = 2|y⁽²⁾|² / (|y⁽³⁾|² + |y⁽²⁾||y⁽⁴⁾|)` (normes euclidiennes par particule ; Pham et al. 2024, éq. 15–16) et

$$dt_{\text{new}} = (7!\;\varepsilon)^{1/7}\, \min_p \tau_p, \qquad \varepsilon = 10^{-9}$$

(Pham et al. 2024, éq. 17 ; ε par défaut = 10⁻⁹, Rein & Spiegel 2015 §3.6 et Pham et al. 2024 §5).

- **Rejet** si `dt_new < 0,25 · dt` : le pas est refait avec `dt_new`. **Croissance bornée** : `dt_new ≤ dt / 0,25`
  (facteur de sécurité 0,25, Pham et al. 2024 note 4).
- **Pas maximal** `dt_max` = 1 année julienne (option `dtMaxS`). Quand aucune particule n'a d'accélération non nulle
  (corps massif seul, modes B/C), PRS23 ne fournit aucune échelle et le pas croîtrait ×4 par pas jusqu'au débordement.
  Le plafond ne s'applique que si l'orbite la plus courte de la scène dépasse ~36 ans (~36 pas par orbite à
  ε = 10⁻⁹, facteur `(7! ε)^{1/7}` = 0,175) ; sans effet sur R1 (pas ~1,3 j). Un plafond ne fait que réduire le pas :
  il ne dégrade pas la précision. `dt_max` doit être identique à la reprise d'un snapshot : il fait partie de l'état
  de reprise (§ Snapshots et reprise, ajout du 2026-10-20 ; réserve du 2026-10-12 levée côté physique).
- Pas initial : `dt_init = 0,01 j` (proposition) ; il est corrigé dès le premier pas.
- Mesure du 2026-10-11 (REBOUND 5.2.2, mêmes réglages, 14 corps R1, 100 ans) : **~286 pas par an** (pas moyen
  ~1,3 j, imposé par la Lune) ; l'erreur d'intégration reste ~1 m sur 100 ans pour ε de 10⁻⁷ à 10⁻¹⁰ (148 à 398
  pas/an). L'erreur dominante est donc l'erreur de modèle, pas l'intégrateur. Relâcher ε à 10⁻⁷ est une option de
  performance mesurée, à décider après le prototype (ENF-05) ; la valeur par défaut reste 10⁻⁹.

### Interface `Integrator` (exigences physiques)

- `step()` avance d'un pas adaptatif ; `stepTo(tTdbS)` avance exactement jusqu'à `t` en raccourcissant le dernier pas.
- `stepTo` n'est appelé **que** pour un instant d'événement ou de contact (jamais pour l'horloge de rendu, voir Déterminisme).
- L'état interne restaurable comprend : `t` et son résidu de sommation compensée, positions, vitesses et leurs résidus,
  `dt` du prochain pas, coefficients `b`, `e` (et `br`, `er` si utilisés), compteur de pas, indicateur « premier pas ».
- Un second intégrateur de test (ex. leapfrog d'ordre 2 à pas fixe) doit passer les tests de Kepler avec ses propres
  tolérances (ENF-10).

## Détection de collision continue (EF-24)

Paires testées : massif–massif et masse-test–massif. Avec ADR-0008 B/C, les étapes 1 à 3 s'appliquent aux paires
masse-test–massif **dans le sous-pas de la masse-test** (positions massives interpolées), jamais au pas massif ; pour les masses-tests, le limiteur de l'étape 1 est remplacé par le limiteur généralisé de [masses-tests-pas-decouples.md § 2.5](masses-tests-pas-decouples.md#25-rencontres-proches--limiteur-de-rencontre-généralisé-obligatoire), qui le contient. Contact quand `|r_i(t) − r_j(t)| ≤ R_i + R_j` (sphères, rayons
moyens). Trois éléments, tous obligatoires :

1. **Limiteur de pas de rencontre** (avant chaque pas). Pour chaque paire en approche (`d·v < 0`, avec `d = r_j − r_i`,
   `v = v_j − v_i`) :
   - paramètre d'impact linéaire `b_lin = |d × v| / |v|`, temps d'approche `t_ca = −(d·v)/|v|²` ;
   - rayon de capture gravitationnelle `R_cap = (R_i + R_j) √(1 + v_esc,ij² / |v|²)`, avec
     `v_esc,ij² = 2(μ_i + μ_j)/(R_i + R_j)` (focalisation gravitationnelle à deux corps : conservation de l'énergie et du
     moment cinétique entre l'infini et le contact rasant) ;
   - si `b_lin < 2 R_cap`, imposer `dt ≤ max( 0,5 (|d| − R_i − R_j)/|v| , dt_min )` avec `dt_min = 1 ms`.
   Effet : un impacteur rapide ne franchit jamais plus de la moitié de l'espace restant en un pas ; le nombre de pas
   ajoutés croît comme log₂(|d| / R) par rencontre.
2. **Test intra-pas** (après chaque pas accepté). Pour chaque paire candidate (même critère `b_lin < 2 R_cap` évalué en
   début de pas, ou distance minimale aux extrémités < 2 (R_i + R_j)), évaluer la distance sur le pas avec la **sortie
   dense IAS15** (positions par le polynôme du pas, Rein & Spiegel 2015 éq. 6), échantillonnée en 16 points uniformes en h
   puis raffinée (section dorée) autour du minimum. Contact si `d_min ≤ R_i + R_j`.
3. **Localisation et coupe**. Premier instant de contact `t_c` par bissection sur `f(h) = |r_ij(h)| − (R_i + R_j)` entre
   le dernier échantillon sans contact et le premier avec contact, jusqu'à `|Δt| ≤ 10⁻⁶ s` ou `|f| ≤ 10⁻⁹ (R_i + R_j)`.
   Puis **rejeter le pas** et réintégrer depuis son début avec `stepTo(t_c)` : l'état au contact est une vraie sortie de
   l'intégrateur (même règle que EF-14). L'événement « impact » (ADR-0005) est alors appliqué à `t_c`.

- Plusieurs contacts dans le même pas : traiter le plus précoce, puis reprendre (les autres sont re-détectés).
- La détection ne dépend ni de la vitesse du temps ni du rendu, puisque la suite des pas n'en dépend pas.
- Ce que la détection ignore : formes non sphériques, rotation, atmosphère (le contact est au rayon moyen solide ou au
  niveau 1 bar pour les planètes géantes, à la photosphère pour le Soleil).

### Confirmation d'un contact après la coupe (lot P6, question A1, 2026-11-11)

Règle 5 d'ADR-0009 précisée par ADR-0023 point 2. **Verdict : confirmé** (les trois valeurs). Seule la justification
de la marge de 1 m change : elle ne vient pas de `TOL-37`.

| Élément | Valeur retenue | Justification |
|---|---|---|
| Critère de confirmation à `t_c` | `d_exact(t_c) ≤ (R_i + R_j)(1 + 10⁻⁹) + 1 m` | Voir ci-dessous. Une paire au-delà « disparaît » : la simulation repart de la coupe sans impact |
| Contact antérieur retenu | s'il précède `t_c` de plus de `10⁻⁶ s` (`CONTACT_TIME_TOLERANCE_S`) | Égal à la tolérance de la bissection, voir ci-dessous |
| Itérations | 8 au plus ; à la huitième, confirmer avec le même critère ce qui est en contact à `t` | Garde-fou, voir ci-dessous |
| Bissection | s'arrête aussi quand l'intervalle ne peut plus être coupé (`mid == lo` ou `mid == hi`) | Règle ajoutée, voir « Domaine en temps » |

**D'où vient l'écart entre la détection et la coupe.** La détection lit la sortie dense (polynômes du pas massif et du
sous-pas de la masse-test). La coupe refait le pas massif de son début jusqu'à `t_c` (`step_to`) et repropage les
masses-tests jusqu'à `t_c` (`propagate_exact_to`). Jusqu'au pas coupé, les deux trajectoires sont identiques. L'écart
`δ = d_coupe(t_c) − d_dense(t_c)` ne contient donc que deux choses : l'erreur de la sortie dense à l'intérieur d'un
seul pas, et l'arrondi des coordonnées barycentriques. `TOL-37` ne s'applique pas ici : il mesure l'erreur accumulée
contre la solution de Kepler sur 100 ans.

**Mesure** (2026-11-11, `pandora-sim` à `41c694a`, sonde hors dépôt dans une crate Rust à part qui dépend de
`pandora-sim` ; scène Soleil + Terre à 1 au + Lune à 384 400 km, 1PN, ε = 10⁻⁹ ; `t_c` trouvé par bissection jusqu'à la
précision machine sur la sortie dense, puis coupe exacte par le code de production) :

| Cas | Pas qui contient `t_c` | `|δ|` maximal |
|---|---|---|
| 108 tirs de masse-test sur la Lune (2,4 à 70 km s⁻¹, `b` de 0 à 0,9) | pas massif de 86 817 à 99 700 s | 5,7 × 10⁻⁵ m |
| 9 chutes de masse-test dans le Soleil (périhélie 0 ; 0,5 et 0,9 R☉ ; 610 à 617 km s⁻¹ ; **aucun limiteur sur le primaire**) | sous-pas naturel PRS23 | 1,2 × 10⁻⁷ m |
| 4 paires massives (corps de GM 0,1 GM_Terre sur la Terre, 3 à 20 km s⁻¹, **sans limiteur massif**) | pas massif de 51 à 75 s | 2,5 × 10⁻⁵ m |
| Mêmes 4 paires, scène translatée de 30 / 1 000 / 6 000 au | idem | 1,05 × 10⁻³ / 3,0 × 10⁻² / 0,125 m |

Lecture : `|δ|` reste sous 1,9 ulp de la plus grande coordonnée en jeu (ulp à 1 au : 3,05 × 10⁻⁵ m ; à 30 au :
9,8 × 10⁻⁴ m ; à 6 000 au : 0,125 m). La part due à l'intégration reste sous 1,2 × 10⁻⁷ m, même avec des sous-pas
naturels non limités, à 617 km s⁻¹. **L'écart vient de l'arrondi des positions, pas de la dynamique.**

**Marge de 1 m.** La borne des positions est `|r| ≤ 10¹⁵ m` ([§ Bornes physiques](#bornes-physiques-des-saisies)), où un
ulp vaut 0,125 m (calcul : 2⁻³ m pour 2⁴⁹ ≤ 10¹⁵ < 2⁵⁰). Donc 1 m = 8 ulp à la borne, soit plus de 4 fois l'écart
mesuré dans tout le domaine. Le terme relatif `10⁻⁹ (R_i + R_j)` reprend le critère d'arrêt de la bissection et ne gêne
pas : il est inutile mais inoffensif. Conséquence physique d'une confirmation à 1 m : un contact déclaré au plus à 1 m
de la surface, négligeable devant l'incertitude des rayons (Lune : ± 0,1 km, [constantes.md](constantes.md)). Un
contact qui « disparaît » est une paire rasante à mieux que 1 m. Tolérance de test : `TOL-54`.

**Seuil de 10⁻⁶ s.** La bissection rend le côté « contact », donc chaque instant détecté se situe entre le vrai
franchissement `c` et `c + 10⁻⁶ s`. Prenons deux détections du même contact, l'une sur les polynômes d'origine (`t₁`),
l'autre sur les polynômes coupés (`t₂`). Si `t₂ < t₁ − 10⁻⁶ s`, alors `c₂ ≤ t₂ < t₁ − 10⁻⁶ ≤ c₁`, donc
`c₂ < c₁` strictement : le bruit de la bissection seul ne peut pas déclencher de reprise. Le décalage réel d'un
franchissement vaut `δ / v_r` (`v_r` : vitesse radiale), soit moins de 10⁻⁷ s pour `δ` ≤ 6 × 10⁻⁵ m et `v_r` ≥ 600 m s⁻¹.
Une reprise n'arrive donc que sur un vrai contact plus précoce (une autre particule, cas c2 de P6c1), ou sur un contact
presque tangent.

**Huit itérations.** Chaque reprise exige un franchissement strictement antérieur. Le plafond borne le cas d'une suite
de contacts distincts de plus en plus précoces, et le cas suivant.

**Loin de l'origine (révision du 2026-11-11, test c10).** L'argument du seuil de 10⁻⁶ s suppose que le décalage
`δ / |v_r|` reste sous 10⁻⁶ s. Ce n'est vrai que si `ulp(max |r|) / |v_r|` < 10⁻⁶ s, soit `|v_r|` > 30 m/s à 1 au et
> 125 km/s à 6 000 au. Au-delà, le bruit d'arrondi de la distance coupée peut faire franchir le rayon plus tôt, et
la règle 5 reprend sur ce même contact.

Mesure : sonde hors dépôt `q2lab` (scratchpad de session) sur le code de production `adedbf4` (`occurrences_until`,
puis `resolve_contact`). Scène de c10 : Soleil, Terre, corps de GM 0,1 GM_Terre et de 2 000 km de rayon, limiteur
actif. Elle est translatée de 0, 30, 1 000, 6 000 et 6 684 au (|r| ≈ 10¹⁵ m), avec une vitesse d'approche de 1, 5 et
20 km/s et un paramètre d'impact de 0 jusqu'au contact rasant. 243 contacts, `|v_r|` de 4,3 m/s à 22 km/s.

| Translation | Itérations (nombre de cas) | Décalage `t_demandé − t_retenu` |
|---|---|---|
| 0 et 30 au | 1 (48) | 0 |
| 1 000 au | 1 (21), 2 (3) | ≤ 1,5 × 10⁻⁵ s |
| 6 000 et 6 684 au | 1 (82), 2 (72), 3 (17) | ≤ 2,9 × 10⁻⁴ s |

Dans tous les cas, le décalage reste ≤ 1,13 `ulp(max |r|) / |v_r|`, et `|d_coupe − d_dense|` ≤ 0,336 m (2,7 ulp), sous
la marge de 1 m. Le plafond de 8 n'a jamais été atteint.

**Règle retenue : inchangée** (seuil de 10⁻⁶ s, 8 itérations au plus). Raisons :

- **Terminaison garantie par construction**, sans erreur possible. À la huitième coupe, `resolve` ne cherche plus de
  contact antérieur et confirme ce qui est en contact à `t`. Or `t` est un franchissement trouvé sur les polynômes de
  la coupe précédente : la distance y est ≤ R. La coupe exacte s'en écarte au plus de `TOL-54`, qui est couvert par la
  marge de 1 m. La confirmation réussit donc toujours, et l'erreur « MAX_CONTACT_ITERATIONS épuisé » est inatteignable
  dans le domaine `|r|` ≤ 10¹⁵ m. Ce n'est pas un problème de convergence, seulement de coût : au pire 8 coupes,
  même pour un contact tangent.
- **Le décalage n'a pas de sens physique.** 2,9 × 10⁻⁴ s, à 22 km/s, font 6 m de course, et le rayon lunaire est connu
  à ± 0,1 km près (soit ± 0,005 s à 20 km/s).
- **Un seuil qui dépendrait de l'ulp serait pire.** Pour `τ = 2 ulp / |v_r|`, il faut une vitesse plancher, car
  `τ → ∞` au contact tangent. De plus, un contact d'une autre paire, réellement antérieur de moins de `τ`, serait
  confirmé en retard, avec une pénétration de `v_r' τ` : jusqu'à 2 km pour `τ` = 0,03 s (4 m/s à 6 684 au) et
  `v_r'` = 70 km/s. Le gain, une ou deux coupes évitées loin de l'origine, ne vaut pas ce risque.

**Tests.** Ce que doivent vérifier c1, c2 et c10 :

- c1, et c10 à l'origine : `iterations == 1`. Condition : à 1 au, ulp ≤ 3,1 × 10⁻⁵ m, donc `|v_r|` > 30 m/s suffit. Les vitesses radiales de c1 et c10 sont de l'ordre du km/s (calcul, non relevé dans ces tests).
- c10 translaté à 6 000 au : ne pas fixer un nombre d'itérations, qui dépend du tirage de l'arrondi. Vérifier
  `iterations < MAX_CONTACT_ITERATIONS`, puis `0 ≤ t_demandé − t_retenu ≤ CONTACT_CONFIRM_SLACK_M / |v_r| +
  CONTACT_TIME_TOLERANCE_S`, où `v_r` est la vitesse radiale de la paire lue sur la sortie dense à `t_demandé`
  (borne de 8 ulp / `|v_r|` au pire du domaine ; mesuré : 1,13 ulp / `|v_r|`, marge 7). Enfin `TOL-54`, comme
  aujourd'hui.
- c2 : `iterations == 2`, inchangé (vrai contact antérieur d'une autre particule, à l'origine).

**Domaine en temps.** Le temps interne est en secondes TDB depuis J2000 ([README](README.md)), en f64. Un ulp de `t`
reste ≤ 10⁻⁶ s tant que `|t| < 2³³ s ≈ 8,6 × 10⁹ s` (vers l'an 2272). À la fin de la plage E1.1 plus 100 ans (2176,
`t ≈ 5,4 × 10⁹ s`), un ulp vaut 9,5 × 10⁻⁷ s : la bissection atteint encore 10⁻⁶ s, mais à un ulp près. D'où la règle
d'arrêt `mid == lo || mid == hi`, qui évite une boucle infinie au-delà de cette borne.

### Limiteur de rencontre d'un sous-système (lot 1f d'E1.2)

Les contacts internes d'un système vivant (lune contre sa planète, lune contre lune ;
[lunes § 10](lunes-et-aplatissement.md#10-roche-impacts-forme-aplatie)) sont détectés sur les pas **naturels** du sous-système,
jamais coupés. L'étape 1 ci-dessus y a son équivalent, évalué au début de chaque pas sur les états `rho` :

- paires en approche avec `b_lin < 2 R_cap`, `R_cap` calculé avec un **rayon de dépistage** : rayon équatorial `a` de la planète
  aplatie plus le rayon de la lune (sur-ensemble de l'ellipsoïde), somme des rayons moyens sinon ;
- borne `dt ≤ max(0,5 × espace / |w|, 1 ms)`, `w` la vitesse relative ; **espace** = distance signée du centre de la lune à
  l'ellipsoïde (pôle au début du pas) moins le rayon de la lune pour une planète aplatie, `|r| − R_a − R_b` sinon. Le pas ne franchit
  donc jamais plus de la moitié de l'espace restant avant le contact exact ;
- la borne s'applique à **ce pas** seulement (l'état est constant pendant les rejets) ; sans paire en approche, aucune borne, et la
  suite des pas est inchangée au bit près.

Raison : sans limiteur, un pas naturel peut enjamber la planète d'un bout à l'autre (force singulière au centre, valeur non finie).
Le contact, constaté sur le pas naturel qui le contient, **arrête le sous-système** (il est effacé par toute reprise ou coupe dure) ;
le monde applique la fusion à `t_c` par les édits de membre. **Contrôle indépendant** (CA-113, Titan lancée à 3 km/s vers Saturne) : oracle RK4 hors
du code Rust, même modèle de forces, `|t_c − t_ref|` = 1,05 × 10⁻⁷ s (< 1 ulp de `t`), trajectoires à 0,8 mm au contact
([lunes § 10](lunes-et-aplatissement.md#10-roche-impacts-forme-aplatie), `TOL-24`).

**Couverture naturelle avant la coupe** (passe 4, m-A, `447ffbb` ; ADR-0029 Amendement 6 G). Un contact interne n'est cherché que
sur le polynôme d'un pas **naturel** du sous-système. Un pas coupé (`step_to`) n'est jamais balayé pour les contacts : l'instant
trouvé dépendrait de la cadence des `advance_to` (D7), et un contact change la trajectoire. Les entrées de Roche, sans effet
dynamique, sont relevées aussi sur un pas coupé (passe 5, ci-dessous). Défaut corrigé : un contact massif–massif est en attente à `t_m`, et le pas du sous-système
qui contient un contact interne à `t_c < t_m` finit après `t_m`. Ce pas n'était pas fait (sa fin dépassait le temps du global),
la coupe du sous-système à `t_m` traversait le contact sans balayage, et le contact n'était constaté qu'à la reprise, daté à `t_m`.
Le limiteur de rencontre aurait par ailleurs fait traverser la planète par pas d'une milliseconde. Règle :

1. Un contact est en attente à `t_c` (le plus précoce, massif ou interne). Chaque sous-système sans contact interne avance par
   pas naturels tant que `t < t_c` et `t + min(dt_next, borne du limiteur) ≤` fin de l'anneau du global (fin du pas global qui
   contient le contact massif). Un rejet ne fait que raccourcir le pas : la condition porte sur une borne supérieure de sa fin.
2. Un contact interne trouvé plus tôt devient le contact en attente : `t_c` décroît, les autres sous-systèmes sont couverts
   jusqu'au nouveau `t_c`, et la production du global s'arrête aussi à cet instant (`examined_until`, m-B). Point fixe, qui
   termine car `t_c` ne fait que décroître.
3. Les pas faits sont ceux que le sous-système ferait de toute façon (même état, même anneau, mêmes bits) : seule la décision de
   les faire change. La résolution reprend chaque sous-système au début du pas qui contient `t_c` et **recoupe** à `t_c` : le pas
   naturel d'origine n'est **pas refait** (il n'existe sous aucune autre forme). Cette coupe `step_to`, de ce début à `t_c`, n'est
   pas balayée pour les contacts.
4. **Entrées de Roche** (passe 5, `fd03970` et `283e312`). Les entrées des pas pris par la couverture sont relevées aussitôt
   (la reprise de la résolution vide celles du sous-système). Celles du pas coupé à `t_c` sont relevées **sur le polynôme coupé**,
   seul polynôme de cet intervalle. La coupe est à un instant fixé par l'historique (contact en attente, événement), jamais par la
   cadence des `advance_to` : la date reste déterministe (1, 2 et 6 fils, rejeu au bit près). Une entrée de Roche est un
   avertissement, elle ne change aucune trajectoire.

**Limite résiduelle** (argument, non démontré par un test). Un pas qui ne tient pas dans l'anneau reste à la coupe, sans
balayage. Il ne peut contenir un contact que dans deux cas :

- **pas non borné par le limiteur** : aucune paire dépistée à son début (`r · w ≥ 0`, ou `b_lin ≥ 2 R_cap`). La détection sur un
  pas naturel ne verrait alors ce contact que par sa clause des extrémités (distance en fin de pas `< 2 ×` rayon de dépistage).
  Il faudrait qu'une paire qui s'éloigne, ou qui manque la cible de plus de `R_cap` en ligne droite, la touche en un seul pas : la
  déviation à la ligne droite pendant le pas, `≈ ½ (μ/r²) dt²`, devrait atteindre `R_cap`, donc le pas couvrir une fraction
  notable de la période orbitale locale. Un pas IAS15 à ε = 10⁻⁹ en est une petite fraction (ordre de grandeur, non mesuré ici) ;
- **pas borné au plancher de 1 ms** : contact à moins de 1 ms de la fin de l'anneau.

Conséquence : le contact interne est constaté à la reprise, daté à l'instant de la coupe s'il y a recouvrement à cet instant
(retard inférieur à la durée du pas, donc < 1 ms dans le second cas, sous `TOL-24`), manqué sinon. Cette limite ne porte que sur
les contacts : une entrée de Roche dans ce pas est relevée sur le polynôme coupé (règle 4).

**Date d'une entrée de Roche sur un polynôme coupé** (`crates/world/tests/e12_1f_roche_cover.rs`, mesure du 2026-12-03 sur
`283e312`, `--release`). Titan lancée à 3 km/s à `t_e` = T0 + 5 j, périastre à deux corps 8,5 × 10⁷ m (sous `a_fluide` = 102 200 km,
sans contact prévu) ; astéroïde de 2 × 10¹⁶ kg visé sur la Terre à `t_w` + décalage, `t_w` étant le franchissement du monde
sans astéroïde :

- décalages 400, 800, 1 600 et 3 200 s (franchissement dans un pas de la couverture) : un avertissement, écart à `t_w` **0** (même
  pas naturel, mêmes bits) ;
- décalages 2, 5, 100, 200, 300 et 340 s (franchissement dans le pas coupé au contact en attente) : un avertissement, écarts
  + 1,5 ; − 6,9 ; − 1,5 ; − 4,5 ; − 3,7 ; − 3,8 µs. Avant `283e312`, aucun avertissement (entrée perdue).

Lecture physique : la vitesse radiale au franchissement vaut ≈ 10,4 km/s (deux corps, `μ_P'` de Saturne, calcul), donc 6,9 µs
font ≈ 0,07 m sur `d`, soit 7 × 10⁻¹⁰ `a_fluide`. C'est l'ordre de la bande d'arrêt de la recherche de racine elle-même
(`d − a_fluide` = − 0,075 m sur la scène de référence, [lunes § 10](lunes-et-aplatissement.md#10-roche-impacts-forme-aplatie)) et
quatorze fois sous `TOL-37` (1 m, borne de la sortie dense). Le pas coupé est plus court que le pas naturel, donc d'erreur de
troncature au plus égale. La limite elle-même est un modèle : fluide (2,456) contre rigide (1,442), écart relatif de
41 % ([impacts.md § Roche](impacts.md#limite-de-roche-ef-29b)), neuf ordres de grandeur au-dessus de ces 7 × 10⁻¹⁰. **Retenu** : dater l'entrée sur le polynôme coupé est
physiquement indiscernable de la date naturelle.

**Mesure** (`crates/world/tests/e12_1f_pending_cover.rs`, scène produit, 1PN ; Titan lancée à 3 km/s vers Saturne à
`t_e` = T0 + 5 j, comme CA-113 ; astéroïde de 2 × 10¹⁶ kg et 10 km de rayon visé sur la Terre à `t_ref + 20 s` et
`t_ref + 50 s`, 20 km/s) : Titan à `t_c − t_ref` = 1,19 × 10⁻⁷ s de l'oracle indépendant, soit un ulp de `t` (l'écart vrai,
1,05 × 10⁻⁷ s, est arrondi à la grille de `t` par la soustraction en f64) ; Terre touchée à `t_ref + décalage + 0,319 s`, l'écart
de départ du tir visé `10⁻³ (R⊕ + R_p)/v` = 0,3190 s. Même test sur le code d'avant le correctif (`d21a085`, rejoué par
l'astrophysicist le 2026-12-02) : Titan datée à + 20,319 s et + 50,319 s, c'est-à-dire à l'instant de l'impact sur la Terre, et
journalisée après lui. Détails et déterminisme : [validation.md](validation.md#contact-sur-lellipsoïde-et-tir-visé-sur-une-lune-ca-107-ca-113-lot-1f).

Le **limiteur massif** du global (étape 1) prend, pour une planète aplatie du global, le **rayon équatorial** (le plus grand de son
rayon et de son rayon équatorial ; passe 5, `8db41cc`). Au rayon moyen, la borne était plus lâche que l'espace réel près de
l'équateur (2 036 km au-dessus de la sphère pour Saturne). Le limiteur ne borne que le pas : une trajectoire ne change que si une
paire est en approche d'un de ces corps. Le contact massif–massif sur l'ellipsoïde est détecté sur le polynôme du pas et mesuré dans
`TOL-24` et `TOL-78` (a) (`crates/world/tests/e12_1f_massive_ellipsoid.rs`, rejoué le 2026-12-03 sur `283e312`, `--release` ;
à ne pas confondre avec le météore de 1 mm de CA-113, 3,25 × 10⁻¹⁰ au pôle) : astéroïde de 2 × 10¹⁶ kg, `t_c − t_i` inchangé (pôle 0,905984 s, équateur 1,004377 s) ; `|F − 1|` passe
de 1,55 × 10⁻¹¹ à 3,49 × 10⁻¹⁰ au pôle et de 4,05 × 10⁻¹⁰ à 1,88 × 10⁻¹⁰ à l'équateur. Ces variations viennent de la suite de pas,
qui fait tomber l'arrêt ailleurs dans la bande de `CrossingTolerance::SURFACE` (borne ≈ 8,6 × 10⁻¹⁰ au pôle de Saturne, `TOL-78`).

## Application des événements

Règles communes (EF-14, ADR-0005) ; pour un corps massif, procédure complète, cas limites et tests :
[evenements-corps-massifs.md](evenements-corps-massifs.md).

1. Intégrer avec des pas normaux tant que `t + dt < t_e` ; puis `stepTo(t_e)`.
2. Appliquer la fonction de l'événement à l'état au temps exact `t_e` (nouvel état, sans mutation).
3. **Réinitialiser l'intégrateur** : remettre `b = e = 0`, marquer « premier pas » (itération jusqu'à convergence, 12 au
   plus), repartir du pas d'essai `dt_init` (révision du 2026-11-04 : EF-20 exige l'identité avec une simulation lancée à
   `t_e`, le `dt` courant n'est donc plus conservé). Le prédicteur n'influe pas sur la précision, le correcteur converge
   ([evenements-corps-massifs.md § 7](evenements-corps-massifs.md#7-prédicteurs-ias15)).
4. Ordre de plusieurs événements au même `t_e` : ordre du journal (stable), appliqués successivement avant le pas suivant.

| Événement | Effet physique |
|---|---|
| Modifier la masse (EF-16) | `μ ← G × m_saisie` ; position et vitesse inchangées. La quantité de mouvement totale change (injection de masse non physique, voulue) : le barycentre se met à dériver ; aucun recentrage. Rayon : voir ci-dessous. Étoile : [etoiles.md](etoiles.md) |
| Modifier le rayon | `R ← R_saisi` ; la masse ne change pas ; détection de contact immédiate si deux sphères se recouvrent (impact à `t_e`) |
| Modifier position / vitesse | Remplacement du vecteur (repère ICRF barycentrique ou relatif à un corps, conversion par translation, [README](README.md#repère)). Recouvrement → impact immédiat |
| Supprimer (EF-20) | Retrait du corps ; aucun autre état modifié (pas de recentrage), sans redistribution d'impulsion ni d'énergie ; si c'est le Soleil, le terme 1PN est désactivé et la région n'a plus de primaire ([evenements-corps-massifs.md § 5.3](evenements-corps-massifs.md#53-sans-primaire)) |
| Faire apparaître (EF-21, EF-22) | Ajout avec l'état saisi ; masse-test ou massif selon le seuil ci-dessous |
| Impact (simulation) | Fusion et bilan : [impacts.md](impacts.md) |

État d'une masse-test lu à `t_e` : il vient de la sortie dense, à `TOL-37` près ([ADR-0022](../adr/0022-evenements-masses-tests-sans-synchronisation-globale.md) point 4), l'état écrit restant exact. Confirmé sur rencontres à la revue de P5a : 2,2 mm au pire, 1,3 mm sur 11 cas injectés ([tolerances.md](tolerances.md), origine **NON VÉRIFIÉE**).

### Rayon après changement de masse

| Règle | Formule | Domaine |
|---|---|---|
| Densité constante (défaut, EF-17) | `R_new = R_old (m_new / m_old)^{1/3}` | Corps rocheux ou glacés de taille modérée ; ignore la compression (pour les planètes géantes, R varie peu avec la masse : la règle surestime alors R) |
| Rayon constant | `R_new = R_old` | Choix utilisateur |
| Relation stellaire (corps de type étoile) | [etoiles.md](etoiles.md) | Proposition : pour une étoile, la relation stellaire est la règle par défaut ; densité ou rayon constant restent sélectionnables (EF-17 et EF-18 ne disent pas laquelle prime) |

### Seuil masse-test / corps massif (EF-21)

Proposition (à valider avec solution-architect pour le coût O(N²)) : les types « planète » et « étoile » sont toujours
massifs ; « météore » et « astéroïde » sont massifs si `m ≥ 10¹⁶ kg`, masses-tests sinon.

Justification : l'impulsion transmise lors d'un survol est `Δv ≈ 2 G m / (b v)` (approximation impulsionnelle). Pour
`m = 10¹⁶ kg`, `b = 10 R_Terre`, `v = 20 km s⁻¹` : `Δv ≈ 1,0 × 10⁻⁶ m s⁻¹`, soit ~3 km de déplacement de la Terre en
100 ans, sous les tolérances de position à 100 ans ([tolerances.md](tolerances.md)). En cas d'impact, la quantité de
mouvement de la masse-test est de toute façon transférée (fusion).

Seuil **confirmé** le 2026-10-11, après ADR-0008. Il ne dépend que de l'effet gravitationnel négligé, pas de la
stratégie de propagation. Avec B/C, un corps créé au-dessus du seuil rejoint l'IAS15 massif : sa rencontre proche
réduit alors le pas massif, ce qui est voulu puisqu'il est massif. Un météore de 10¹⁶ kg mesure environ 1,9 km de
rayon à 3000 kg m⁻³ (calcul). La démo EF-30 (1,3 × 10⁷ kg) est donc une masse-test.

### Bornes physiques des saisies

Validation à la frontière (EF-16, ENF-19) ; refus avec message si violé :

| Grandeur | Refus si | Avertissement (non bloquant) si |
|---|---|---|
| Masse | non finie, ≤ 0, > 10³³ kg (≈ 500 M☉, au-delà de toute relation utilisée) ; < 1 kg pour un corps massif (décision O-1, [evenements-corps-massifs.md § 11](evenements-corps-massifs.md#11-décisions)) | hors domaine stellaire ([etoiles.md](etoiles.md#domaines-de-validité-et-avertissements-ef-19)) ; marquage complet : [evenements-corps-massifs.md § 5.2](evenements-corps-massifs.md#52-validation-et-marquage) |
| GM | non fini, < 0, > 10²³ m³/s², soit `gm ∈ [0, 1e23]` m³/s² (`crates/content/src/bounds.rs`). Justification : borne de masse, `G × 10³³ kg` = 6,674 × 10²² m³/s² ([G](constantes.md#constantes-fondamentales)), arrondi par excès. 0 est admis pour une masse-test, hors du champ. Pour un corps massif, une GM nulle équivaut à une masse nulle, refusée, et le plancher O-1 vaut `G × 1 kg` : à porter par P5b | — |
| Rayon | non fini, ≤ 0, > 10¹² m | rayon inférieur au rayon de Schwarzschild `2μ/c²` |
| Position | non finie, `|r| > 10¹⁵ m` (~6 700 au) | — |
| Vitesse | non finie, `|v| ≥ 0,1 c` | `v²/c² > 10⁻³` (hors domaine 1PN) |

Ces bornes sont des propositions de l'astrophysicist (protection du float64 et domaine des modèles), non des valeurs publiées.
Une masse-test portée au-delà de 10¹⁶ kg reste acceptée, sans gravité, sous 10³³ kg (D55) : le seuil d'EF-21 ne vaut qu'à la création.

## Tir visé (EF-23)

Méthode : intégration **à rebours** depuis le contact, dans une simulation bac à sable (copie de l'état, même modèle de
forces, même intégrateur), sans toucher l'état principal.

1. Entrées (à fixer en spec) : cible `T`, instant d'impact `t_i` (> instant de création `t_s`), vitesse relative au contact
   `v_imp` (≥ `v_esc` de la cible), direction d'arrivée `û`, paramètre d'impact visé `b_vis ∈ [0 ; 0,9]` (en unités de
   `R_T + R_p`).
2. Intégrer le système jusqu'à `t_i` (bac à sable) pour obtenir `r_T(t_i)`, `v_T(t_i)`.
3. Placer le projectile au contact : `r_p = r_T + (R_T + R_p)(−√(1 − b_vis²) û + b_vis ê)` avec `ê ⟂ û` unitaire,
   et `v_p = v_T + v_imp û`. Écarter de `10⁻³ (R_T + R_p)` vers l'extérieur pour partir sans recouvrement.
4. Intégrer à rebours jusqu'à `t_s` ; l'état obtenu est l'état initial du projectile.
5. En marche avant, le projectile revient au point de contact à l'erreur d'intégration près (mètres, voir
   [validation.md](validation.md#kepler-à-deux-corps)), très inférieure à `R_T` : avec `b_vis ≤ 0,9`, l'impact est certain.

Limite : IAS15 adaptatif n'est pas exactement réversible ; la marge `1 − b_vis ≥ 0,1` couvre l'écart.

### Domaine du tir visé et tenue de `TOL-24` (lot P6, question A4, 2026-11-11)

**Verdict : confirmé avec modification.** La plage d'un an et `b_vis ∈ [0 ; 0,9]` sont confirmées. Quatre points
changent : vitesse de libération mutuelle, construction de `ê₁` dans le cas de repli, vérification en marche avant, et
domaine d'un projectile massif.

| Élément | Règle retenue |
|---|---|
| Durée | `0 < t_i − t_s ≤ 1 année julienne` (31 557 600 s) |
| Vitesse d'impact | `v_imp ≥ v_lib = √(2 (μ_T + μ_p,dyn) / (R_T + R_p))`, où `μ_p,dyn` = 0 pour une masse-test (sans gravité, EF-03) et `G m` pour un projectile massif (≥ 10¹⁶ kg). Refus en dessous. Raison : sous `v_lib`, l'orbite relative à deux corps est liée et son périastre est sous la surface ; la rétropropagation repasserait dans la cible |
| Paramètre d'impact | `b_vis ∈ [0 ; 0,9]`, donc `θ_C = arccos b_vis ≥ 25,8°` ; les impacts plus rasants ne se visent pas |
| Direction | `û` unitaire (direction de la vitesse relative au contact). `ê₁ = unit(ẑ × û)`, avec `ẑ` le troisième axe du repère de la région (ICRF). **Repli** si `|ẑ × û| < 10⁻³` : `ê₁ = unit(x̂ − (x̂·û) û)`, et non `x̂` seul. `x̂` n'est perpendiculaire à `û` qu'à 10⁻³ près : sans Gram–Schmidt, `|−√(1−b²) û + b ê|` s'écarte de 1 d'au plus `b √(1−b²) × 10⁻³` ≈ 5 × 10⁻⁴, soit la moitié de l'écart de départ de 10⁻³. Ensuite `ê₂ = û × ê₁` et `ê = cos φ ê₁ + sin φ ê₂` |
| Point de départ | `n̂ = −√(1 − b²) û + b ê`, vecteur unitaire avec `|û × n̂| = b` ; `r_p = r_T + (1 + 10⁻³)(R_T + R_p) n̂` ; `v_p = v_T + v_imp û` |
| **Vérification en marche avant (ajout)** | Après `propagate_back_to(t_s)`, le bac à sable propage le projectile vers l'avant, depuis l'état obtenu, sur les mêmes polynômes massifs, avec la détection de contact (P6b). Visée acceptée si le premier contact est avec la cible et si `|t_c − t_i| ≤ TOL-24`. Sinon : `AimFailed` (`event-aim-failed`) avec le motif (autre corps touché d'abord, contact hors tolérance, aucun contact). Coût : une particule sur au plus un an, faible devant le bac à sable massif (**NON MESURÉ**) |
| Projectile massif | `TOL-24` n'est garanti que si `μ_p ≤ 10⁻⁴ μ_T`. Au-delà, le tir est accepté avec l'avertissement `spawn-aim-massive-projectile-approximate` : le bac à sable traite le projectile comme une masse-test et ignore son attraction sur la cible |

**Mesures** (2026-11-11, même sonde et même scène que `TOL-54` : Soleil, Terre, Lune ; contact placé à `t_i`,
rétropropagé par le chemin masse-test de production, puis propagé vers l'avant ; R_p = 10 m ; directions tirées
uniformément sur la sphère, générateur congruentiel, graine consignée dans la sonde). Écart relevé : `|t_c − t_i|`,
avec `t_c` trouvé par bissection sur la sortie dense.

| Cible, vitesse | Durées 10 / 30 / 100 / 182 / 365,25 j, 150 tirs par case, `b` ∈ {0 ; 0,5 ; 0,9} | Résultat |
|---|---|---|
| Lune, `v_imp/v_lib` = 1,5 ; 2 ; 3 ; 5 | 3 000 tirs | `TOL-24` tenu pour tous ; `|t_c − t_i|` ≤ 1,12 s, égal à l'écart de départ `Δt₀` (ci-dessous) à 10⁻³ s près ; 1 rétropropagation traverse la Terre (1,5 `v_lib`, 30 j) |
| Lune, 20 et 70 km s⁻¹ (8,4 et 29 `v_lib`) | 54 tirs (10, 100, 365 j) | aucun échec ; `|t_c − t_i|` ≤ 0,20 s |
| Lune, `v_imp/v_lib` = 1,2 | 750 tirs | `TOL-24` tenu pour tous les tirs aboutis ; **14 rétropropagations traversent un autre corps** |
| Lune, `v_imp/v_lib` = 1,0001 | 750 tirs | 11 traversées ; à 182 j, 1 tir à 22 s ; à 365 j, **13 tirs au-delà de 10 s** (jusqu'à 187 s) et 4 qui ratent la fenêtre de ± 600 s |
| Terre, `v_imp/v_lib` = 1,0001 à 5 | 4 500 tirs | aucun échec ; `|t_c − t_i|` ≤ 1,31 s |

Les 26 traversées (11 à 1,0001 `v_lib`, 14 à 1,2, 1 à 1,5) se répartissent en 21 par la Terre et 5 par la Lune
elle-même (rayon de détection réduit dans la sonde pour laisser passer la trajectoire). Ce sont des conséquences
physiques, pas des erreurs numériques : dans la simulation réelle, le projectile frapperait d'abord l'autre corps, ou
la cible plus tôt. La vérification en marche avant transforme ces cas en `AimFailed`.

**Écart de départ.** L'écart de `10⁻³ (R_T + R_p)` vers l'extérieur retarde le contact de
`Δt₀ = 10⁻³ (R_T + R_p) / (v_imp √(1 − b²))` (calcul ; la gravité sur 1,7 km est négligée). Pour `b ≤ 0,9` et
`v_imp ≥ v_lib`, on a `Δt₀ ≤ 2,29 × 10⁻³ √(3 / (8π G ρ̄))` (ρ̄ : densité moyenne de la cible, car `R / v_lib = √(3/(8πGρ̄))`).
Valeurs : Lune 1,68 s, Terre 1,31 s ; 3,07 s à 1 000 kg m⁻³ ; 3,70 s à 687 kg m⁻³ (Saturne, la cible réelle la moins
dense) ; 4,34 s à 500 kg m⁻³. Les valeurs mesurées le confirment (1,679 s ; 1,308 s).

**Projectile massif** (même scène, Lune, `b` = 0,5, projectile ajouté comme corps massif dans une intégration IAS15
vers l'avant, état de départ du bac à sable à masse-test) :

| `μ_p/μ_T` | 20 km s⁻¹, 10 et 100 j | 1,1 `v_lib`, 10 et 100 j | 2 `v_lib`, 10 et 100 j |
|---|---|---|---|
| 10⁻⁸ à 10⁻⁶ | écart inchangé à 10⁻⁴ s | — | — |
| 10⁻⁴ | 0,1 ms | −0,92 et −0,74 s (contre +0,77 s en masse-test) | +0,38 et +0,37 s |
| 10⁻³ | — | **−12,3 et −17,1 s** | −0,08 et −0,12 s |
| 10⁻² | +0,048 et +0,030 s | **+24,7 et −151 s** | −4,1 et −5,6 s |
| 10⁻¹ | — | **−671 et −931 s** | **−38 et −57 s** |

Un météore ou un astéroïde de 10¹⁶ kg (`μ_p` = 6,7 × 10⁵ m³ s⁻²) vaut 1,4 × 10⁻⁷ μ_Lune et 4,9 × 10⁻⁵ μ_Pallas (GM de
[constantes.md](constantes.md)), donc tout tir de corps créé près du seuil reste dans le domaine. Une planète visée en
sort.

**Domaine où `TOL-24` est établi.** Projectile masse-test ou `μ_p ≤ 10⁻⁴ μ_T` ; `t_i − t_s ≤ 1 an` ; et :
- cible en orbite autour du primaire (Terre mesurée) : `v_imp ≥ v_lib` ;
- cible satellite d'un corps non primaire (Lune, seul cas de R1) : `v_imp ≥ 1,5 v_lib`. Critère physique : avec
  `v∞ = √(v_imp² − v_lib²) ≥ v_orb,S + v_lib,P(a_S)`, le projectile n'est lié à la planète dans aucune direction, donc il
  ne peut pas la rencontrer de façon répétée. Pour la Lune : 1 018 + 1 440 m s⁻¹, soit `v_imp ≥ 3 419 m s⁻¹ = 1,44 v_lib`
  (calcul, GM de [constantes.md](constantes.md)).

Hors de ce domaine, le tir reste valide et physique (la marche avant du monde décide), mais `TOL-24` n'est pas
garanti : la vérification en marche avant écarte la plupart des échecs, sauf l'amplification chaotique de l'écart entre
le massif du bac à sable et celui du monde (`TOL-50`, 1,5 × 10⁻³ m à + 1 an).

**Ce que la mesure ne couvre pas** (à établir en P6d1 e4 et P6d2 f1, f2, sur la scène réelle à 14 corps) : le bac à
sable réel (massif relancé à `t_e`, limiteur massif actif), les cibles Mars et Jupiter, les rencontres avec les autres
planètes, les coupes du massif du monde entre `t_s` et `t_i`. Les échantillons tirés des tests f1 et f2 sont dans le
domaine (Lune à 20 km s⁻¹ = 8,4 `v_lib`). Un tirage refusé par `AimFailed` (probabilité estimée ~10⁻⁴ par tir à
20 km s⁻¹, d'après l'angle solide de la Terre vu de la Lune, **estimation**) est consigné et remplacé par le tirage suivant
du générateur. Le test reste déterministe.

### Tir visé sur une planète aplatie ou sur une lune (lot 1f d'E1.2, 2026-12-02)

Revue astrophysicist du lot 1f. Les règles du tableau ci-dessus restent ; trois points changent.

| Élément | Règle |
|---|---|
| Forces du bac à sable (`AimModel`) | Les **mêmes termes qu'en production**, dans la numérotation du bac à sable : champ zonal du global (J2 terrestre, planètes dissoutes, J2/J4 et `ΔJ_n` des repliées) ; pour chaque système, vivant ou dissous, la loi de force du bloc (`BlockSystem` : figure propre des Galiléennes, 1PN planète–lune) avec le GM **courant** de la planète, et le zonal de la planète. Les systèmes vivants y sont présentés **en bloc** (même loi que la dissolution, [lunes § 7](lunes-et-aplatissement.md#7-dissolution-repli-en-un-bloc), `TOL-68`) : le bac à sable n'a pas de sous-système. Sans ces termes, une lune visée s'écarte de sa position réelle de plusieurs rayons en quelques jours (Io : 1 900 km en 2 j, chiffre de physics-dev, **non remesuré**) |
| Cible | Un corps du global **ou un membre** d'un système (lune ou planète) |
| Point de départ sur une cible aplatie | `r_p = r_T + (1 + 10⁻³)(r_e(n̂) + R_p) n̂`, `r_e(n̂) = 1/√((1 − u_z²)/a² + u_z²/c²)` le rayon de l'ellipsoïde dans la direction `n̂` (`u_z = n̂ · k̂`, pôle IAU à `t_i`) ; sphère de rayon moyen sinon |
| Projectile massif sur une planète aplatie | **Accepté** depuis `b0423c6` (passe 3) : le contact massif–massif est cherché sur l'ellipsoïde de la planète (le refus provisoire `event-aim-failed`, posé tant que ce contact était sphérique au rayon moyen, à 3 868 km de la surface au pôle de Saturne, est levé). Le limiteur massif prend le rayon équatorial depuis `8db41cc` (passe 5, [§ Limiteur de rencontre d'un sous-système](#limiteur-de-rencontre-dun-sous-système-lot-1f-de12)). Mesures : `crates/world/tests/e12_1f_massive_ellipsoid.rs`, `TOL-24` et `TOL-78` (a) |

**Écart de départ sur une cible aplatie.** `Δt₀ = 10⁻³ (r_e(n̂) + R_p)/(v_imp √(1 − b²))` : exact au pôle et à l'équateur (la normale
est `n̂`) ; ailleurs, au cosinus de l'angle entre `n̂` et la normale près (≤ 5,9° pour Saturne, calcul). Pour une lune (sphère), c'est
la formule ci-dessus avec le rayon moyen [SATS].

**Mesures** (CA-107 et CA-113, `crates/world/tests/e12_1f_ca107.rs`, `e12_1f_ca113.rs`, scène produit ; R_p = 10 m pour CA-107) :

| Cas | Tirs | Résultat | `Δt₀` prédit (pire tir, calcul) |
|---|---|---|---|
| Titan, 10 j à 1 an, 1,5 à 12 `v_lib`, `b` ∈ {0 ; 0,5 ; 0,9} | 20 | 20 confirmés, 0 refusé, 0 manqué ; pire `|t_c − t_i|` = 0,853 s | 0,851 s (tir à 6 941 m/s, `b` = 0,9) |
| Io, 10 à 60 j, 1,5 à 20 `v_lib` | 20 | 20 confirmés, 0 refusé, 0 manqué ; pire 0,316 s | 0,315 s (13 253 m/s, `b` = 0,9) |
| Saturne pôle, météore 1 mm, 60 km/s | 1 | `t_c − t_i` = 0,906 s ; `|F − 1|` = 3,25 × 10⁻¹⁰ | `10⁻³ c/v` = 0,906 s |
| Saturne équateur, idem | 1 | 1,004 s ; 1,37 × 10⁻¹⁰ | `10⁻³ a/v` = 1,004 s |

L'astrophysicist a rejoué le générateur des deux séries (même graine, même ordre de tirage) avec `Δt₀` : le pire tir prédit est le pire
tir mesuré, à 2 × 10⁻³ s près (focalisation gravitationnelle et courbure, négligées dans `Δt₀`). L'écart de CA-107 est donc **entièrement**
l'écart de départ de 10⁻³ ; la différence entre le bac à sable (systèmes en bloc) et le monde (sous-systèmes, P-B) ne se voit pas à
ce niveau.

**Io sur 60 jours.** La spec ne fixe pas la durée de la série d'Io ; le domaine de `TOL-24` est d'un an. 60 j d'Io font 33,9 orbites,
plus que l'année de Titan (~23 orbites ; périodes de [lunes § 5.1](lunes-et-aplatissement.md#51-r_pb) : Io 2 × 0,885 j, Titan 2 × ~8 j) : en nombre de périodes, la série d'Io est la plus exigeante des deux. Sur un an, physics-dev
signale ~18 s par tir et un refus (« rétropropagation singulière »), ce qui est un refus licite. Ce qui n'est pas mesuré : l'écart
bac à sable (bloc) – monde (sous-système) sur 206 orbites d'Io. **Condition** : une série d'Io d'un an, 20 tirs, en mesure ignorée par
défaut (`#[ignore]`, ~6 min), jouée une fois avant la clôture d'E1.2, nombres de confirmés, refusés et manqués consignés ici ; règle
inchangée (0 confirmé qui manque).

## Régions analytiques et figées (ENF-22, ADR-0013, lot P7)

Règles posées par le lot P7 (physics-dev, 2026-10-27) pour les niveaux de fidélité autres que N-corps ; relues et
complétées par l'astrophysicist le 2026-10-27 (TOL-41, TOL-42, limites et règles pour P5 ci-dessous ; aucune valeur
numérique de source externe).

- **Niveau analytique** (`world::AnalyticRegion`, `sim::kepler`) : le primaire de la région est en mouvement rectiligne
  uniforme à la vitesse du barycentre de la région (règle (2) ci-dessous) ; chaque autre objet décrit une **conique
  képlérienne relative au primaire**, de GM `GM_primaire + GM_objet` (règle (1) ci-dessous, implémentée en P7).
  Aucune interaction mutuelle entre orbiteurs, **ni terme 1PN ni perturbation
  planétaire** (pas de précession) : une conique pure, valable pour un système fictif ou lointain, pas pour le système
  solaire réel (qui reste en N-corps par défaut). Orbite liée (`0 <= e < 1`) : ellipse (`sim::kepler`). **Orbite ouverte** d'un
  orbiteur direct du primaire : hyperbole (règle ci-dessous, 2026-12-29). Jamais de conversion en silence.
- **Orbites ouvertes (E2.2a, lot A5a, 2026-12-29)** : tout orbiteur direct du primaire non lié (visiteur réel ou inventé, astre éjecté) suit
  son hyperbole autour du primaire, de GM `GM_primaire + GM_objet`. Formules : [evenements-astres.md § 3.2](evenements-astres.md#32-visiteurs-inventés),
  état relatif lu au changement (`read_arrival`), puis état à `t` (`arrival_state`). Ni planètes, ni 1PN, **ni force non gravitationnelle**, ni contact.
  - **Refusés, avec une erreur explicite** : lune non liée à sa planète ; barycentre d'un système planète + lunes non lié au primaire ;
    orbite parabolique (`v∞² = v² − 2μ/r` nul) ou rectiligne (`|r × v|` nul).
  - **Saut au changement de niveau** : **TOL-106** (TOL-41 ne couvre que les ellipses).
  - **Erreur** : hyperbole contre Horizons, position relative au Soleil, en km. Mesures du 2026-12-29 pour 1I, 2I et 3I, à 14 dates de bascule chacun ; ordres de
    grandeur, pas des bornes.

    | Bascule vers l'analytique | + 1 an | + 10 ans |
    |---|---|---|
    | Loin du passage et des planètes | 1 × 10⁵ | 3,5 à 5,5 × 10⁶ (0,02 à 0,04 au) |
    | 2026-01-01 : 1I ; 2I | 1 × 10⁵ | 3,8 × 10⁶ |
    | 2026-01-01 : 3I (Jupiter à 0,40 au en mars 2026) | 1,8 × 10⁶ | 1,9 × 10⁷ (0,13 au) |
    | Au passage : 1I ; 2I ; 3I | 3,5 × 10⁶ ; 3,9 × 10⁴ ; 1,4 × 10⁶ | 4,1 × 10⁷ ; 4,0 × 10⁶ ; 1,9 × 10⁷ |
    | 5 ans avant le passage : 1I ; 2I ; 3I | 1 × 10⁵ | 7,4 × 10⁷ (0,5 au) ; 1,7 × 10⁷ ; 3,9 × 10⁷ |

    En remontant le temps : jusqu'à 8,8 × 10⁷ km sur 10 ans (1I). Cause principale : le mouvement du Soleil dû aux planètes (~12 m/s), présent dans la vitesse
    relative lue, puis les planètes croisées. La force non gravitationnelle ne domine que pour 1I près de son passage (3,5 × 10⁶ km à + 1 an).
  - **Retour en N-corps** : l'état analytique est recopié (saut nul), donc **l'erreur accumulée reste** et se propage ensuite ; elle n'est pas corrigée. La force non
    gravitationnelle d'un visiteur réel reprend à cet instant, depuis cette position. À dire dans l'avertissement.
- **Passage N-corps (ou figé) vers analytique** : les éléments osculateurs sont calculés depuis l'état de l'objet moins
  celui du primaire, à l'instant du changement (ADR-0013 §3). Saut de position : **TOL-41**
  (`|Δr| ≤ 4,4 × 10⁻¹⁵ a (1 + 0,05/(1 − e))`, arrondi f64, pas une erreur de méthode) ; le saut ≤ 1 m d'ADR-0013 §3
  n'est donc garanti que pour `a (1 + 0,05/(1 − e)) ≤ 2,2 × 10¹⁴ m` (a ≤ 1 400 au à e = 0, ≤ 245 au à e = 0,99, ≤ 29 au
  jusqu'à e = 0,999) ; au-delà il croît comme `a/(1 − e)` (189 m mesurés à a = 30 au, e = 0,999 999). Le critère
  d'ENF-22 (analytique → N-corps) n'est pas concerné : recopie, saut nul. Propagation ensuite : **TOL-42**
  (dérive de phase `8π ε N`, 5,6 × 10⁻¹⁰ a à 10⁵ périodes). Correctif structurel si le 1 m doit tenir pour tout `e`
  (comètes à longue période en analytique, E3) : propager depuis l'état d'ancrage par les fonctions `f`, `g` de
  Lagrange en variables universelles (saut nul par construction à `t = t_ancre`, orbites non liées incluses) ;
  à décider avant E3, aucun besoin en E1.1 (seul le système fictif de CA-51 est en analytique).
- **Remplacement de l'état du primaire** (EF-16 sur sa position ou sa vitesse) : tout ou rien. L'état absolu courant de chaque
  orbiteur est conservé, le primaire est remplacé, les éléments relatifs sont recalculés autour de lui ; si une orbite
  devient non liée, elle suit la règle des orbites ouvertes ; dans un cas refusé, erreur explicite et aucune modification. Les planètes ne suivent pas le saut du primaire. La vitesse
  donnée au primaire devient la dérive du système (pas de retour au barycentre) : pour une édition de position seule,
  l'appelant (P5) passe la vitesse courante rendue par `state()` (reflet exclu).
- **Changement de GM du primaire** (EF-16 sur sa masse) : chaque orbite repart de son état à l'instant de l'événement
  avec le nouveau GM (état continu, orbite différente ensuite).
- **Limites du niveau analytique** (à afficher « non modélisé » dès qu'une région réelle passe en analytique) :
  aucune détection de contact (un objet dont le périastre est sous le rayon du primaire le traverse sans impact ;
  deux orbiteurs se croisent sans collision) ; une orbite libérée par un EF-16 ou par une perte de masse du primaire continue en
  hyperbole pour un orbiteur direct, mais reste **refusée** pour une lune ou un système planète + lunes, alors que la
  physique donnerait une fuite (passer d'abord la région en N-corps) ; aucune interaction entre régions
  (ADR-0013 option A) ; ni 1PN ni aplatissement ni marée.
- **Règles des orbiteurs massifs (implémentées en P7, préalables à `set-fidelity` vers analytique en P5)** :
  (1) GM de chaque orbite = `GM_primaire + GM_objet` (mouvement relatif exact du problème à deux corps ; avec
  `GM_primaire` seul, une Jupiter héliocentrique a `δμ/μ = 9,5 × 10⁻⁴`, d'où un moyen mouvement faux de ~2 δμ/μ,
  soit ~1,2 × 10⁻² rad, ~9 × 10⁹ m de retard par orbite) ; un `SetProperty` de GM sur un orbiteur recalcule alors son
  orbite (état continu) ; (2) vitesse du mouvement rectiligne du primaire = vitesse du barycentre de la région
  `Σ GMᵢ vᵢ / Σ GMᵢ`, fixée à la construction (un `AddObject` massif ou un GM d'orbiteur modifié ne la recalculent pas), pas la vitesse instantanée du primaire, qui contient son mouvement de reflet (Soleil : ~12 m/s
  dû à Jupiter, soit une dérive fictive de 0,26 au par siècle de tout le système). Le mouvement de reflet du
  primaire (≤ ~0,01 au pour le Soleil) est alors ignoré, limite à documenter. Sans ces deux règles, la région
  analytique reste réservée aux objets de masse négligeable devant le primaire (système fictif de CA-51 :
  GM_planète/GM_étoile = 2,5 × 10⁻⁶).
- **Niveau figé** (`world::FrozenRegion`) : chaque objet garde l'état qu'il avait à la construction ; le temps n'a aucun
  effet. Le vecteur d'état (vitesse comprise) est conservé tel quel pour qu'un retour vers un niveau dynamique reparte
  de l'état exact (saut nul) ; la vitesse affichée d'un objet figé n'est donc pas un mouvement.
- **Passage vers N-corps** : l'état est recopié bit à bit depuis `ancien.state(i, t)` (saut nul) ; le constructeur du
  propagateur N-corps est le lot P3. Le primaire de la région N-corps est placé à l'indice 0 de `RegionBuild::bodies`
  (règle 1 du primaire ci-dessus) ; un primaire sans GM > 0 est refusé (`SimError::PrimaryWithoutMass`).
- **Repère d'univers** : centré sur Sgr A\*, axes ICRS (construction recommandée de [constantes.md](constantes.md#soleil-dans-la-galaxie-enf-21-ca-50)) ;
  l'origine de la région du système solaire est la position galactique du Soleil
  (`model::galactic::solar_system_origin`). La position locale d'un objet reste un `f64` dans le repère de sa région.

## Déterminisme

Conditions nécessaires au rejeu bit-identique sur une même machine et un même navigateur (ENF-08, EF-31) :

- **La suite des pas ne dépend que de l'état et du journal d'événements**, jamais de l'horloge réelle, de la vitesse du
  temps, de la pause ou du rendu. Le rendu lit l'état du dernier pas ou une interpolation (sortie dense) **sans couper
  le pas**. `stepTo` n'est appelé qu'aux instants d'événement ou de contact.
- Ordre de sommation fixe (boucles par index croissant, paires `i < j`), pas de réduction parallèle, pas d'itération sur
  un ensemble non ordonné.
- Aucune source aléatoire ni horloge dans le noyau. Les tirages aléatoires des scénarios de test utilisent un générateur
  à graine enregistrée dans le scénario.
- Fonctions transcendantes : la boucle d'intégration n'utilise que `+ − × ÷` et `Math.sqrt` (IEEE 754 exige un
  arrondi correct pour la racine carrée ; ECMA-262 classe toutefois `Math.sqrt` parmi les fonctions à approximation
  laissée à l'implémentation — **NON VÉRIFIÉ**, sans conséquence pour le déterminisme sur un même moteur). `Math.cbrt`,
  `Math.pow`, `Math.log10` ne sont utilisés qu'aux événements (rayon, étoiles), jamais dans la boucle de force.
- Les instants d'événement sont stockés en `epochTdbS` float64 dans le journal ; la conversion UTC → TDB d'une saisie
  est faite une seule fois, à la création de l'événement.

## Snapshots et reprise

- Un snapshot contient **l'état complet de l'intégrateur** (liste de la section Interface), pas seulement positions et
  vitesses : sans les `b`, `e`, `dt` et résidus de sommation compensée, la reprise suivrait une autre suite de pas et
  EF-08 / EF-15 (bit-identique) échoueraient.
- Snapshots pris en fin de pas accepté. Restaurer puis rejouer le même journal redonne exactement la même suite de pas.
- **Paramètres de pas dans l'état de reprise** (ajout du 2026-10-20, pour ADR-0015) : le snapshot porte aussi les
  valeurs **en vigueur** des paramètres qui bornent ou fixent la suite des pas, et non leur valeur par défaut, car la
  règle générale de [masses-tests-pas-decouples.md § 2.4](masses-tests-pas-decouples.md#24-pas-maximal--imposé-par-le-forçage-de-mercure)
  recalcule `dt_max` des masses-tests après tout événement qui modifie les corps massifs :

| Élément | Portée | Pourquoi |
|---|---|---|
| `dt_max` de l'intégrateur massif (`dtMaxS`, 1 année julienne par défaut) | Scène | Plafonne `dt_new` (§ Contrôle du pas) ; une autre valeur change la suite des pas dès qu'il mord |
| `dt_max` des masses-tests (32 j en E1.1) | Scène | Fixe les niveaux `dt_ℓ = dt_max / 2^ℓ` et la grille des blocs ; une autre valeur change tous les sous-pas |
| `ε`, facteur de sécurité 0,25, seuil et nombre max d'itérations du correcteur, `ℓ_max`, η du limiteur | Scène | Mêmes raisons ; constants en E1.1, enregistrés pour qu'un changement futur de défaut ne casse pas un ancien snapshot |
| Origine de grille `t_g` | Scène | Déjà exigé ([masses-tests-pas-decouples.md § 2.3](masses-tests-pas-decouples.md#23-pas-par-blocs-dyadiques--block-time-steps-)) |

  Contrôle : restaurer un snapshot dans un noyau dont le `dt_max` par défaut diffère (p. ex. 16 j) puis rejouer 1 an doit
  donner un état bit-identique à la référence (EF-08) ; un snapshot sans ces champs est refusé, pas complété par défaut.
  **Repli après refus** (ajout du 2026-10-21) : reprendre au snapshot complet antérieur le plus récent, sinon à l'ancre
  du scénario (état initial T0 ou saut de date EF-07) en rejouant le journal d'événements ; jamais à partir de valeurs
  par défaut. Les deux chemins redonnent le même état bit à bit (même état de départ, même journal, ENF-08), seul le
  temps de calcul diffère. Recommandation pour le type de snapshot (ADR-0015) : ces paramètres sont des **champs
  obligatoires** (pas d'`Option`, pas de `#[serde(default)]`), pour que l'absence soit une erreur de désérialisation et
  non une valeur silencieusement remplacée.
- Saut de date (EF-07) : réinitialisation depuis l'état Horizons de la grille au jour TDB ≤ date demandée, puis
  intégration jusqu'à l'instant exact (< 1 jour ; erreur d'intégration ~10⁻⁶ m, négligeable). Le saut démarre un
  nouveau scénario (nouvel état initial).
