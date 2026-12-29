# Fin d'une étoile, rupture par marée, visiteurs, rapport de système, avance longue (E2.2a)

_Version : 2026-12-24, § 4 précisé le 2026-12-28 (groupes d'étoiles, étoile seule, plus aucune étoile), relecture du lot A4a le 2026-12-29 (§ 1.1 unité, § 1.7 astres concernés, § 1.9 contact avec un reste), relecture du lot A5a le même jour (§ 3.1 : passage de 1I, niveau analytique). Propriétaire : `astrophysicist`. Tolérances : `TOL-89` à `TOL-99`, `TOL-106` ([tolerances.md](tolerances.md#événements-et-avance-longue-e22a)).
Exigences EF-38, 39, 56, 63 à 66 ; décisions D177 à D184 ; [ADR-0033](../adr/0033-temps-au-dela-de-2076-avance-et-bond.md). Options écartées : [options-e2.2.md](options-e2.2.md)._

Hors de ce fichier (E2.2b) : âge et vieillissement d'une étoile, vent, bond. Une valeur marquée **convention** est un choix de Pandora, sans loi
publiée derrière. Cas chiffrés : `tools/physics-lab/e22_event_cases.py`, `e22_visitors.py`, `e22_resonant_asteroids.py`, `e22_open_points.py`.

## Sources

| Réf. | Source | Ce qui a été lu |
|---|---|---|
| [H00] | Hurley, Pols, Tout 2000, MNRAS 315:543, doi:10.1046/j.1365-8711.2000.03426.x | arXiv:astro-ph/0001295, équations et coefficients à Z = 0,02 |
| [F12] | Fryer et al. 2012, ApJ 749:91, doi:10.1088/0004-637X/749/1/91 | arXiv:1110.1726, § 4.2 (« rapid »), § 4.3 (« delayed »), masse gravitationnelle, impulsion |
| [DM25] | Disberg, Mandel 2025, ApJL, doi:10.3847/2041-8213/adf286 | arXiv:2505.22102, texte et Table 1 |
| [SU16] | Sukhbold et al. 2016, ApJ 821:38, doi:10.3847/0004-637X/821/1/38 | arXiv:1510.04643, énergies d'explosion |
| [SM09] | Smartt 2009, ARA&A, doi:10.1146/annurev-astro-082708-101737 | arXiv:0908.0700 : masse minimale 8 ± 1 M☉ |
| [J17] | Janka 2017 | arXiv:1702.08825 : neutrinos |
| [MI21] | Miller et al. 2021 | arXiv:2105.06979 : rayon d'une étoile à neutrons |
| [KA11] | Kaplan et al. 2011, ApJ 736:117 | arXiv:1105.4178, résumé, § 3.2 et Table 5 : éclat visible d'étoiles à neutrons isolées |
| [MP20] | Malamud, Perets 2020, MNRAS, doi:10.1093/mnras/staa142 | arXiv:1911.12068, équations de la rupture |
| [MI18] | Micheli et al. 2018, Nature, doi:10.1038/s41586-018-0254-4 | Prépublication ESO : ajustements de l'accélération de 1I |
| [SBDB] | https://ssd-api.jpl.nasa.gov/sbdb.api?sstr=1I (2I, 3I) | Paramètres du modèle, lus le 2026-12-24 |
| [HOR] | API Horizons, vecteurs barycentriques ICRF, TDB | 1I, 2I, 3I, lus le 2026-12-24 |
| [VCW11] | Vondrák, Capitaine, Wallace 2011, A&A 534:A22 ; corrigendum 541:C1 | **Article non lu.** Coefficients et domaine repris de ERFA `ltpequ.c` (en-tête et code lus) |
| [APP] | https://ssd.jpl.nasa.gov/planets/approx_pos.html | Table 2a : taux de longitude moyenne, 3000 av. J.-C. à 3000 |
| [EM] | Polynômes de ΔT d'Espenak et Meeus (NASA) | Formules appliquées par le script |

Holsapple et Michel 2006, 2008 : **non lus en entier**. Aucune taille limite n'est donc fixée pour les petits corps (§ 2.1).

## 1. Supernova forcée

### 1.1 Décision

| Étoile de masse `M0` | Résultat | Marque |
|---|---|---|
| `M0 < 8,2033 M☉` | Entièrement détruite, aucun reste | « hors modèle » |
| Au-dessus, reste avec explosion (tableau § 1.3) | Explosion et reste | « avancée par vous » |
| Au-dessus, effondrement direct (`f_fb = 1`) | Texte « le modèle prévoit un trou noir sans explosion » ; l'explosion forcée reste possible et laisse une étoile à neutrons | « hors modèle » |

- **Unité** : dans tout le § 1, `GM☉` désigne la valeur nominale `(GM)☉ᴺ = 1,3271244 × 10²⁰ m³/s²` (IAU 2015 B3), à l'aller (`M = μ/(GM)☉ᴺ`) comme au retour (`μ = M (GM)☉ᴺ`), même pour le Soleil. Écart avec le
  `GM` de DE440 : 3,11 × 10⁻¹⁰ relatif, donc `M0` = 1,000000000311 pour le Soleil réel. Le bilan en `μ` reste exact.
- `M0` = masse de l'étoile à `t_e`, en `μ/GM☉` : une étoile créée est supposée neuve en E2.2a. Après fusion ou modification, le modèle d'étoile isolée
  s'applique à la nouvelle masse, « estimation ».
- Deux étoiles ordinaires qui se touchent fusionnent (EF-25) sans exploser : « pas d'explosion : deux étoiles ordinaires forment une étoile plus
  massive. Vous pouvez la faire exploser. »
- Une planète que l'étoile touche déjà est absorbée par la collision ordinaire, avant l'événement. **L'étoile ne gonfle pas avant d'exploser** : aucune
  planète n'est portée dans son enveloppe. Si `|r_i − r_★| < R_max(M0)`, la fiche dit « dans la nature, l'étoile l'aurait sans doute avalée avant ».

### 1.2 Fin de vie [H00]
Seuil : `M_c,BAGB = (b36 M^b37 + b38)^(1/4)`, avec `b36 = 0,1445216⁴`, `b37 = 4 × 1,304129`, `b38 = 0,5114149⁴` ; l'étoile explose si `M_c,BAGB ≥ 2,25 M☉`, soit
**`M0 ≥ 8,203308 M☉`** (Z = 0,02), cohérent avec 8 ± 1 M☉ observé [SM09].

`M_f` (masse avant l'effondrement, vent compris), `M_CO` (cœur de carbone-oxygène), `R_max` (rayon maximal atteint) : table, interpolation **linéaire** en `M0`.
À embarquer telle quelle : l'évolution complète n'a pas à être portée en Rust pour E2.2a.

| M0 | M_f | M_CO | R_max (R☉) | M0 | M_f | M_CO | R_max | M0 | M_f | M_CO | R_max |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 8,2033 | 7,611 | 1,440 | 676 | 19,4 | 9,811 | 4,728 | 1551 | 36 | 9,467 | 7,230 | 1984 |
| 8,3 | 7,917 | 1,440 | 528 | 20 | 8,443 | 5,008 | 1746 | 40 | 9,823 | 7,517 | 2114 |
| 8,5 | 8,095 | 1,456 | 513 | 20,5 | 7,198 | 5,251 | 1939 | 45 | 10,202 | 7,822 | 2258 |
| 9 | 8,502 | 1,590 | 597 | 21 | 7,283 | 5,502 | 2005 | 48 | 10,409 | 7,983 | 2337 |
| 10 | 9,301 | 1,867 | 766 | 21,9 | 7,599 | 5,978 | 2106 | 50 | 9,468 | 7,231 | 2362 |
| 11 | 10,069 | 2,153 | 925 | 22 | 7,639 | 5,555 | 1413 | 51 | 9,054 | 6,899 | 2369 |
| 12 | 10,806 | 2,445 | 1064 | 23 | 8,054 | 5,875 | 1442 | 52 | 8,604 | 6,539 | 719 |
| 13,2 | 11,654 | 2,802 | 1195 | 24 | 8,469 | 6,196 | 1493 | 54 | 8,760 | 6,664 | 445 |
| 13,3 | 9,684 | 2,832 | 1316 | 24,1 | 8,197 | 6,215 | 1498 | 57 | 8,989 | 6,847 | 366 |
| 14 | 9,835 | 3,043 | 1391 | 25 | 8,279 | 6,280 | 1542 | 60 | 9,200 | 7,017 | 328 |
| 15 | 9,780 | 3,348 | 1489 | 26 | 8,379 | 6,360 | 1589 | 65 | 9,514 | 7,268 | 290 |
| 16 | 9,577 | 3,657 | 1566 | 28 | 8,598 | 6,535 | 1678 | 70 | 9,786 | 7,487 | 266 |
| 17 | 9,500 | 3,968 | 1604 | 30 | 8,827 | 6,718 | 1762 | 80 | 10,228 | 7,843 | 235 |
| 18 | 9,554 | 4,282 | 1603 | 32 | 9,055 | 6,900 | 1841 | 90 | 10,587 | 8,120 | 215 |
| 19 | 9,742 | 4,598 | 1568 | 34 | 9,269 | 7,071 | 1915 | 100 | 10,877 | 8,341 | 202 |

- **Domaine** : ajustements valables de 0,5 à 50 M☉ ; de 50 à 100 M☉, « extrapolé » ; au-delà, valeurs de 100 M☉ (**convention**), « hors du domaine du modèle ».
- **Erreur** : interpolation contre calcul direct tous les 0,25 M☉, au pire 8,8 % (`M_f`) et 7,7 % (`M_CO`), sans doute aux sauts de 13,25 et 22 M☉.
  L'erreur du modèle lui-même (vents, rotation, métallicité) est plus grande et non chiffrée ici.
- **Contrôle du portage** : avec les réglages d'AMUSE, une étoile de 5 M☉ rend les dates et masses de son test publié (104,0 à 121,5 Ma ; reste de 0,997 M☉).
  La branche massive n'a pas de contrôle externe aussi serré.
- Réglages : `A_He = 7,66 × 10⁻⁵`, vent des étoiles d'hélium × 1, comme dans l'article.

### 1.3 Reste [F12], recette « rapid »
Masses en M☉. `M_p = 1,0` (proto-étoile). Masse qui retombe `M_fb = f_fb (M_f − M_p)` :

| M_CO | Règle |
|---|---|
| < 2,5 | `M_fb = 0,2` |
| [2,5 ; 6) | `M_fb = 0,286 M_CO − 0,514` |
| [6 ; 7) | `f_fb = 1` : effondrement direct |
| [7 ; 11) | `f_fb = a1 M_CO + b1`, `a1 = 0,25 − 1,275/(M_f − M_p)`, `b1 = 1 − 11 a1` |
| ≥ 11 | `f_fb = 1` (non atteint à Z = 0,02) |

```
M_bar = M_p + M_fb
M_NS  = (−1 + √(1 + 0,3 M_bar)) / 0,15          (racine de M_bar − M = 0,075 M²)
si M_NS ≤ 2,5 : étoile à neutrons, M_reste = M_NS ; sinon trou noir, M_reste = 0,9 M_bar
M_ej = M0 − M_bar   ;   M_ν = M_bar − M_reste   ;   M0 = M_reste + M_ej + M_ν
effondrement direct forcé : M_fb = 0,2, donc étoile à neutrons
sous le seuil : M_reste = 0, M_ej = M0, M_ν = 0
```

`M_ej` contient le vent que l'étoile n'a pas eu le temps de perdre. **Conséquence à dire** : une explosion forcée perd plus de masse d'un coup qu'une fin
naturelle, et libère donc plus de planètes. Pour un trou noir, `M_ν` est l'énergie de liaison perdue au sens de [F12].

Nature selon `M0` : étoile à neutrons de 8,2033 à 23,39 ; **effondrement direct de 23,39 à 33,17 et de 50,70 à 59,70** ; trou noir avec explosion
faible de 33,17 à 50,70 et au-delà de 59,70. La place de ces îlots dépend de la recette : texte « estimation », jamais une prédiction pour une étoile réelle.

**Pourquoi « rapid »** et non « delayed », conseillée dans options-e2.2.md : « delayed » ne donne d'effondrement direct que pour `M_CO ≥ 11`, jamais atteint
ici (maximum 8,34). EF-56 (5) n'aurait alors aucun cas. Les deux recettes sont publiées et dans le script ; « delayed » donne par exemple 1,626 M☉ à 15,
des trous noirs de 2,977 à 20 et 5,621 à 40.

| M0 | Nature | M_reste | M_bar | f_fb | M_ej | M_ν | Rayon (m) |
|---|---|---|---|---|---|---|---|
| 8,25 | neutrons | 1,107936 | 1,200000 | 0,029591 | 7,050000 | 0,092064 | 12 450 |
| 10 | neutrons | 1,107936 | 1,200000 | 0,024093 | 8,800000 | 0,092064 | 12 450 |
| 15 | neutrons | 1,314028 | 1,443528 | 0,050516 | 13,556472 | 0,129500 | 12 450 |
| 20 | neutrons | 1,701225 | 1,918288 | 0,123376 | 18,081712 | 0,217063 | 12 450 |
| 23 | neutrons | 1,896497 | 2,166250 | 0,165332 | 20,833750 | 0,269753 | 12 450 |
| 28, prévu sans explosion | trou noir | 7,738200 | 8,598000 | 1 | – | – | 22 852,8 |
| 28, forcée | neutrons | 1,107936 | 1,200000 | 0,026323 | 26,800000 | 0,092064 | 12 450 |
| 40 | trou noir | 5,923078 | 6,581198 | 0,632574 | 33,418802 | 0,658120 | 17 492,3 |
| 60 | trou noir | 5,501857 | 6,113175 | 0,623558 | 53,886825 | 0,611318 | 16 248,4 |

**Propriétés du reste**
- Rayon : étoile à neutrons 12,45 km pour toute masse ([MI21] : 12,45 ± 0,65 km à 1,4 M☉, 12,35 ± 0,75 à 2,08) ; trou noir `2μ/c²`. Le contrôle « rayon plus
  petit que Schwarzschild » doit accepter l'égalité.
- Luminosité : étoile à neutrons `0,02 M^(2/3)/max(t ; 0,1)²` L☉, `t` en millions d'années [H00], donc constante en E2.2a, « estimation » ; trou noir 0. Température et éclat : § 1.8.
- Même identité que l'étoile ; elle reste primaire si elle l'était (terme 1PN). Étoile détruite sans reste : règles « sans primaire »
  ([evenements-corps-massifs.md § 5.3](evenements-corps-massifs.md#53-sans-primaire)).
- Orbite à quelques rayons de Schwarzschild : capture relativiste non modélisée ; 1PN hors domaine. Contact au rayon seulement.

### 1.4 Impulsion [DM25]
```
ln v = 5,60 + 0,68 z   (v en km/s), z normal réduit, retirage tant que |z| > 3   (convention)
direction isotrope : cos θ = 1 − 2 u1, φ = 2π u2
f = 1 si M_fb ≤ 0,2, sinon 1 − f_fb
v_k = v × f                      vitesse d'impulsion : seule vitesse montrée et enregistrée
v_reste = v_étoile + v_k n̂
```
- Valeurs publiées : 5,60 ± 0,12 et 0,68 ± 0,10 (résumé, Table 1 et texte ; la conclusion imprime 0,69). Médiane de la loi écrite ci-dessus : `e^5,60` = 270 km/s.
  Troncature : 35 à 2 080 km/s.
- Loi mesurée sur des pulsars isolés jeunes : valable pour une étoile à neutrons ; pour un trou noir, réduction `1 − f_fb` de [F12]. Direction isotrope : supposée.
- Tirage à la **création** de l'événement, depuis sa graine, dans l'ordre fixe `z` (et ses retirages), `u1`, `u2`. Vitesse `v_k` et direction sont écrites dans
  l'événement, montrées et modifiables. Le rejeu lit ces valeurs, il ne retire jamais. Fonctions de `libm`.
- **La vitesse enregistrée est celle d'après la réduction** (`v_k`). `f` est calculé une fois, avec la masse connue à la validation du formulaire, et n'est **jamais**
  réappliqué à `t_e`, même si la masse a changé entre-temps (le reste, lui, est calculé avec la masse à `t_e`) : la valeur montrée est toujours celle qui s'applique (**convention**).
- **Vitesse saisie** : appliquée telle quelle, sans réduction, pour une étoile à neutrons comme pour un trou noir ; marque « choisi par vous ». Modifier la direction seule ne change pas la
  vitesse. Bornes : `v_k ≥ 0`, et `|v_étoile + v_k n̂| < 0,1 c` à `t_e`. Revenir au tirage redonne les valeurs de la même graine.
- Explosion planifiée sous le seuil : tirer et enregistrer quand même, avec `f = 1`. L'impulsion est ignorée si l'étoile est encore sous le seuil à `t_e`, appliquée si une fusion l'a fait passer au-dessus.
- Étoile détruite sans reste ou effondrement direct non forcé : pas d'impulsion.

| `M0`, tirage `z = 0` (270,4264 km/s) | f | `v_k` montrée et appliquée (km/s) |
|---|---|---|
| 10 | 1 | 270,4264 |
| 15 | 0,949484 | 256,7656 |
| 20 | 0,876624 | 237,0623 |
| 28, forcée | 1 | 270,4264 |
| 40 | 0,367426 | 99,3618 |
| 40, l'utilisateur saisit 270 | sans objet | 270 |
| 15 à la validation, 20 à `t_e` après une fusion | 0,949484 | 256,7656 |

### 1.5 Application à `t_e`
1. Synchroniser à `t_e` ; lire `μ0`, `r_★`, `v_★`.
2. Calculer reste et impulsion (§ 1.3, 1.4). `μ_reste = M_reste GM☉`.
3. Remplacer `μ`, rayon, luminosité et nature ; `r_★` inchangé, `v_★` augmentée de l'impulsion. Sans reste : retirer l'étoile.
4. **Aucune autre vitesse ne change.** Reconstruire l'intégrateur ([evenements-corps-massifs.md § 2](evenements-corps-massifs.md#2-procédure-à-t_e)).
5. Énergie reçue (§ 1.7), rapport (§ 4).

Les ejecta emportent leur masse et leur quantité de mouvement : `Σμ` et `Σμv` du système sautent, ce n'est pas une fuite numérique. Pas de recentrage.

### 1.6 Orbites après la perte de masse
Orbite nouvelle = orbite osculatrice du même `r` et de la vitesse relative `v` (moins l'impulsion), sous `μ' = μ_reste + μ_i`. Départ circulaire, sans impulsion,
`x = μ'/μ` : `a'/a = x/(2x − 1)`, `e' = (1 − x)/x` ; libérée si `x ≤ 1/2`.

Planète d'essai sans masse, étoile de 10 M☉, `a` = 1 au :

| Cas | a (au) | e | v∞ (km/s) |
|---|---|---|---|
| Reste 7, circulaire : liée | 1,750000000 | 0,428571429 | – |
| Reste 1,4, circulaire : libérée | −0,194444444 | 6,142857143 | 79,920715 |
| Reste 7, e = 0,3 au périastre | 4,900000000 | 0,857142857 | – |
| Reste 5, e = 0,3 à l'apoastre | 2,166666667 | 0,400000000 | – |
| Reste 7, impulsion de 20 km/s vers la planète | 1,972327283 | 0,525064289 | – |

**Domaine de la perte instantanée** : `t_ej ≪ P`. Contre une sphère d'ejecta homogène en expansion (0,7 × 10⁴⁴ J), l'écart relatif sur `a` est de 3,6 × 10⁻⁴,
3,6 × 10⁻⁵ et 3,7 × 10⁻⁶ à 0,1, 1 et 10 au (10 → 7 M☉), et de 1,1 × 10⁻³ à 1 au (15 → 1,314 M☉). Très inférieur à l'incertitude sur le reste.
Cet écart porte sur `a` seul. La direction de la vitesse change davantage : 6,3 km/s, soit 5 %, à 1 au pour 15 → 1,314 M☉ ([effets-visuels.md § 1.6](effets-visuels.md#16-orbites-changées-avant-larrivée-de-la-matière)).
**Ignoré** : poussée des ejecta sur les planètes (ordre de grandeur calculé : ~5 km/s pour la Terre à 1 au, ~70 m/s pour Jupiter à 5,2 au), matière arrachée,
effet sur une étoile compagne.

### 1.7 Énergie reçue
```
E = 2,03 × 10⁴⁴ J                               (borne haute, toute explosion)
F_i = E / (4π d_i²)      E_i = F_i π R_i²       d_i = |r_i − r_★| à t_e
E_liaison,i = 0,6 G M_i²/R_i = 0,6 μ_i² / (G R_i)     rapport_i = E_i / E_liaison,i
```
- [SU16] : énergies de 0,11 à 2,03 × 10⁵¹ erg, typiquement 0,7 × 10⁵¹. La borne haute est nécessaire : « rapport < 1 » doit vouloir dire « insuffisant ».
  Options-e2.2.md utilisait 10⁴⁴ J. Même `E` sous le seuil (**convention**, « hors modèle »).
- Formule de liaison d'une sphère uniforme, plus basse que la vraie : le rapport reste une borne haute. Lumière : ~1 % en plus, ignorée. Neutrinos : ~100 fois
  plus d'énergie, mais ils traversent la planète [J17].
- **Astres concernés** : planètes, lunes et planètes naines d'au moins 500 km de rayon, soit ceux que « Détruire » accepte (§ 2.1). Pas les amas de débris : `E_liaison` suppose une sphère entière, déjà défaite. Pas les petits corps.
- `μ_i` doit être celui de l'astre, pas de son système. Pluton est le seul écart notable : le `GM` du système (975,5 km³/s², contre 869,3 pour Pluton seul) rend le rapport 1,26 fois trop bas, donc plus une borne haute. Sans effet
  sur la mention à moins de 667 au.
- Affiché pour tous ces astres, autres systèmes compris, sans retard de propagation. « Destruction possible, estimation » **si et seulement si**
  `rapport ≥ 1`. Aucun astre n'est retiré. Aucun seuil de destruction n'est publié.

| Cas | F (J/m²) | E_i (J) | E_liaison (J) | Rapport |
|---|---|---|---|---|
| Terre, 1 au | 7,218307 × 10²⁰ | 9,204529 × 10³⁴ | 2,241883 × 10³² | 410,571 |
| Terre, 2 au | 1,804577 × 10²⁰ | 2,301132 × 10³⁴ | 2,241883 × 10³² | 102,643 |
| Terre, 30 au | 8,020341 × 10¹⁷ | 1,022725 × 10³² | 2,241883 × 10³² | 0,45619 |
| Jupiter, 5,2 au | 2,669492 × 10¹⁹ | 4,098921 × 10³⁵ | 2,063768 × 10³⁶ | 0,198613 |

Rapport 1 à 20,263 au (Terre) et 2,317 au (Jupiter). À 4,2465 années de lumière : 1,0009 × 10¹⁰ J/m².

### 1.8 Température et éclat d'une étoile à neutrons
```
L/L☉ᴺ = 0,02 M^(2/3) / 0,1²          M = masse du reste (M☉), § 1.3
T     = 5772 K × [ (L/L☉ᴺ) / (R/R☉ᴺ)² ]^(1/4)      R = 12 450 m, R☉ᴺ = 6,957 × 10⁸ m
éclat = ρ_V(T), branche « au-dessus de 44 900 K » de creation-astres.md § 7, inchangée ;  E = E☉(d) ρ_V(T) (R/R☉ᴺ)²
```
- **Rien à écrire de neuf au rendu** : publier `R` et `T` comme pour toute étoile. La forme normalisée ([creation-astres.md § 1](creation-astres.md#1-étoile-créée)) redonne `L`. Ne jamais
  appliquer à un reste les lois masse-rayon et masse-température des étoiles ordinaires ; si sa masse change, reprendre ces formules avec la nouvelle.
- **Couleur** : `stars::color`, bornée à 25 000 K, donc blanc bleuté. À ces températures, tout le visible suit déjà la loi de Rayleigh-Jeans : la teinte ne dépend plus de `T`.
- **Affiché** : température à deux chiffres significatifs, « 1,7 million de K », avec « estimation » ; éclat avec TX-14 (« extrapolé »). Trou noir : pas de température, pas d'éclat.

| Reste (M☉) | L (L☉ᴺ) | T (K) | `ρ_V` | `E/E☉` à distance égale | Magnitude absolue V |
|---|---|---|---|---|---|
| 1,107936 | 2,141443 | 1 650 552 | 4 863,146 | 1,557442 × 10⁻⁶ | 19,33 |
| 1,314028 | 2,399384 | 1 698 156 | 5 004,508 | 1,602714 × 10⁻⁶ | 19,30 |
| 1,701225 | 2,850173 | 1 772 844 | 5 226,297 | 1,673743 × 10⁻⁶ | 19,25 |
| 1,896497 | 3,064301 | 1 805 242 | 5 322,507 | 1,704555 × 10⁻⁶ | 19,23 |

- **Raccord vérifié** : à 44 900 K, `ρ_V` = 98,5553 des deux côtés. Un corps noir pur (rapport des lois de Planck à 555,5 nm, 5 772 K au dénominateur) y donne 112,605, et 5 717,9 au lieu de 5 004,5 pour
  1,314 M☉ : le même écart de 14 % (0,14 magnitude) partout au-dessus du nœud. L'extrapolation ne diverge donc pas.
- **Ce que l'on voit** : l'étoile émet 2 à 3 fois la puissance du Soleil, presque toute en rayons X. En lumière visible, ses planètes en reçoivent 600 000 fois moins que du Soleil : elles paraissent
  noires, alors que leur température d'équilibre vaut 1,2 à 1,3 fois celle que donnerait le Soleil à la même distance. Ce n'est pas un défaut. Cette température suppose l'albédo du visible, faux en rayons X : « estimation ».
- **Validité** : ordre de grandeur. Sept étoiles à neutrons isolées réelles, plus froides (45 à 104 eV, contre 146 ici), brillent en lumière visible 5 à 12 fois plus que le corps noir ajusté à leurs rayons X, et
  l'une d'elles 50 fois, sans explication admise [KA11] : l'éclat calculé est sans doute trop faible de 1,7 à 2,7 magnitudes.
- **Ignoré** : décalage vers le rouge gravitationnel (`√(1 − 2μ/(Rc²))` = 0,83 pour 1,314 M☉), atmosphère, champ magnétique, émission de pulsar, nébuleuse, refroidissement.

### 1.9 Contact avec un reste
**Règle** : si l'un des deux corps d'une fusion est un reste, le corps fusionné est un reste, quels que soient les masses et le survivant. C'est un trou noir si l'un des deux l'était ou si la masse totale
dépasse 2,5 M☉ ; sinon une étoile à neutrons. Rayon, luminosité et température : § 1.3 et § 1.8 à la masse totale.

- Inchangés ([impacts.md](impacts.md#fusion-parfaite-ef-25)) : masse totale, barycentre, identité. Le survivant est donc le primaire, sinon le plus lourd ; **seule sa nature change**. Il prend les marques de l'explosion que portait le reste absorbé.
- Un trou noir ne disparaît pas dans une étoile. Une étoile à neutrons avalée par une étoile massive accrète vite et dépasserait sa masse limite en minutes ou en heures (Cheong, Radice, Fryer 2026, arXiv:2604.23503) ; Hutchinson-Smith
  et al. 2024 (doi:10.3847/1538-4357/ad88f3) obtiennent aussi un trou noir. Contre-exemple : Williams et al. 2025 (doi:10.3847/1538-4357/ae100d) forment des objets stables (étoile à neutrons au centre d'une enveloppe). **Résumés lus seulement.**
- **Convention, borne haute** : toute la masse est gardée. Hutchinson-Smith et al. trouvent que presque toute l'enveloppe est chassée. Les orbites restent donc plus liées que dans la nature. Aucune part éjectée n'est inventée.
- Mention : « Fusion avec un reste : estimation. Toute la masse est gardée ; en réalité, une grande part de l'étoile serait sans doute éjectée. » Ni « hors modèle » (contact naturel), ni « pas d'explosion ». Seulement si l'autre corps est une étoile ou un reste : une planète qui tombe sur un reste ne la porte pas.
- Vitesse relative `v² > 10⁻³ c²` au contact (petit corps sur une étoile à neutrons : 0,56 c) : mention « 1PN hors domaine » ; l'énergie newtonienne y est 24 % trop basse, et n'a plus de sens au rayon d'un trou noir.

| Survivant | Absorbé | Résultat | Rayon (m) |
|---|---|---|---|
| Étoile 15 M☉ | Trou noir 5,923078 | Trou noir, 20,923078 M☉ | 61 791,1 |
| Étoile primaire 1 M☉ | Étoile à neutrons 1,314028 | Étoile à neutrons, 2,314028 M☉ | 12 450 |
| Étoile 1,4 M☉ | Étoile à neutrons 1,314028 | Trou noir, 2,714028 M☉ | 8 015,2 |

## 2. Rupture par marée

### 2.1 Qui, quand
- **Rompus** : planètes, lunes, et planètes naines (`dwarf_planet`) de rayon ≥ 500 km (Pluton). **Avertis seulement** : astéroïdes, comètes, météores, visiteurs,
  planètes naines plus petites (Cérès), Pallas, Vesta. Texte : « sous la limite de marée d'un corps fluide ; sa cohésion est inconnue, la rupture n'est pas calculée ».
  Le seuil de 500 km est une **convention** : pression centrale `3μ²/(8πG R⁴)` de 678 MPa pour Pluton, plus que Charon (149 MPa), qui est rompu comme lune. Cérès
  (144 MPa) est écartée par choix de périmètre (EF-65 (5)), pas par la physique.
- **Étoiles** : jamais rompues en E2.2a, mais averties, avec leur propre texte : « sous la limite de marée ; perte de matière d'une étoile non calculée ». Jamais le
  texte des petits corps. **Restes** (étoile à neutrons, trou noir) : ni rupture ni avertissement. Naine blanche : à trancher en E2.2b.
- Critère : `d ≤ a_fluide = 2,456 R_S (μ_P/μ_S)^(1/3)`, paires de [R-1](impacts.md#limite-de-roche-ef-29b). Entrée R-2 (a) : à l'instant du franchissement. Entrée R-2 (b)
  (corps posé ou événement) : à `t_e`.
- **Contact prévu (R-3) : l'impact l'emporte**, aucune rupture. Le rapport d'impact garde la mention de marée.
- Localisation : mêmes racine et coupe exacte de pas qu'un contact. Racine arrêtée à 10⁻⁶ s **ou** à l'écart entre deux `f64` voisins, le plus grand des deux
  (61 µs en l'an 12 077).
- Domaine : corps fluide, sans rotation propre, orbite quelconque. La limite d'un corps rigide est plus basse (coefficient 1,442).

### 2.2 Part liée et part échappée [MP20]
État relatif de `S` par rapport à `P` à l'instant de rupture : `r`, `v`, `d = |r|`, `μ = μ_P + μ_S`, `1/a = 2/d − v²/μ`.
```
r_crit = d²/(2a − d)          exact : d + r_crit = 2μ/v²
s = r_crit / R_S              calculer s = (2μ/v² − d)/R_S : pas de cas particulier si a est infini
s ≥ 1  : f = 0, un amas lié       s ≤ −1 : f = 1, un amas échappé
sinon  : f = (1 − s)² (2 + s) / 4                       (part échappée, sphère uniforme : convention)
         z_u = 3 (1 + s)² / (4 (2 + s)) R_S ;  z_b = −f z_u / (1 − f)      (centres de masse des deux parts)
```
[MP20] fige l'énergie de chaque élément à l'instant de rupture : `ε(z) = v²/2 − μ/(d + z)`, `z` compté vers l'extérieur.

**Deux amas si** `0,01 ≤ f ≤ 0,99` **et** `d/R_S ≥ 10` (soit `μ_P/μ_S ≥ 67,5` à la limite) ; sinon un seul (**conventions**). Sous `d/R_S = 10`, les deux amas ne se
séparent pas toujours (18 cas sur 20 à 8).

### 2.3 États des amas
Un amas : même masse, même `r`, même `v`. Deux amas (**construction de Pandora, non publiée**) :
```
κ = min(6 ; 0,35 d/R_S) ;  Z_u = (1 − f) κ R_S ;  Z_b = −f κ R_S
u = r/d ; ŵ = v/|v| ; V = |v|
D = μ/(d + z_b) − μ/(d + z_u)                          écart d'énergie à reproduire
D' = D + μ/(d + Z_u) − μ/(d + Z_b)
w0 = D'/V ; 5 fois : w ← w − ( ((V + (1−f) w)² − (V − f w)²)/2 − D' ) / V
amas échappé : masse f μ_S,        r + Z_u u,  v + (1 − f) w ŵ
amas lié     : masse (1 − f) μ_S,  r + Z_b u,  v − f w ŵ
```
Masse, centre de masse et quantité de mouvement conservés exactement ; aucune impulsion donnée à `P`. L'écart `κ R_S` évite que deux points massifs trop proches restent liés
l'un à l'autre. Si l'un des deux naissait au contact de `P` ou d'un autre corps : un seul amas.

**Erreur** : 20 cas par couple (Terre/Soleil, Jupiter/Soleil, Lune/Terre, `d/R = 10` ; `s` de −0,8 à 0,8, `q/d` de 0,3 à 0,99) : toujours séparés, un lié, un échappé.
Énergie des amas : écart médian 0,2 à 0,4, maximal 1,0 `μR/d²`. **La direction est juste, la vitesse d'échappement ne l'est qu'à un facteur 2 à 3.**

| Terre / Soleil, `d` = 1 084 495 685,512 m | s | f | z_u / R |
|---|---|---|---|
| a = 0,5 au | 1,243030863 | 0 | – |
| a = 1,5 au | 0,412336274 | 0,208274272 | 0,620154 |
| a = 2,6 au | 0,237642769 | 0,325123088 | 0,513406 |
| a = 20 au | 0,030856083 | 0,476865282 | 0,392444 |
| v∞ = 5 km/s | −0,017386021 | 0,513038202 | 0,365249 |
| v∞ = 40 km/s | −1,105591300 | 1 | – |

`f` et `z_u` recalculés par quadrature à 10⁻⁶. **Instant** : a = 2,6 au, périastre 0,7 `a_fluide`, départ à l'aphélie (5,194925 au, 577,321404080 m/s), Newton à deux corps :
franchissement à **66 149 858,218154 s**, périastre à 66 151 781,347480 s, `|dr/dt|` = 270,6 km/s.

### 2.4 Après la rupture
| Sujet | Règle |
|---|---|
| Nature | « Amas de débris » ; mention « dispersion non calculée ». Point massif, rayon à densité constante `R_S (m/M_S)^(1/3)`, `J_n = 0` |
| Nouveau passage sous la limite | Ni nouvelle rupture ni avertissement. En réalité, l'amas s'étirerait en anneau ou en courant : non calculé |
| Contact | Collision et fusion ordinaires |
| Identité | Le plus lourd garde l'identifiant ; à égalité, l'amas lié. L'autre est un nouvel objet |
| Lunes de `S` | Gardent position et vitesse, restent simulées. Système de `S` : ligne « Planète `S` rompue » |
| `S` est une lune d'un système intégré | Un amas : elle reste membre si elle n'a pas de figure propre et si les `ΔJ_n` du système sont nuls. Sinon, ou si deux amas : dissolution |
| Aplatissement de `P`, resté intact | `J_n = 0` vise l'amas, pas `P` : l'amas et les autres lunes subissent toujours J2 et J4 de `P`. L'amas perd toujours les `ΔJ_n` des repliées (note) ; après dissolution, il perd aussi le 1PN de `P` (≤ 6 × 10⁻⁶ du J2 à `a_fluide`) |
| Planète `S` rompue, avec des lunes | Son système est toujours dissous, un ou deux amas : ses `J_n` et les `ΔJ_n` de ses repliées disparaissent. Négligés avec eux : figure propre et 1PN des lunes (Io : 0,01°/an, contre 47°/an pour le J2 perdu) |
| « Forcer la rupture » | Mêmes formules au `d` courant face au corps `P` autour duquel elle tourne (`creation-astres.md` § 6), donc un amas le plus souvent. « Hors modèle » si `d > a_fluide`. `P` est une paire : `μ_P` = somme des deux, `d` compté depuis leur barycentre |
| « Détruire » | Un amas, même masse, même mouvement, « hors modèle » |

**Note, `ΔJ_n`** (calcul du 2026-12-28) : ils ne valent que loin des lunes repliées (`lunes-et-aplatissement.md` § 3.5), or `a_fluide` est en dedans des principales. À `a_fluide`, J2 et J4
font tourner le nœud de 3 537°/an (Io), 3 045°/an (Titan), 372°/an (Triton) : les perdre serait faux. Les `ΔJ_n` y ajouteraient à tort 53 % (Titan), 1,1 % (Triton), < 0,001 % (Jupiter).
Amas de Titan, périastre 81 782 km, apoastre 1 187 070 km, contre des anneaux exacts : l'apside dérive à tort de 0,56° par orbite avec `ΔJ_n`, de 0,001° sans.

Ignoré : autogravité et rotation du corps, chauffage, durée de la rupture, marées de l'amas, gaz.

## 3. Visiteurs

### 3.1 Visiteurs réels
```
a_NG = g(r') [A1 r̂ + A2 t̂ + A3 n̂]                   r = position héliocentrique ; n̂ = (r×v)/|r×v| ; t̂ = n̂×r̂, à l'instant t
g(x) = ALN (x/R0)^(−NM) [1 + (x/R0)^NN]^(−NK)         x en au
r' = |r(t − DT)|                                      à deux corps depuis l'état (r, v) courant ; r' = |r| si DT = 0
A en au/j² : × 149 597 870 700 / 86 400²  → m/s²
```
`DT` > 0 : la force suit la distance qu'avait l'objet `DT` **plus tôt**. Signe vérifié contre Horizons : l'inverser donne > 10⁶ km d'erreur à + 10 ans.
Propagation par variables universelles ; `sim::kepler` reste réservé aux ellipses. Force ajoutée à Newton, 1PN et aux perturbateurs habituels.

| | 1I/ʻOumuamua | 2I/Borisov | 3I/ATLAS |
|---|---|---|---|
| Solution JPL | 16 (Sol. 7c, [MI18]) | 54 (2024-06-24) | 55 (2026-10-21, **temporaire**) |
| A1 (au/j²) | 2,790193364334668 × 10⁻⁷ | 4,859588264027485 × 10⁻⁸ | 4,618075728659534 × 10⁻⁸ |
| σ(A1) | 3,574 × 10⁻⁸ | 4,051 × 10⁻⁹ | 4,838 × 10⁻⁹ |
| A2 | 1,441264159911234 × 10⁻⁸ | 1,879898690951361 × 10⁻⁸ | −9,559184898971008 × 10⁻⁹ |
| A3 | 1,57392261588653 × 10⁻⁸ | 2,835503220128475 × 10⁻⁹ | −8,294590264785863 × 10⁻⁹ |
| DT (j) | 0 | −65,13009704907404 | +28,46530795960495 |
| ALN ; NM ; NN ; NK ; R0 | 0,0408373333128795 ; 2 ; 3 ; 2,6 ; 5 | 1 ; 2 ; – ; 0 ; 1 | 1 ; 2 ; – ; 0 ; 1 |
| Passage, JD TDB (Horizons) | 2458005,994585 | 2458826,053623 | 2460977,982345 |
| Distance au Soleil (km) | 38 304 585,9 | 300 171 607,2 | 202 921 926,6 |
| Distance (au) | 0,256050342 | 2,006523260 | 1,356449297 |

**Mesuré** (départ ~1 an avant le passage ; écart à Horizons en km) :

| | + 30 j | + 1 an | + 10 ans | + 10 ans, sans la force |
|---|---|---|---|---|
| 1I | 0,52 | 2,57 | 19,3 | 1,5 × 10⁷ |
| 2I | 0,065 | 0,26 | 2,83 | 1,5 × 10⁶ |
| 3I | 0,13 | 0,37 | 2,66 | 1,0 × 10⁶ |

- Ces écarts comparent deux calculs du **même modèle**. L'erreur sur la vraie position est plus grande : A1 n'est connu qu'à 13 % (1I), 8 % (2I), 10 % (3I). Afficher `A1 ± σ`,
  le numéro de solution et sa date.
- 1I : « force mesurée, cause débattue ». [MI18] la détecte à 30 σ et n'exige pas de composante transverse.
- Passage : zéro de `r·v` sur les états héliocentriques de Horizons pris à moins de 60 s. Ne pas l'extrapoler à deux corps depuis un état horaire : sur 42 min, la force oubliée décale 1I de + 2,0 s et
  de − 0,3 km (ancienne valeur de ce tableau, 2458005,994608, corrigée le 2026-12-29). 2I et 3I : moins de 0,1 s.
- Ne pas prendre `tp` et `q` de [SBDB] comme vérité : éléments osculateurs, écart d'environ 1 h pour 3I.
- **Masse** : inconnue. Masses-tests, sans masse d'impact : un impact est signalé « énergie inconnue ».
- **Données** : fichier séparé, un état Horizons par an dans 1976-2076, solution consignée. Relire 3I avant la recette.
- **Domaine** : la loi est ajustée sur l'arc observé, quelques mois autour du passage ; ailleurs, extrapolée. Avant 2017, 2019 et 2025 : « trajectoire recalculée, non observée ».
- Soleil retiré : `a_NG = 0`. Luminosité modifiée : `a_NG × L/L☉` (**convention**). Visiteur modifié par l'utilisateur : force gardée.

**Loin du passage (plus de 10 ans avant ou après, avance longue comprise).** Les visiteurs restent suivis, avec la même force. L'erreur du calcul est petite ; c'est l'incertitude publiée de la
force et de l'orbite qui domine, et elle croît comme le temps. Écart entre `A1` et `A1 + σ` (Soleil seul, départ un an avant le passage), puis effet de `σ(e)` et `σ(q)` sur la vitesse à l'infini :

| | + 10 ans (km) | + 100 | + 1 000 | + 10 000 | `σ(e)`, `σ(q)` (km/an) | **Taux affiché `s` (km/an)** | Distance au Soleil à + 10 000 ans (au) |
|---|---|---|---|---|---|---|---|
| 1I | 1,4 × 10⁶ | 1,3 × 10⁷ | 1,3 × 10⁸ | 1,3 × 10⁹ | 4,5 × 10⁴ | **200 000** | 56 000 |
| 2I | 7,9 × 10⁴ | 7,3 × 10⁵ | 7,3 × 10⁶ | 7,3 × 10⁷ | 4,2 × 10³ | **20 000** | 68 000 |
| 3I | 1,1 × 10⁵ | 1,2 × 10⁶ | 1,2 × 10⁷ | 1,2 × 10⁸ | 8,3 × 10³ | **30 000** | 122 000 |

- **Affiché** : `δ = s × |t − t_passage|`, un chiffre significatif, arrondi vers le haut. FR : « Position estimée, à { δ } près environ (force mal connue). Non vérifiée à plus de 10 ans du passage. » EN : "Estimated
  position, within about { δ } (poorly known force). Not verified more than 10 years from the flyby." S'ajoute à TX-55 et TX-57. À moins de 10 ans du passage : TX-55 et TX-57 seulement.
- `s` est un **ordre de grandeur** arrondi vers le haut pour couvrir `A2`, `A3`, `DT` et les angles, non propagés ; les corrélations de la solution sont ignorées. Ce n'est pas une borne garantie. En
  proportion c'est peu : à + 10 000 ans, 0,02 % de la distance pour 1I. On peut donc affirmer la direction et la distance, pas la place exacte.
- Ne rien affirmer de plus : étoiles voisines et marée de la Galaxie ignorées (effet non chiffré), et aucune comparaison à Horizons au-delà de + 10 ans.
- **Niveau « orbites analytiques »** : hyperbole autour du Soleil, sans planètes ni force ([modele-dynamique.md](modele-dynamique.md#régions-analytiques-et-figées-enf-22-adr-0013-lot-p7)). **Ne pas afficher `δ`** : pour 1I à
  + 10 ans il vaut 2 × 10⁶ km, moins que l'erreur du niveau (3,5 × 10⁶ à 7 × 10⁷ km). À la place, à toute date, FR : « Non modélisé : planètes, force non gravitationnelle, contacts. »
  EN: "Not modelled: planets, non-gravitational force, contacts." Visiteur inventé, sans cette force : « Non modélisé : planètes, contacts. » / "Not modelled: planets, contacts."
  Après un retour en N-corps, l'erreur accumulée reste : traiter comme un système modifié, sans `δ`.
- 3I dépasse 10⁵ au environ 8 200 ans après son passage : « hors de la zone visitable ». Système modifié : TX-35 remplace `δ`.

### 3.2 Visiteurs inventés
Entrées : `v∞`, provenance (longitude `λ`, latitude `β`, écliptique J2000), distance minimale `q`, instant `t_q`, taille, densité, et **un angle `θ`** : le côté par lequel l'objet
passe. Sans lui la trajectoire n'est pas définie. Défaut 0 ; à montrer comme « côté du passage ».
```
μ = μ_centre + μ_objet (0 pour une masse-test) ;  a = μ/v∞² ;  em1 = q v∞²/μ ;  e = 1 + em1
ŝ = −(direction de provenance), tournée en ICRF par ε = 84381,448″ ;  k̂ = pôle nord de l'écliptique
T̂ = (ŝ×k̂)/|ŝ×k̂|, ou l'axe x ICRF si |ŝ×k̂| ≤ 10⁻⁹ ;  R̂ = ŝ×T̂ ;  B̂ = cos θ T̂ + sin θ R̂
S = √(em1 (e + 1))/e ;  p̂ = ŝ/e + S B̂ (vers le périastre) ;  q̂ = S ŝ − B̂/e
M = v∞³ (t − t_q)/μ ;  résoudre em1 sinh H + (sinh H − H) = M
r = a (em1 + 2e sinh²(H/2))
position = a (em1 − 2 sinh²(H/2)) p̂ + a √(em1(e+1)) sinh H q̂
vitesse  = −(√(μa)/r) sinh H p̂ + (√(μa)/r) √(em1(e+1)) cosh H q̂
```
Newton sur `H ≥ 0` (signe de `M` remis après), départ à la borne haute `min(asinh(|M|/em1) ; (6|M|)^(1/3))` : la fonction est convexe, la suite descend sans dépasser.
Série pour `sinh H − H` si `H < 0,1`. État absolu = état du centre à `t_e` + ces vecteurs.

- **Refus** : `v∞ < 1 km/s` (proche d'une orbite liée), orbite liée, `|r| > 10¹⁵ m`, `|v| ≥ 0,1 c`. `q` sous le rayon du centre : accepté, avec « impact prévu ».
- **Masse** : au moins 10¹⁶ kg, corps massif ; au-dessous, masse-test. Pas de force non gravitationnelle.
- Les planètes, et le mouvement du Soleil, dévient la trajectoire : `q` et la date saisis valent « sans les planètes ». Pour un départ de plusieurs années, l'aperçu N-corps
  montre le vrai passage.
- Distance minimale au Soleil. Autre étoile ou paire : même calcul autour du centre choisi.

| v∞ (m/s), λ, β, θ (°), q (au), t − t_q (j) | e | Déviation (°) | r relatif (m) | v relative (m/s) |
|---|---|---|---|---|
| 26 400 ; 0 ; 0 ; 0 ; 0,25 ; −365,25 | 1,196409116 | 113,405662 | 1,121316725e12 ; 1,063927232e11 ; 4,612689075e10 | −3,053468586e4 ; −1,956318698e2 ; −8,481679589e1 |
| 32 000 ; 60 ; 30 ; 120 ; 2 ; −3652,5 | 3,308573628 | 35,184992 | 4,799790575e12 ; 5,292530821e12 ; 7,671211925e12 | −1,403161559e4 ; −1,585064328e4 ; −2,451917762e4 |
| 58 000 ; 290 ; −5 ; 200 ; 1,35 ; +100 | 6,119216931 | 18,810877 | −2,370504368e11 ; 4,490473755e11 ; 2,669785261e11 | −3,296699411e3 ; 5,722074088e4 ; 2,327198995e4 |

Relecture depuis l'état absolu, 20 000 tirages, centre à ~10⁹ m de l'origine : pire écart relatif 8,9 × 10⁻¹¹ (`q`). Un centre à plus de ~10¹³ m perd en précision par soustraction.

## 4. Rapport de système (EF-66)
**Instants** : état du monde juste avant (`t_e⁻`) et juste après (`t_e⁺`) l'événement. Le verdict est instantané : un astre « présent » peut être éjecté plus tard, et la fiche le dit.

**Lié ou non.** Pour un astre `i` et un groupe `G` d'étoiles (une étoile, une paire liée, ou toutes les étoiles liées entre elles), restes compris :
```
ε_i(G) = ½ |v_i − v_G|² − (1 + μ_i/μ_G) Σ_{j∈G} μ_j / |r_i − r_j|       v_G : barycentre de G ; μ_G = Σ_{j∈G} μ_j
```
`i` est lié à une étoile si `ε_i(G) < 0` pour au moins un `G`. L'étoile hôte montrée suit les règles « autour de quoi tourne un corps »
([creation-astres.md § 6](creation-astres.md#6-avertissements-de-stabilité), corrigées le 2026-12-28 : la sphère de Hill de la planète passe avant une paire d'étoiles, cas J1 à J5), appliquées aux états
de chaque instant, sans centre saisi ni astre « posé ». La planète d'une lune est l'hôte donné par ces règles. Une lune hérite du sort de sa planète tant que son énergie planétocentrique est négative.

**Groupes `G`.** Le verdict « lié » dépend de cette liste, donc elle est fixée ici (convention). Pour un astre `i`, on part de toutes les étoiles et tous les restes de la région sauf `i`, chacun formant un groupe :

1. Pour chaque couple de groupes `A`, `B` : `ε_AB = ½|v_A − v_B|² − (μ_A + μ_B)/|r_A − r_B|`, entre barycentres. Couple lié si `ε_AB < 0` ; `a_AB = −(μ_A + μ_B)/(2 ε_AB)`.
2. Réunir le couple lié de plus petit `a_AB`. Le nouveau groupe s'ajoute à la liste ; `A` et `B` y restent, mais ne servent plus aux réunions suivantes.
3. Recommencer jusqu'à ce qu'aucun couple ne soit lié. `n` étoiles donnent `n` à `2n − 1` groupes. Deux étoiles liées une à une mais jamais réunies ne forment pas un groupe.

- Pourquoi `a` et pas `ε` : une étoile lourde et lointaine donne un `ε` plus bas qu'une paire serrée légère. `a_AB ≥ |r_A − r_B|/2` : une paire serrée passe donc avant un compagnon lointain.
- Égalité exacte de `a_AB` : comparer les listes `(−μ, x, y, z, v_x, v_y, v_z)` des membres des deux groupes, triées, dans l'ordre lexicographique ; la plus petite d'abord. Sommes des barycentres faites dans ce même ordre. Aucun identifiant n'intervient.

**Étoiles.**

- **Paire qui se défait** : les deux étoiles sont « libérées », y compris celle qui n'a pas explosé. `ε` est le même vu de chacune : `½v² − (μ₁ + μ₂)/r`.
- Une étoile n'est « libérée » que si elle n'est plus liée **et** s'il reste au moins une de ses anciennes compagnes (les étoiles réunies avec elle, directement ou non, dans l'arbre de toutes les étoiles à `t_e⁻`). Sinon elle est « présente, sans compagne », sans `v∞` :
  compagne supprimée, absorbée ou **détruite sans reste**. Une étoile étrangère au groupe n'y change rien.
- **`v∞` de deux étoiles séparées** : donnée pour **chacune**, face à l'autre ; même valeur, même distance. Plus de deux étoiles : face au groupe de plus petit `ε`, pris parmi ceux qui contiennent une ancienne compagne. La règle « le corps le plus lourd n'a pas d'orbite à montrer »
  ne vaut que s'il est lié ou seul.
- **Fusion de deux étoiles** : elle déclenche un rapport, comme une étoile supprimée. L'étoile perdue est « absorbée » (priorité 1), l'autre « présente ». Le texte dit « fusion », jamais « supprimée ».

**Plus aucune étoile** (dernière étoile supprimée, détruite sans reste ou absorbée) : une planète est « libérée ». Après :

- distance et orbite : « — » ; température : « non calculée » ;
- vitesse : `v = |v_i(t_e⁺) − v_G(t_e⁻)|`, `G` étant son hôte d'avant, dite « vitesse par rapport à l'étoile disparue ». C'est la limite de `v∞` quand la masse du reste tend vers 0. Elle ignore l'attraction entre planètes. Elle est donnée aussi pour la planète devenue le corps le plus lourd ;
- lunes encore liées : orbite autour de leur planète, « libérée avec sa planète » ;
- rapport à la demande : pas de vitesse, car l'étoile a pu disparaître longtemps après `t_e⁻`.

**À la demande** : `t_e⁻` est le départ de la partie (ou le dernier chargement), `t_e⁺` l'instant affiché. « Lié » a le même sens : lié à un groupe d'étoiles, une lune suivant sa planète. Une lune liée à sa planète seule n'est donc « liée » que si la planète l'est.

**Signe** : si `ε ≥ 0`, montrer `v∞`, jamais une ellipse ; si `ε < 0` et que l'orbite à deux corps autour du barycentre n'est pas une ellipse (groupe large, énergie proche de 0), « orbite non calculée », jamais `v∞`.

| Priorité | Verdict | Définition |
|---|---|---|
| 1 | Absorbé | Une fusion enregistrée à `t_e` dont il n'est pas le survivant |
| 2 | Détruit | Étoile sans reste (§ 1.1) |
| 3 | Supprimé | Retiré par l'utilisateur |
| 4 | Rompu | Devenu amas (§ 2), par marée ou sur ordre |
| 5 | Libéré | Lié à une étoile à `t_e⁻`, à aucune à `t_e⁺` (étoile : voir « Étoiles » ci-dessus) |
| 6 | Présent | Tous les autres |

- « Rompu » se cumule : « rompu et libéré ». Une lune encore liée à une planète libérée : « libérée avec sa planète ». Une lune qui quitte sa planète mais reste liée à l'étoile :
  « présente, tourne maintenant autour de l'étoile ». Un corps déjà non lié avant : « présent, déjà non lié ».
- Étoile devenue étoile à neutrons ou trou noir, par explosion ou par fusion (§ 1.9), et étoile à neutrons devenue trou noir : « présente », avec sa nouvelle nature.
- **Avant et après** : distance à l'hôte ; `a`, `e`, `i` (sur l'écliptique J2000), `P`, `q` osculateurs, `μ` = hôte + corps ; ou `v∞ = √(2ε)` si non lié ; température d'équilibre
  ([§ 3](creation-astres.md#3-température-déquilibre) ; albédos des corps réels : [§ 3.1](creation-astres.md#31-albédos-de-bond-des-corps-réels-rapport-de-système-ef-66), « non disponible » hors de la table), « non calculée » sans étoile lumineuse. Après une supernova, elle suit la luminosité du reste, « estimation ».
- Hôte non identique avant et après : montrer les deux noms, ne pas soustraire les éléments.
- Astéroïdes, comètes : comptes par verdict seulement.
- Étoile compagne : un verdict comme les autres astres, lié si `ε < 0` face aux autres étoiles.

Cas : ceux du § 1.6, un présent, un libéré avec `v∞`. Deux étoiles : planète autour de A, supernova de B : « présent » si `ε_A < 0`, même si la paire se défait.

Cas chiffrés (`tools/physics-lab/e22_system_report.py`, 40 chiffres). `(GM)☉ᴺ` par M☉, `z = v_z = 0`, vitesses en m/s ; les verdicts doivent rester les mêmes pour tout ordre des identifiants.

**Triple hiérarchique**, 1 + 1 M☉ à 0,1 au, 2 M☉ à 20 au, planète `P` de `GM` = 3,986004 × 10¹⁴ :

| Astre | x, y | v_x, v_y |
|---|---|---|
| A1 (1 M☉) | −9,95 au, 0 | 0 ; 59 940,53605804 |
| A2 (1 M☉) | −10,05 au, 0 | 0 ; −73 260,65518204 |
| C (2 M☉) | 10 au, 0 | 0 ; 6 660,059562004 |
| P | 0, 200 au | −4 000 ; 0 |

Groupes vus de `P` : A1, A2, C, A1A2, A1A2C. `a` de A1–A2 : 0,1 au ; A1–C et A2–C ne sont **pas** liées deux à deux.
`ε_P` (m²/s²) : A1 1,800003757893 × 10⁹ ; A2 2,687131735759 × 10⁹ ; C 2,131797305456 × 10⁷ ; A1A2 2,131797332869 × 10⁷ ; **A1A2C −9,720433680415 × 10⁶**.
`P` : « présente », hôte A1A2C, `a` = 2,724384439035 × 10¹³ m, `e` = 0,0982141. Étoile C : liée à A1A2, `ε` = −8,871389566 × 10⁷.

**Paire défaite**, 20 + 10 M☉ à 1 au, circulaire ; A devient un reste de 1,4 M☉ sans impulsion. À `t_e⁺` B est la plus lourde :

| Astre | M☉ | x | v_y |
|---|---|---|---|
| A | 1,4 | −1/3 au | −54 379,15861151 |
| B | 10 | 2/3 au | 108 758,3172230 |

A et B « libérées » ; `ε` = 3,193660322600 × 10⁹ m²/s², `v∞` = 79 920,71474405 m/s, distance 1 au, pour les deux.

**Étoile détruite sans reste** : planète en orbite circulaire à 1 au de 1 M☉, masse négligée : « libérée », 29 784,69182968 m/s par rapport à l'étoile disparue.

## 5. Avance longue

### 5.1 Erreur du modèle et paliers affichés
Mesures : moteur contre DE441, départs 1976 et 2026, plus un départ en l'an −24 pour + 10 000 ans ([LECTURE.md](../../measurements/e22-entree/LECTURE.md)). Grandeur : position **relative au Soleil**.
Le mouvement commun du système (≤ 0,8 km/an pour une partie, départs 1976 et 2026) est contrôlé à part, car il ne se voit pas. Il vient des corps de DE441 absents du moteur, surtout Éris :
les corps simulés emportent leur quantité de mouvement, changée de signe ([mesure et prédiction](../../measurements/e22a-avance/LECTURE.md#origine-de-la-dérive-commune--les-corps-absents-du-moteur)).

Erreur affichée (km), selon la durée depuis le **départ de la partie** ; entre deux colonnes, prendre celle de droite. Elle ne diminue donc jamais.

| Corps | ≤ 100 ans | ≤ 300 | ≤ 1 000 | ≤ 3 000 | ≤ 10 000 |
|---|---|---|---|---|---|
| Terre | 50 | 200 | 500 | 2 000 | 10 000 |
| Mercure, Vénus, Mars | 100 | 250 | 1 000 | 5 000 | 30 000 |
| Jupiter, Saturne, Uranus | 200 | 500 | 2 500 | 5 000 | 20 000 |
| Neptune | 1 500 | 5 000 | 20 000 | 40 000 | 50 000 |
| Pluton | 1 000 | 8 000 | 25 000 | 200 000 | 1 000 000 |
| Lune | 500 | 2 000 | 10 000 | 50 000 | position non prédite |
| Cérès, Pallas, Vesta | 1 000 | 10 000 | non vérifié | non vérifié | non vérifié |

Chaque valeur est l'erreur maximale mesurée au palier, arrondie vers le haut. Pires mesures : Terre 31, 103, 326, 1 019, 6 889 km ; Lune 398, 1 418, 6 207, 33 691, 257 707 km (les deux dernières, Terre et Lune : moteur avec l'axe de la Terre après 2076, § 5.3).

- Tant que la date reste dans 1976-2076 : affichage d'E2.1.
- Durée au-delà de la dernière colonne (départ avant 2076, arrivée à la borne) : garder la dernière colonne.
- Système modifié : « erreur du modèle, pas un écart au vrai ciel » ; une rencontre proche la rend caduque.
- DE441 est elle-même un modèle : au loin, l'écart mesure l'accord entre deux calculs. Sa propre incertitude n'est pas ajoutée.

### 5.2 Ce que l'écran peut affirmer

| Objet | Jusqu'à | Texte |
|---|---|---|
| Lune | 300 ans | Erreur du palier |
| | 3 000 ans | « estimé » : freinage de marée non modélisé |
| | au-delà | « position non prédite » ; l'orbite reste montrée |
| Heure et face de la Terre | 2076 | E2.1 |
| | 2885 | « estimé » : erreur < 15° (1 h) |
| | au-delà | « non prédites » |
| Axe et saisons de la Terre | 12 077 | « estimé » après 2076 (§ 5.3) |
| Axe et heure des autres planètes | 12 077 | « approchés » après 2076 : axes en ligne droite (Mars : ~2° à 10 000 ans, estimation) |
| Visiteurs réels | passage ± 10 ans | TX-55, TX-57 |
| | au-delà | « position estimée », erreur `s × durée` (§ 3.1) |
| Lunes, > 100 ans, non suivies | – | « orbite gardée, place non calculée » |
| Lunes, > 100 ans, suivies | – | « suivi, précision non mesurée après 100 ans » |
| Astéroïdes, > 100 ans | – | « non suivi : orbite de départ gardée, place non prédite » |

Erreur de face, `|ΔT − 69,184 s| × 360,9856°/j` avec les polynômes [EM] : 0,3° (2077), 1,3° (2176), 2,4° (2276), 7,3° (2576), 14,8° (2885), 18,2° (3000), un tour vers 7000. Prolonger
ces polynômes si loin est une extrapolation.

### 5.3 Axe de la Terre
**Il faut un modèle de précession.** Le pôle IAU linéaire du code n'est valable que près de J2000. En l'an 12 077 il est incliné de 35,9° sur l'écliptique J2000 au lieu de 22,2°, à 13,8° de la bonne direction.

**Modèle** [VCW11], pôle de l'équateur, `T` en siècles juliens TDB depuis J2000, `X` et `Y` en secondes d'arc :
```
X = 5453,282155 + 0,4252841 T − 0,00037173 T² − 0,000000152 T³ + Σ (C_x cos(2πT/P) + S_x sin(2πT/P))
Y = −73750,930350 − 0,7675452 T − 0,00018725 T² + 0,000000231 T³ + Σ (C_y cos(2πT/P) + S_y sin(2πT/P))
k_V = (X, Y, √(1 − X² − Y²))        après conversion en radians
```

| P (siècles) | C_x | C_y | S_x | S_y |
|---|---|---|---|---|
| 256,75 | −819,940624 | 75004,344875 | 81491,287984 | 1558,515853 |
| 708,15 | −8444,676815 | 624,033993 | 787,163481 | 7774,939698 |
| 274,2 | 2600,009459 | 1251,136893 | 1251,296102 | −2219,534038 |
| 241,45 | 2755,175630 | −1102,212834 | −1257,950837 | −2523,969396 |
| 2309 | −167,659835 | −2660,664980 | −2966,799730 | 247,850422 |
| 492,2 | 871,855056 | 699,291817 | 639,744522 | −846,485643 |
| 396,1 | 44,769698 | 153,167220 | 131,600209 | −1393,124055 |
| 288,9 | −512,313065 | −950,865637 | −445,040117 | 368,526116 |
| 231,1 | −819,415595 | 499,754645 | 584,522874 | 749,045012 |
| 1610 | −538,071099 | −145,188210 | −89,756563 | 444,704518 |
| 620 | −189,793622 | 558,116553 | 524,429630 | 235,934465 |
| 157,87 | −402,922932 | −23,923029 | −13,549067 | 374,049623 |
| 220,3 | 179,516345 | −165,405086 | −210,157124 | −171,330180 |
| 1200 | −9,814756 | 9,344131 | −44,919798 | −22,899655 |

Précision annoncée par ERFA : quelques secondes d'arc sur la période historique, quelques dixièmes de degré à ± 200 000 ans.

**Mêmes bits de 1976 à 2076** : avec `T1` = 28 123,5 j (`T0_MAX_TDB_S`),
```
t ≤ T1 : code actuel, inchangé
t > T1 : k = normaliser( k_V(t) + [k_IAU(T1) − k_V(T1)] )        décalage constant de 1,05″, donc aucun saut
```
Une seule fonction pour le rendu et l'aplatissement (`IauPole::direction_at`), `sin` et `cos` de `libm`. W garde son polynôme : sa faute (≤ ~20° à 10 000 ans, estimation) est dans « non prédites ».
Nutation : ignorée, comme aujourd'hui.

| Année | k | Écart au pôle actuel (°) | Inclinaison sur l'écliptique J2000 (°) |
|---|---|---|---|
| 2100 | 0,009718640261 ; −0,000108726791 ; 0,999952766990 | 0,0001 | 23,439 |
| 2500 | 0,048415728146 ; −0,002711884205 ; 0,998823589505 | 0,0055 | 23,439 |
| 3000 | 0,096003101214 ; −0,010801314190 ; 0,995322428246 | 0,026 | 23,439 |
| 5000 | 0,264357090998 ; −0,093220726863 ; 0,959908966789 | 0,435 | 23,396 |
| 8000 | 0,389486497829 ; −0,323685642699 ; 0,862280622953 | 3,07 | 23,091 |
| 12 077 | 0,239240217053 ; −0,635903006427 ; 0,733751650739 | 13,8 | 22,157 |

**Effet sur la Lune** par l'aplatissement (ordre de grandeur, **non mesuré**) : négligeable avant 3 000 ans, au plus ~6 % de l'erreur lunaire à 10 000 ans. Les paliers du § 5.1, mesurés
avec l'ancien pôle, restent donc valables ; le banc final les rejoue. **Changer le pôle change les bits après 2076** : à faire avant de figer toute référence au-delà de cette date.
Sans ce modèle : « estimé » dès 2076, et « non prédit » vers 5000 (0,4° d'écart), avec un ciel des saisons faux ensuite.

### 5.4 Astéroïdes remis en place
Les remettre sur leur ellipse de départ, avancée de `n Δt`, **ne convient ni aux troyens ni aux Hilda** : une partie perd sa résonance avec Jupiter et se disperse. Mesure : 133 troyens, 128 Hilda et
78 corps en résonance 2:3 avec Neptune, tous résonants au départ, intégrés 1 000 ans de plus après la remise en place (Soleil et quatre géantes).

| Encore en résonance | Intégrés | Ellipse, + 1 000 ans | Ellipse, + 10 000 ans | Résonance gardée, + 1 000 | Résonance gardée, + 10 000 |
|---|---|---|---|---|---|
| Troyens | 133 | 116 | 110 | **133** | **133** |
| Hilda | 128 | 98 | 103 | **128** | **126** |
| Neptune 2:3 | 78 | 78 | 78 | 78 | 78 |

**Règle** : `a`, `e`, `i`, `Ω`, `ω` de départ (héliocentriques) ; l'anomalie moyenne avance de `ΔM`, puis on ajoute l'état du Soleil à l'arrivée :

| Classe au départ | ΔM |
|---|---|
| Troyens : 5,05 ≤ a ≤ 5,35 au, e ≤ 0,3 | `Δλ_J` |
| Hilda : 3,90 ≤ a ≤ 4,02 au, e ≤ 0,35 | `(3/2) Δλ_J` |
| Tous les autres liés | `√(μ☉/a³) Δt` |

```
Δλ_J = (λ_J,arrivée − λ_J,départ) + 2π k      λ_J = Ω + ω + M héliocentrique osculateur, dans les bornes [0, 2π)
k = arrondi( (n_J Δt − (λ_J,arrivée − λ_J,départ)) / 2π )     n_J = 3034,90371757° par siècle julien [APP]
```
Le compte de tours `k` **doit** utiliser ce mouvement moyen : le mouvement osculateur de Jupiter se trompe de 0,44 tour à 3 000 ans et de 1,5 tour à 10 000 ans, ce qui placerait les Hilda à l'opposé sur leur orbite, résonance gardée : `3λ_J − 2λ` ne voit pas cette erreur. Avec
`n_J`, l'erreur est de 0,03 tour à 10 000 ans. Jupiter modifié, retiré, ou `a_J` hors de [5,1 ; 5,3] au au départ ou à l'arrivée : règle générale pour tous.

Éléments osculateurs héliocentriques (position et vitesse moins celles du Soleil au même instant), dans l'écliptique et l'équinoxe moyens J2000 (obliquité 84 381,448″), pris au départ de l'avance ;
`μ = μ☉` pour un astéroïde, `μ☉ + GM` de Jupiter pour Jupiter. `λ_J` est calculée dans ce même repère, sur le même corps (planète ou barycentre de son système) au départ et à l'arrivée.

**Le reste de la ceinture** : longitude fausse de 94 à 107° (médiane) dès 1 000 ans, donc quelconque ; `|Δa/a|` médian 6 × 10⁻⁴, `|Δe|` 0,005 à 0,007, `|Δi|` 0,25° puis 1,6°. La forme de la ceinture est juste, la place de
chaque astéroïde ne l'est pas. Non replacés correctement, et sans test : autres résonances, géocroiseurs, familles proches d'une planète. Un corps posé par hasard au contact d'un astre : même traitement qu'un corps
créé, le contact est à vérifier avant la reprise.

## 6. Ce qui est négligé, à dire à l'utilisateur
| Sujet | Mention |
|---|---|
| Supernova | « masse du reste : estimation d'un modèle publié » ; « impulsion tirée au hasard, modifiable » ; « poussée des débris sur les planètes non calculée » |
| Énergie reçue | « borne haute ; aucun seuil de destruction n'est publié » |
| Étoile à neutrons | température « estimation », éclat « extrapolé » |
| Trou noir | « lumière non déviée » |
| Rupture | « dispersion non calculée » ; deux amas : « vitesses approchées » |
| Visiteurs réels | « solution JPL n° …, force ± … » |
| Avance | Tableaux des § 5.1 et 5.2 |

## 7. À vérifier
| Élément | Conséquence |
|---|---|
| [VCW11] non lu, coefficients pris dans ERFA ; licence ERFA à consigner si le code est repris | Attribution ; valeurs contrôlées par les cas du § 5.3 seulement |
| Branche massive du portage [H00] sans contrôle externe serré | `M_f`, `M_CO`, donc nature du reste près des limites |
| Position des îlots d'effondrement direct | « estimation » |
| Éclat visible d'une étoile à neutrons : modèle de corps noir, observations 5 à 12 fois plus brillantes [KA11] | « extrapolé » |
| Reste dont la masse dépasse 2,5 M☉ après une fusion : devient un trou noir (seuil du § 1.3 ; masse maximale réelle incertaine) | « estimation » ; spec 006, PO-10 |
| Part de matière éjectée quand une étoile et un reste fusionnent (§ 1.9), articles lus en résumé | Masse du corps fusionné : borne haute |
| Taux `s` des visiteurs réels, sans la covariance de la solution | Ordre de grandeur seulement |
| Effet du nouveau pôle sur la Lune, non mesuré | Paliers de la Lune, à rejouer |
| Solution 3I n° 55, temporaire | À relire avant la recette |
| Holsapple et Michel, non lus | Petits corps : avertissement seulement |
| Seuils `f` de 0,01 et 0,99, `d/R` de 10, `κ`, troncature à 3 σ | Conventions |
