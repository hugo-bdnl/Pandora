# Effets visuels des événements (E2.3)

_Version : 2026-12-27. Statut : **validé** par l'`astrophysicist` ; points ouverts au § 8. Tolérances : `TOL-100` à `TOL-105`
([tolerances.md](tolerances.md#effets-visuels-des-événements-e23)). Exigences EF-57, EF-58, EF-61 ; décisions D187 à D190, D195. En cas d'écart,
[evenements-astres.md](evenements-astres.md) (« **EVA** », modèle d'E2.2) fait foi. Cas chiffrés : `tools/physics-lab/e23_effects.py`._

Ces effets sont **dessinés**, jamais simulés : ils ne changent aucun état. Chacun est décrit par une température et une puissance (D195). Une valeur
marquée **convention** est un choix de Pandora, sans loi publiée derrière.

## Sources

| Réf. | Source | Ce qui a été lu |
|---|---|---|
| [SU16] | Sukhbold et al. 2016, doi:10.3847/0004-637X/821/1/38 | arXiv:1510.04643, § 7.1, éq. 13 à 19 |
| [KW09] | Kasen, Woosley 2009 | arXiv:0910.1590, § 2 à 8, Tables 1 et 2 |
| [CH12] | Chatzopoulos et al. 2012 | arXiv:1111.5237, § 2, éq. 3 (forme générale du modèle d'Arnett) |
| [VA08] | Valenti et al. 2008 | arXiv:0710.5173, annexe A (chaleur du nickel). Son éq. A3 n'est pas reprise : elle donne `τ_m²` 5/3 fois plus grand que [CH12] avec la vitesse du § 1.2 |
| [NI17] | Nicholl et al. 2017 | arXiv:1706.00825, éq. 8 et 9 (surface lumineuse) |
| [NS10] | Nakar, Sari 2010 | arXiv:1004.2496, § 4 (premier éclat) |
| [SZ91] | Suntzeff et al. 1991, AJ 102:1118 | Table numérique de SN 1987A, copie de D. Jeffery (UNLV, `lc_bol.dat`) ; article non lu |
| [UT21] | Utrobin et al. 2021 | arXiv:2102.09686, modèle B15-2 de SN 1987A |
| [LW13], [FE18] | Lovegrove, Woosley 2013 ; Fernández et al. 2018 | arXiv:1303.5055, 1710.01735, résumés |
| [MP20] | Malamud, Perets 2020 | arXiv:1911.12068, § 3 |
| [LO18], [LU14] | Lock et al. 2018 ; Lupu et al. 2014 | arXiv:1802.10223, § 2.3 ; arXiv:1401.1499, § 5.1 |
| [CO05] | Collins et al. 2005 (déjà source d'[impacts.md](impacts.md)) | Éq. 32 à 35, copie ADS |
| [NE24], [BO18] | NELIOTA : Liakos et al. 2024 ; Bonanos et al. 2018 | arXiv:2403.19613 ; arXiv:1710.08915 |
| [MA14], [AT26] | Madiedo et al. 2014 ; Athanasopoulos et al. 2026 | arXiv:1402.5490, 1905.04487 ; arXiv:2605.19635 |
| [HI22] | Hirata, Ikeya 2022 | arXiv:2205.06607, Table B1 : les 8 jeux de constantes de Housen et Holsapple 2011 |
| [RA21], [HG20] | Raducan et al. 2021 ; Hyodo, Genda 2020 | arXiv:2105.01474, éq. 3 ; arXiv:2006.00732, éq. 1 |
| [PL11] | Palotai et al. 2011 | arXiv:1102.3117 |

**Non lus** : Housen et Holsapple 2011, Bouley et al. 2012, Popov 1993, Arnett 1982 (cités par les articles ci-dessus).

## 1. Supernova

### 1.1 Ce qui change selon l'étoile

| Cas | Modèle | Marque |
|---|---|---|
| Rayon `R0 ≥ 430 R☉`, enveloppe d'hydrogène (étoile vieillie, à partir d'E2.2b) | Plateau, § 1.4 | Aucune entre 430 et 1 440 R☉ et de 9 à 30 M☉ |
| `R0 < 430 R☉` : **toute étoile d'E2.2a** (1 M☉ : 1 R☉ ; 15 M☉ : 6,3 R☉) | Étoile compacte, § 1.3 | « extrapolé » |
| Petite étoile entièrement détruite, sans reste | § 1.3, mêmes réglages | « extrapolé », « hors modèle » |
| Reste = trou noir, avec explosion | § 1.3 sans nickel : éclat faible | « extrapolé » |
| Effondrement direct, sans explosion | Aucune animation (§ 1.7) | – |

430 R☉ est le bas de l'intervalle courant de [SU16] (3 × 10¹³ cm). Entre une étoile compacte et ce seuil, rien n'est contrôlé.

### 1.2 Énergie et vitesse

```
E = 0,7 × 10⁴⁴ J                         valeur typique [SU16] ; toute explosion (convention sous le seuil et pour un trou noir)
v = √(10 E / (3 M_ej))                   bord d'une sphère homogène en expansion : même convention qu'EVA § 1.6
r_bord(t) = R0 + v t                     centre : r_★ + v_★ (t − t_e), vitesse de l'étoile AVANT l'impulsion
```

- **Ne pas prendre les 2,03 × 10⁴⁴ J d'EVA § 1.7** : c'est une borne haute, faite pour que « énergie insuffisante » soit sûr. Pour l'éclat et la vitesse, elle
  rendrait la matière 1,7 fois trop rapide et une supergéante 2,4 fois trop lumineuse. Les deux valeurs coexistent ; l'énergie reçue affichée ne change pas.
- Erreur : [SU16] donne 0,11 à 2,03 × 10⁴⁴ J, soit un facteur 0,4 à 1,7 sur `v`. Les couches externes réelles, peu massives, vont plus vite.
- `v` typique de [KW09] éq. 1, `√(2E/M)`, est 1,29 fois plus petite : c'est une moyenne, pas un bord.

| M_ej (M☉) | v (km/s) | 1 au | 5,2 au | 30 au |
|---|---|---|---|---|
| 1 (Soleil détruit) | 10 832,7 | 3,84 h | 19,9 h | 4,80 j |
| 8,8 (étoile de 10) | 3 651,7 | 11,38 h | 2,47 j | 14,22 j |
| 13,556472 (étoile de 15) | 2 942,1 | 14,12 h | 3,06 j | 17,66 j |

### 1.3 Éclat d'une étoile compacte [CH12]

La chaleur de l'explosion se perd presque toute dans l'expansion ; l'éclat vient ensuite du nickel radioactif.

```
t_d = √(2 κ M_ej / (β c v)) ;  a = R0/(v t_d) ;  x = t/t_d ;  w(s) = s² + 2 a s ;  β = 13,8
q(t) = M_Ni [ (ε_Ni − ε_Co) e^(−t/τ_Ni) + ε_Co e^(−t/τ_Co) ]
L(t) = 2 ∫₀ˣ (a + s) e^(w(s) − w(x)) q(s t_d) ds  +  (E/2) β c R0/(κ M_ej) e^(−w(x))
ε_Ni = 3,90 × 10⁶ W/kg ; ε_Co = 6,78 × 10⁵ W/kg [VA08] ; τ_Ni = 8,8 j ; τ_Co = 113 j [KW09]
κ = 0,020 m²/kg                           calée ici sur SN 1987A (convention)
M_Ni = 0,05 M☉ ; 0 si le reste est un trou noir     (convention)
```

- **Forme** : départ très chaud et peu lumineux, montée lente, maximum, puis déclin. Une seule formule, continue : pas de raccord à inventer entre premier éclat, maximum et extinction.
- **Contrôle sur une vraie étoile compacte**, SN 1987A (14,2 M☉ éjectées, 56,1 R☉, 1,40 × 10⁴⁴ J, 0,0722 M☉ de nickel [UT21]) contre les mesures [SZ91], `log₁₀ L` en erg/s :

| Jour | 13,8 | 30,8 | 59,7 | 80,7 | 103,7 | 132,1 | 195 | 308,8 |
|---|---|---|---|---|---|---|---|---|
| Calcul | 41,402 | 41,514 | 41,617 | 41,647 | 41,641 | 41,585 | 41,351 | 40,866 |
| Mesure | 41,293 | 41,504 | 41,805 | 41,901 | 41,829 | 41,501 | 41,230 | 40,744 |

  Pire écart 0,25 (1,8 fois) ; maximum au jour 88, environ 80 mesuré. Avec l'opacité d'un gaz ionisé (0,034 m²/kg), le pire écart est 0,40 et le maximum tombe au jour 116.
  Un seul objet sert au calage : ce n'est pas une validation générale.
- **Nickel** : [SU16] donne 0,003 à 0,15 M☉ par explosion, 0,04 à 0,05 en moyenne. L'éclat au maximum lui est presque proportionnel : **facteur 17 vers le bas, 3 vers le haut**.
  Aucun modèle ne dit ce que produirait le Soleil forcé ; sans nickel, son maximum serait 40 fois plus faible. Trou noir : [SU16] signale l'absence de nickel quand beaucoup de matière retombe.
- **Ignoré** : recombinaison (sauf § 1.5), fuite des rayons gamma, asymétrie, vent autour de l'étoile. **Premières heures** : [NS10] éq. 32 donne environ 15 fois plus à 1 h pour une étoile de 15 M☉ ; l'éclat y est sous-estimé.

| Étoile ; `R0` (R☉) ; `M_ej` ; `M_Ni` (M☉) | t (j) | L (W) | Surface (m) | T (K) | Éclat visible, en Soleils à la même distance |
|---|---|---|---|---|---|
| 1 ; 1 ; 1 ; 0,05 | 1 | 4,05292 × 10³³ | 9,3664 × 10¹¹ | 8 973,3 | 1,0259 × 10⁷ |
| | 17 (maximum) | 1,02235 × 10³⁵ | 1,0522 × 10¹³ | 6 000 | 2,7202 × 10⁸ |
| | 100 | 2,81252 × 10³⁴ | 5,5187 × 10¹² | 6 000 | 7,4833 × 10⁷ |
| 15 ; 6,30 ; 13,556472 ; 0,05 | 1 | 1,20914 × 10³³ | 2,5858 × 10¹¹ | 12 621,6 | 1,6433 × 10⁶ |
| | 118 (maximum) | 2,37802 × 10³⁴ | 5,0745 × 10¹² | 6 000 | 6,3272 × 10⁷ |
| 40 ; 11,36 ; 33,418802 ; 0 | 100 | 6,92630 × 10³² | 8,6604 × 10¹¹ | 6 000 | 1,8429 × 10⁶ |

Rayons de l'étoile : loi d'[etoiles.md](etoiles.md) (40 M☉ : extrapolée), non arrondis dans le calcul.

### 1.4 Éclat d'une supergéante [SU16]

`E₅₁ = E/10⁴⁴ J`, `M₁₀ = M_env/10 M☉` (**enveloppe d'hydrogène**, pas toute la matière éjectée), `R₅₀₀ = R0/500 R☉` :

```
L50 = 1,85 × 10³⁵ W × E₅₁^(5/6) M₁₀^(−1/2) R₅₀₀^(2/3)                                    éq. 15
t_p = 88 j × E₅₁^(−1/6) M₁₀^(1/2) R₅₀₀^(1/6) × (1 + 50 M_Ni E₅₁^(−1/2) M₁₀^(−1/2) R₅₀₀^(−1))^(1/6)      éq. 17 et 19, constante 50 (M_Ni en M☉)
avant t_p : L = max(L_NS ; L50)        L_NS : [NS10] éq. 29 et 30 (M₁₅ = masse de l'étoile / 15 M☉)
   t < t_s : 10³⁷ W M₁₅^(−0,37) R₅₀₀^2,46 E₅₁^0,3 t_h^(−4/3)      t > t_s : 3 × 10³⁵ W M₁₅^(−0,87) R₅₀₀ E₅₁^0,96 t_j^(−0,17)      t_s = 14 h M₁₅^0,43 R₅₀₀^1,26 E₅₁^(−0,56)
après t_p : L = q(t) (§ 1.3)            passage de l'un à l'autre en 10 j, linéaire en log L (convention)
```

- Choisi plutôt que [KW09] : même source qu'EVA, 181 modèles, et l'hélium n'y entre pas. Cas : 10 M☉ et 500 R☉ donnent 1,8500 × 10³⁵ W et 88,000 j (sans nickel) à 10⁴⁴ J ; 1,3743 × 10³⁵ W et 93,390 j à 0,7 × 10⁴⁴ J.
- **Deux fautes d'impression de [KW09] éq. 11**, corrigées par [SU16] et vérifiées ici contre sa Table 2 : l'hélium est rapporté à 0,33, et la durée varie comme `X_He^(−1/2)`, non `+1/2`. Les versions
  précédentes de cette note reprenaient l'erreur.
- Domaine : 9 à 30 M☉ à la naissance, 430 à 1 440 R☉, 0,1 à 2 × 10⁴⁴ J. Non utilisé en E2.2a. Exposants de [NS10] lus dans un texte extrait, contrôlés par le raccord des deux branches à `t_s` (masse, rayon et énergie, à 0,01 près).
- Une supergéante a **aussi un premier pic visible**, moins d'une heure après l'éclat initial, puis un creux vers 10 h, puis la montée principale (environ 2 semaines) [NS10]. Une étoile compacte n'a que la montée.

### 1.5 Surface lumineuse et couleur [NI17]

```
R_s = R0 + v t ;  T = (L / (4π σ R_s²))^(1/4)
si T < 6 000 K : T = 6 000 K et R_s = √(L / (4π σ T⁴))            la surface recule dans la matière (recombinaison, [KW09])
éclat visible à la distance d = E☉(d) ρ_V(T) (R_s/R☉ᴺ)²            creation-astres.md § 7, inchangée
```

- **Table d'éclat jusqu'à 44 900 K, premier éclat vers 65 000 à 300 000 K : pas d'obstacle.** Au-dessus du nœud, la branche corps noir existante s'applique, avec TX-14 (« extrapolé »). `ρ_V` = 98,555 à 44 900 K, 260,16 à
  100 000 K, 823,30 à 290 000 K. Elle reste 14 % sous un corps noir pur (EVA § 1.8). Le visible croît comme `T`, la puissance comme `T⁴` : c'est pourquoi le premier éclat est surtout ultraviolet.
- **Couleur bornée à 25 000 K** : correct, la teinte ne dépend presque plus de `T` au-delà (EVA § 1.8).
- La phase au-dessus de 44 900 K dure moins de 2 h pour une étoile d'E2.2a. [NS10] trouve un rayonnement hors équilibre, plus dur encore, pour les étoiles compactes : le visible réel y est **plus faible** que calculé.
- Au plateau, le spectre réel manque d'ultraviolet : [KW09] trouve M_V = −17,38 pour 2,16 × 10³⁵ W, cette règle −17,09. Éclat visible trop faible de 0,3 magnitude.
- Planète enveloppée (`d < R_s`) : éclairement borné à `σT⁴` (**convention**), la formule `1/d²` n'ayant plus de sens. La surface atteint au plus 10¹³ m (70 au) pour 1 M☉, 5 × 10¹² m (34 au) pour 15 M☉.
- Après ~200 jours la matière devient transparente : aspect **non modélisé** (§ 8).

### 1.6 Orbites changées avant l'arrivée de la matière

EVA § 1.5 enlève la masse d'un coup à `t_e`. En réalité une planète ne le sent qu'au passage de la matière. L'écart de position à cet instant vaut `G M_ej/(2v²) = 3 G M_ej²/(20 E)`, **quelle que soit la distance** :

| Explosion | Au passage du bord | À 3 fois ce délai | Écart de vitesse final à 1 au | à 30 au |
|---|---|---|---|---|
| 15 → 1,314 M☉ | 106 000 km | 671 000 km | 6,3 km/s (5 % de la vitesse orbitale) | 0,21 km/s |
| Soleil détruit | 570 km | 3 600 km | 0,12 km/s | 0,004 km/s |

L'écart grandit ensuite lentement, comme l'écart de vitesse. À l'échelle du système (1 au = 150 millions de km), il est invisible à l'écran ; seul le décalage dans le temps se remarque.
Phrase : FR « Les orbites changent dès l'explosion. En réalité, chaque planète le ressent quand la matière l'atteint, des heures à des jours plus tard. » EN "Orbits change at the moment of the explosion. In reality, each planet feels it
when the debris reaches it, hours to days later."

### 1.7 Effondrement direct

- **Sans explosion** : EVA ne crée aucun événement de ce type en E2.2a (texte seul). À partir d'E2.2b : aucune animation (EF-58 (6)) ; l'étoile s'éteint, un trou noir la remplace. Phrase : « effondrement sans explosion ; un faible éclat rouge est possible, non montré ».
  La nature n'est pas forcément muette : [LW13] trouve pour une supergéante ~10³² W pendant un an et ~100 km/s ; [FE18] trouve ~0,1 M☉ éjectée pour une étoile bleue, 10⁻³ pour une Wolf-Rayet. Montrer cet éclat est possible plus tard.
- **Explosion forcée** contre le modèle : reste = étoile à neutrons (EVA § 1.3), donc § 1.3 ordinaire, « hors modèle ».

## 2. Planète rompue par marée, ou détruite sur ordre

**EVA fait foi : un ou deux amas, masse conservée, rupture complète dès `a_fluide`.** [MP20] (Terre, naine blanche de 0,6 M☉, `a_fluide` = 1,3148 R☉) trouve une issue graduelle, exprimée ici avec `q/a_fluide`, `q` étant la distance minimale :

| `q` (R☉) | `q/a_fluide` | Résultat publié, un passage |
|---|---|---|
| 1 | 0,76 | Rupture partielle : planète presque intacte, petit courant de matière |
| 0,5 | 0,38 | Rupture totale : filament étroit, qui se regroupe en gros fragments vers 0,46 j |
| 0,1 | 0,076 | Rupture totale : débris trop dispersés pour se regrouper |

Trois points de calcul, aucun seuil publié entre eux ; repasser plusieurs fois sous la limite, comme sur une orbite liée, arrache la matière petit à petit.

**Montrer** : l'astre s'étire dans la direction de `P`, se défait, puis un ou deux nuages **groupés autour des amas simulés**, à leur position. **Ne pas montrer** : un noyau intact, un long courant qui s'éloigne, un anneau, une matière perdue, une lueur
(aucune température publiée trouvée : matière froide, éclairée par l'étoile). La fin est l'amas gris de la simulation, jamais un astre reformé.

```
τ = √(min(d ; a_fluide)³ / μ_P)     sans P, ou forcée au-dessus de la limite : τ = 2,456^(3/2) √(R_S³/μ_S)
longueur / R_S  k = min( cosh(√2 (t − t_e)/τ) ; 5 ) ;  largeur / R_S = k^(−1/2)        axe = direction de P à t_e ; nuage rond sans P (rayon k^(1/3))
```

- `cosh` est la solution exacte de la marée linéaire sans gravité propre : l'étirement réel est plus lent. Le plafond 5 et la largeur (volume constant) sont des **conventions**. À la limite, `τ` ne dépend que de l'astre rompu.
- Cas : Terre à `a_fluide` du Soleil, `τ` = 3 100,2 s ; longueur doublée à 2 887,0 s, plafond à 5 025,4 s (1 h 24).
- **À dire** : toujours « dispersion non calculée ». Si `q/a_fluide > 0,38` (`q` de l'orbite osculatrice à `t_e`), ajouter : FR « Si près de la limite, un seul passage n'arracherait peut-être qu'une partie de l'astre. La simulation le rompt en entier. »
  EN "This close to the limit, a single pass might strip only part of the body. The simulation breaks it up entirely." Sur ordre : « hors modèle » suffit.

## 3. Planète détruite par collision, puis reformée

- **Température** de la surface : **2 300 K** [LO18], calculée pour un astre de la masse de la Terre, entouré de roche vaporisée. Éclat : `ρ_V(2 300)` = 1,6763 × 10⁻⁴ (sous 2 800 K, TX-14), environ 25 fois la face éclairée de la Terre.
- **Refroidissement** : aucune loi simple publiée. [LO18] suit le refroidissement de la vapeur sur une vingtaine d'années ; [LU14] donne ensuite 10⁵ à 10⁶ ans, car l'atmosphère de vapeur retient la chaleur : une surface à 2 200 K ne rayonne plus que comme 450 à 800 K, donc invisible à l'œil.
  Règle : **2 300 K constants pendant 10 ans** simulés (**convention**), ensuite à fixer (§ 8). La mention « estimation : fragments non simulés » (EF-57) couvre ce choix.
- Rayon : celui de la simulation. Un tel astre est en réalité nettement gonflé (Carter et al. 2020, arXiv:1912.04936, résumé), sans loi publiée simple.
- Domaine : planètes rocheuses. Géantes et étoiles : pas de reformation en fusion.

## 4. Éclair et boule de feu [CO05]

$$R_f = 0{,}002\,E^{1/3}, \qquad T_t = \frac{R_f}{V_i}, \qquad \tau = \frac{\eta E}{2\pi R_f^2\,\sigma T_*^4}, \qquad T_* = 3\,000\ \text{K}, \qquad E = \tfrac12 m_p V_i^2$$

Demi-sphère de rayon `R_f`, à `T_*`, pendant `τ` ; luminance `ρ_V(3 000)` = 3,5978 × 10⁻³ fois celle du Soleil. `η` est la part de l'énergie rayonnée **à toutes les longueurs d'onde**, dans `2π` stéradians.

| Cible | η | Domaine |
|---|---|---|
| Terre | 3 × 10⁻³ | `V_i > 15 km/s`, gros corps qui touchent le sol. η connue à 10⁻⁴–10⁻² près |
| Mars, Vénus, Titan | 3 × 10⁻³ | « extrapolé » : `T_*` est celle de l'air terrestre |
| Sans atmosphère | 1,5 × 10⁻³ | « extrapolé » (**convention**) : η, 5 × 10⁻⁴ à 5 × 10⁻³ [NE24] ; température observée 2 000 à 4 500 K pour 85 % des éclairs [NE24] |

- **Durée selon la taille du projectile : non publiée.** Pour les petits éclairs lunaires (1 à 200 g pour plus de 75 % [NE24]) : 33 à 165 ms, bornes supérieures [BO18] ; déclin en `T = T₀ (1 + t/τ)^(−1/3)`, `τ` = 0,038 s (mers) ou 0,11 s
  (hauts plateaux) [AT26]. Une relation durée-magnitude existe, `t = 2,10 e^(−0,46 m)` s (Bouley et al. 2012, citée par arXiv:1905.04487) ; appliquée au plus gros éclair connu (magnitude 2,9), elle donne 0,55 s alors qu'il a duré plus de 8 s [MA14]. Elle n'est donc pas prolongeable.
- La formule ci-dessus donne 0,07 s pour ce même éclair : **durée incertaine d'un facteur ~100** sans atmosphère. À énergie égale, une durée plus longue veut dire un éclat plus faible.
- Une vitesse sous 15 km/s : « extrapolé ». Cible géante ou étoile : § 6.

| Cas | R_f | T_t | τ |
|---|---|---|---|
| Terre, 1,75 km, 1,5 × 10²¹ J (publié : 23 km ; 1,2 s ; 300 s) | 22 894 m | 1,1447 s | 297,5 s |
| Lune, météore de 10 m, 2,5133 × 10¹⁵ J (cas A d'[impacts.md](impacts.md#cas-de-référence-chiffrés)) | 271,92 m | 0,013596 s | 1,767 s |

Part visible (380 à 750 nm) d'un corps noir : 4,86 % à 2 500 K, 10,90 % à 3 000 K, 43,77 % à 5 772 K.

## 5. Gerbe de matière, cible sans atmosphère

**Vitesse de départ** selon la distance `r` au centre (Housen et Holsapple 2011, écrite par [RA21] éq. 3), `a` et `δ` rayon et densité du projectile, `U = V_i sin θ_C`, `R` rayon du cratère **transitoire** (`D_tc/2`, [impacts.md](impacts.md#cratère-ef-27)), `ρ` densité de surface :

$$\frac{v(r)}{U} = C_1\left[\frac{r}{a}\left(\frac{\rho}{\delta}\right)^{\nu}\right]^{-1/\mu}\left(1-\frac{r}{n_2R}\right)^{p}, \qquad n_1 a \le r \le n_2 R, \qquad M(<r) = k\,\rho\,\big(r^3 - (n_1 a)^3\big)$$

| Cible | µ | k | C₁ | n₁ | n₂ | p | ν |
|---|---|---|---|---|---|---|---|
| **Roche (retenu)** | 0,55 | 0,3 | 1,50 | 1,2 | 1,0 | 0,5 | 0,4 |
| Sable | 0,41 | 0,3 | 0,55 | 1,2 | 1,3 | 0,3 | 0,4 |

- Constantes lues dans [HI22] Table B1, `n₁` et `ν` dans [RA21]. La ligne « µ = 0,38 ; C₁ = 1,23 ; n₁ = 1 » de l'ancienne version est un ajustement de [RA21] à **une** expérience, pas le jeu publié. Table d'origine non lue.
- Domaine : tirs de laboratoire **verticaux**, roche en régime de résistance ; un grand cratère est en régime de gravité : « extrapolé ». `U = V_i sin θ_C` et la gerbe symétrique, à 45°, sont des **conventions** ; un impact oblique lance surtout vers l'avant. Ensuite : trajet balistique.
- **Masse au-dessus de la vitesse de libération** [HG20] : `M/m_p = C (v_lib/U)^(−3µ)`, `C = (3k/4π) C₁^(3µ)` = 0,13982. Mêmes constantes, donc même loi. Surestime jusqu'à ~70 fois si `V_i` < ~12 `v_lib` : c'est le cas de la Lune à 20 km/s (8,4), et de toute planète.
- Cas A, `ρ = δ`, impact **vertical** à 20 km/s : v = 21 176 m/s à r = 12 m ; 3 898,1 à 30 m ; 387,93 à 100 m ; 25,620 à 300 m. À 45° : M/m_p = 2,6539.
  Près de `n₁ a`, la loi dépasse `U` : borner `v` à `U` (**convention**).
- Poussière froide éclairée par l'étoile ; quantité vue à l'écran (épaisseur optique) : non modélisée.

## 6. Panache sur une planète géante [PL11]

Un seul événement, Shoemaker-Levy 9 : hauteur 3 000 km ; ~17 km/s si le départ est à 45°, plus de 12 km/s calculés pour 500 m, 750 m et 1 km. La hauteur observée ne dépend donc **pas nettement de la taille**. Masse au-dessus de `v` ∝ `v^(−1,4)` de 0,1 à 10 km/s (1 km), `v^(−1,6)` sinon.
Règle : hauteur `v²/(2g)` avec `v` = 12,2 km/s (3 000 km sur Jupiter, montée en `v/g` = 8,2 min), pour un projectile de 0,5 à 1 km ; ailleurs « extrapolé ». Température : non trouvée. Étoiles : rien (D190).

## 7. Données à enregistrer avec l'événement

Après le rechargement d'une partie, l'état d'avant `t_e` n'existe plus : ce qui en dépend est écrit **à l'application** de l'événement, en SI, `f64`, axes ICRF, et jamais recalculé à la lecture.
Origine : celle de la **région** de l'astre (barycentre du système solaire, ou origine fixe d'un système isolé), jamais une position universelle : à 9 × 10⁴ au, un `f64` ne garderait que 2 m.

**Supernova (lot A4a)** — en plus de l'instant, de l'étoile, de l'impulsion et des marques, déjà prévus

| Donnée | Unité | Raison |
|---|---|---|
| `μ` de l'étoile juste avant | m³/s² | Masse avant : texte, contrôle du bilan |
| `μ` éjecté (`M_ej GM☉`) | m³/s² | Vitesse, durée, éclat. La masse des neutrinos empêche de le déduire sans rejouer la recette d'EVA § 1.3 |
| Rayon de l'étoile juste avant | m | Choix du modèle, premier éclat ; l'utilisateur a pu le déverrouiller |
| Région de l'étoile | – | Origine de la position. Une étoile détruite n'est plus dans le monde : sa région ne se relit plus sur elle |
| Position et vitesse de l'étoile juste avant | m, m/s | Centre de la matière ; le reste, lui, part avec l'impulsion |
| Nature du résultat : rien, étoile à neutrons, trou noir | – | Nickel ou non ; le reste peut disparaître ensuite |

**Rupture et « Détruire » (lot A3a)** — en plus de l'instant, de l'astre, des amas et des marques

| Donnée | Unité | Raison |
|---|---|---|
| Cause : marée, forcée, « Détruire » | – | Textes, axe du nuage |
| `μ` et rayon de l'astre juste avant | m³/s², m | Taille et durée ; le rayon de l'amas change s'il est double |
| Corps `P` et son `μ`, **s'il existe** | –, m³/s² | Durée d'étirement ; `P` peut être modifié ou retiré ensuite |
| Position et vitesse de l'astre par rapport à `P` | m, m/s | Axe, `d`, `q`, `s`, `f` |
| Aspect de l'astre juste avant : catégorie et paramètres d'aspect ([ADR-0032](../adr/0032-astres-crees-parametres-aspect.md)), si l'amas ne les garde pas | – | Dessiner la bonne planète pendant qu'elle se défait |

**Se recalcule, à ne pas enregistrer** : `E`, `M_Ni`, `κ`, `v`, `t_d`, `L(t)`, `T(t)`, `R_s(t)`, `M_ν`, `a_fluide`, `τ`, `q`, `s`, `f`. **Température et luminosité de l'étoile avant** : aucune formule retenue ne s'en sert. Position des amas : lue dans la simulation.
Une supergéante (E2.2b) demandera en plus la **masse d'enveloppe d'hydrogène** : champ facultatif, à prévoir dès A4a pour ne pas changer le format.

**Impact** : même manque. L'événement ne garde que deux identifiants, et le rapport des scalaires (vitesse, angle, énergie, cratère). Il manque pour dessiner : `μ` et rayons des deux corps avant fusion, et leur position et vitesse relatives au contact (point d'impact, direction de la gerbe).

## 8. Reste ouvert

| Point | État |
|---|---|
| Durée d'un éclair selon la taille | Non publiée ; convention du § 4, facteur ~100 |
| Constantes d'éjection de la roche | Lues dans une source secondaire ; article de 2011 à lire |
| Astre reformé après 10 ans | À fixer sur prototype |
| Aspect d'une supernova après ~200 jours, matière vue de l'intérieur | Non modélisé |
| Supernova d'une étoile sans hydrogène | § 1.3 par défaut, non contrôlé |
| Étoile entre ~56 et 430 R☉ | § 1.3, non contrôlé ; saut d'éclat possible au seuil |
| Seuil « assez brillant pour être vu » (EF-61 (1)), quantité de poussière, température d'un panache | À fixer avec le `render-dev` |
| Plafond d'étirement 5, passage de 10 j, 10 ans à 2 300 K | Conventions d'aspect, modifiables sans nouvelle source |
