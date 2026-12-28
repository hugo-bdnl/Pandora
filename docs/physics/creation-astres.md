# Création d'étoiles et de planètes (E2.1)

_Version : 2026-12-23, révisée le même jour à la revue du lot 1b-1 (§ 2.1 continuité, masse < 1 M⊕ et domaine ; § 5 période et inclinaison ; § 6 centre d'une orbite, S-3, S-6, S-7, « non évaluée »), puis pour les orbites rétrogrades et inclinées (§ 6, cas F à I) ; le 2026-12-28 : albédos des corps réels (§ 3.1), hôte d'une lune près d'une paire (§ 6, cas J1 à J5). Propriétaire : `astrophysicist`. Tolérances : `TOL-81` à `TOL-88` ([tolerances.md](tolerances.md#création-dastres-e21)).
Exigences EF-47 à EF-55, ENF-28 ; décisions D147 à D158 ; ADR-0030, 0031, 0032. Sources consultées le 2026-12-23 sauf mention contraire._

Hors de ce modèle, par décision (livrables suivants) : évolution stellaire, vent, rupture par marée, supernova (E2.2) ; marées à long
terme (E2.4) ; atmosphère, anneaux et champ magnétique d'un astre créé (étape 4). Une valeur marquée **convention** est un choix de
Pandora, sans loi publiée derrière.

## Sources

| Réf. | Source | Ce qui a été lu |
|---|---|---|
| [EK18] | Eker et al. 2018, MNRAS 479:5491, doi:10.1093/mnras/sty1834 | arXiv:1807.02568, Tables 4, 5, § 3.3 et texte de la Table 7 |
| [F07] | Fortney, Marley, Barnes 2007, ApJ 659:1661, doi:10.1086/512120 | arXiv:astro-ph/0612671, éq. 7 et 8, Tables 1 et 4, § 5.2, note 3 |
| [LF14] | Lopez, Fortney 2014, ApJ 792:1, doi:10.1088/0004-637X/792/1/1 | arXiv:1311.0329, résumé, éq. 3 et texte attenant |
| [M24] | Müller et al. 2024, A&A 686:A296, doi:10.1051/0004-6361/202348690 | arXiv:2311.12593, éq. 5 (contrôle seulement) |
| [NSSDC] | NASA NSSDC, *Planetary Fact Sheets* | Pages Mercure à Pluton et Lune ; archives web.archive.org de la page Terre, 2006 à 2025 |
| [LI18] | Li et al. 2018, Nat. Commun. 9:3709, doi:10.1038/s41467-018-06107-2 | Résumé et texte : albédo de Bond de Jupiter 0,503 ± 0,012 |
| [BU17] | Buratti et al. 2017, Icarus 287:207, doi:10.1016/j.icarus.2016.11.012 | arXiv:1604.06129 : Bond 0,72 ± 0,07 (Pluton), 0,25 ± 0,03 (Charon), « preliminary » |
| [CA11] | Cowan, Agol 2011, ApJ 729:54, doi:10.1088/0004-637X/729/1/54 | arXiv:1001.0012 : facteurs 1/4 et 2/3 |
| [SU00] | Sudarsky, Burrows, Pinto 2000, ApJ 538:885, doi:10.1086/309160 | arXiv:astro-ph/9910504, résumé : classes I (≤ 150 K), II (~250 K), III (≥ 350 K), IV (900 à 1 500 K) |
| [HW99] | Holman, Wiegert 1999, AJ 117:621, doi:10.1086/300695 | arXiv:astro-ph/9809315, éq. 1 et 3, domaines ; particules « on initially circular, prograde orbits in the plane of the binary » |
| [P15] | Petrovich 2015, ApJ 808:120, doi:10.1088/0004-637X/808/2/120 | arXiv:1506.05464, résumé, éq. 1, § 5.1 |
| [BG06] | Barnes, Greenberg 2006, ApJ 647:L163, doi:10.1086/507521 | arXiv:astro-ph/0607210, éq. 2, attribuée à Gladman 1993 |
| [RF20] | Rosario-Franco et al. 2020, AJ 159:260, doi:10.3847/1538-3881/ab89a7 | arXiv:2005.06521, § 3.1.1, Table 1 |
| [D06] | Domingos, Winter, Yokoyama 2006, MNRAS 373:1227, doi:10.1111/j.1365-2966.2006.11104.x | **Article non lu** (accès refusé). Ses deux formules sont recopiées par Cuntz et al. 2013, PASA 30:e033, doi:10.1017/pas.2013.011 (arXiv:1304.1157, éq. 4 et 5), lu ; les coefficients progrades sont aussi dans [RF20] Table 1 |
| [Q20] | Quarles, Li, Kostov, Haghighipour 2020, AJ 159:80, doi:10.3847/1538-3881/ab64fa | arXiv:1912.11019, § 2 et 3, Tables 1 à 4. Sa Table 4 recopie [HW99] avec `0,650 e²` ; [HW99] éq. 1 écrit `0,150`, valeur gardée |
| [Q21] | Quarles, Eggl, Rosario-Franco, Li 2021, AJ 162:58, doi:10.3847/1538-3881/ac042a | arXiv:2105.00034, § 3.2, éq. 9 |
| [G24] | Georgakarakos, Eggl, Ali-Dib, Dobbs-Dixon 2024, AJ 168:224, doi:10.3847/1538-3881/ad7a78 | arXiv:2404.13746v2, § 2 à 4, éq. 10 à 12 |
| [GR17] | Grishin, Perets, Zenati, Michaely 2017, MNRAS 466:276, doi:10.1093/mnras/stw3096 | arXiv:1609.05912v2, éq. 3, 6, 7, 16, Table 1 |
| [BP24] | Bhaskar, Perets 2024, ApJ 973:108, doi:10.3847/1538-4357/ad62f9 | arXiv:2404.07264v1, § 1, 4, 5, 10 |
| [MG12] | Morais, Giuppone 2012, MNRAS 424:52, doi:10.1111/j.1365-2966.2012.21151.x | arXiv:1204.4718v2, résumé, § 4, conclusions |
| [G93] | Gladman 1993, Icarus 106:247, doi:10.1006/icar.1993.1169 | **Article non lu**. Utilisé par [BG06] éq. 2 |
| [PM13] | Pecaut, Mamajek 2013, ApJS 208:9, doi:10.1088/0067-0049/208/1/9 | Table en ligne, version 2022.04.16, colonnes Teff et BCv (https://www.pas.rochester.edu/~emamajek/EEM_dwarf_UBVIJHK_colors_Teff.txt) |
| [HZN] | Manuel JPL Horizons, https://ssd.jpl.nasa.gov/horizons/manual.html | « fixed obliquity of 84381.448 arcsec at the J2000.0 standard epoch » |

Constantes : [constantes.md](constantes.md). `M⊕ = 5,9722 × 10²⁴ kg` et `R⊕ = 6,371 × 10⁶ m` ([NSSDC], unités de conversion de ce fichier) ;
`R_J = 7,1492 × 10⁷ m` ([F07] note 3). La masse saisie en kg donne `GM = G m` (provenance `Created`, ADR-0032 amendement 2 ; incertitude relative de G : 2,2 × 10⁻⁵) ;
une étoile saisie en M☉ donne `GM = M (GM)☉ᴺ`, sans passer par G.

## 1. Étoile créée

**Loi** : [etoiles.md](etoiles.md), valeurs brutes, sans ancrage. `M = GM/(GM)☉ᴺ`.

| Valeur | Verrouillée | Déverrouillée |
|---|---|---|
| Rayon R | `f_R(M)` | valeur saisie |
| Température T | `f_T(M)`, **avec le rayon de la loi**, même si R est déverrouillé | valeur saisie |
| Luminosité L | toujours `L = L☉ᴺ (R/R☉ᴺ)² (T/T☉ᴺ)⁴` avec les R et T **en vigueur** | sans objet |
| Période de rotation | 25,379 995 j (= 360°/14,1844° par jour, Soleil, [orientation-corps.md § 3](orientation-corps.md#3-éléments)) : **convention** | valeur saisie |
| Axe | perpendiculaire au plan de l'orbite ou, sans orbite, au plan de référence (§ 5) : **convention** | sans objet (hors liste D154) |

- La forme normalisée de L est obligatoire. Avec `4πR²σT⁴` en SI, L s'écarte de 2,4 × 10⁻⁶ de la relation (les valeurs nominales de
  l'IAU sont arrondies) et `TOL-28` échoue. Avec la forme normalisée, une étoile verrouillée redonne `f_L(M)` à l'arrondi près.
- Masse modifiée : R, T, L verrouillées sont recalculées, une valeur déverrouillée ne bouge pas (D158).
- Rotation : une seule période pour toutes les masses est fausse pour une étoile chaude, qui tourne bien plus vite. Aucun effet
  dynamique (sphère, sans J2) ; seule la vitesse de rotation affichée en dépend.
- **Domaine : 0,179 ≤ M ≤ 31 M☉, vérifié** dans [EK18] (Tables 4 et 5, légendes et conclusion : c'est l'étendue de l'échantillon, pas une
  limite physique ; les auteurs marquent eux-mêmes 35, 44 et 64 M☉ comme « extrapolated values »). Au-delà : EF-19, « extrapolé ».
- Erreur de la loi (dispersion, 1 σ) : L de 0,076 à 0,165 dex selon le morceau, R 0,176 R☉ sous 1,5 M☉, T 0,042 dex au-dessus.

## 2. Planète créée

### 2.1 Rayon

Entrées : `m = M/M⊕`, fraction de glace `x_i`, fraction de gaz `x_g` (H/He), en masse ; `x_i ≥ 0`, `x_g ≥ 0`, `x_i + x_g ≤ 1`, sinon refus. Le
reste est de la **roche de type terrestre** : 2/3 silicates, 1/3 fer. `log` en base 10. Aucune loi publiée ne couvre les trois
composants : **l'assemblage ci-dessous est de l'astrophysicist**, à partir de formules publiées.

**Partie solide**, masse `m_c = (1 − x_g) m`, part de glace `x = x_i/(1 − x_g)` ([F07] éq. 7 et 8), `ℓ = log m_c` :

```text
q8(ℓ)    = (0,0592·(2/3) + 0,0975) ℓ² + (0,2337·(2/3) + 0,4938) ℓ + (0,3102·(2/3) + 0,7932)
q7(ℓ, x) = (0,0912 x + 0,1603) ℓ² + (0,3330 x + 0,7387) ℓ + (0,4639 x + 1,1193)
r_c(m_c, x) = q8(ℓ) · q7(ℓ, x)/q7(ℓ, 0)          en R⊕
m_c < 0,01 : r_c(0,01, x) · (m_c/0,01)^(1/3)      densité constante
m_c > 316  : r_c(316, x)
```

Le rapport `q7(x)/q7(0)` applique l'effet de la glace à une roche qui contient du fer ; [F07] éq. 7 le donne pour une roche sans fer.

**Planète avec gaz** (`x_g > 0`) :

- **Branche N**, `m ≤ 17` : `r = r_c + 2,06 g(m) (x_g/0,05)^0,59`, `g = m^(−0,21)` pour `m ≥ 1` ([LF14] éq. 3, à 5 milliards d'années et 1 fois le flux reçu par la Terre).
  Pour `m < 1`, hors du domaine de [LF14] : `g = m^(1/3)` (enveloppe à densité constante, **convention**, comme la partie solide sous 0,01). Prolonger `m^(−0,21)` ferait
  grossir la planète quand sa masse baisse : 8,4 R⊕ à 0,01 M⊕ et 10 % de gaz.
- **Branche G**, `m ≥ 20` : [F07] Table 4 (4,5 milliards d'années, **1,0 au**), rayons en `R_J`, « — » = noyau plus lourd que la planète :

| Noyau (M⊕) \ m | 17 | 28 | 46 | 77 | 129 | 215 | 318 | 464 | 774 | 1292 | 2154 | 3594 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 1,014 | 0,993 | 0,983 | 1,011 | 1,050 | 1,074 | 1,081 | 1,084 | 1,091 | 1,096 | 1,075 | 1,030 |
| 10 | 0,576 | 0,738 | 0,845 | 0,931 | 0,997 | 1,041 | 1,058 | 1,068 | 1,082 | 1,090 | 1,072 | 1,028 |
| 25 | — | 0,400 | 0,666 | 0,820 | 0,924 | 0,993 | 1,026 | 1,046 | 1,069 | 1,082 | 1,067 | 1,025 |
| 50 | — | — | — | 0,633 | 0,810 | 0,920 | 0,974 | 1,011 | 1,048 | 1,068 | 1,058 | 1,020 |
| 100 | — | — | — | — | 0,578 | 0,782 | 0,878 | 0,942 | 1,007 | 1,041 | 1,041 | 1,010 |

  1. Pour chaque colonne `m_j`, ajouter le nœud (noyau = `m_j`, rayon = `r_c(m_j, x)`) : planète sans gaz.
  2. Dans la colonne, interpoler linéairement le rayon au noyau `(1 − x_g) m_j`.
  3. Entre les deux colonnes voisines `m_j ≤ m < m_{j+1}`, à `x_g` constant, interpoler linéairement en `ln m`, `w = ln(m/m_j)/ln(m_{j+1}/m_j)`.
     `m ≥ 3594` : valeur de la dernière colonne, sans l'étape 4.
  4. Ajouter `(1 − x_g) [r_c(m, x) − (1 − w) r_c(m_j, x) − w r_c(m_{j+1}, x)]`. Ce terme, nul sur une colonne et ≤ 0,1 % du rayon ailleurs, rend le
     rayon sans gaz quand `x_g → 0` ; sans lui la loi sautait de 0,1 % au premier gramme de gaz.
- **Entre 17 et 20 M⊕** (les deux sources sont valides) : `r = (1 − w) N + w G`, `w = ln(m/17)/ln(20/17)`.

Avec `x_g = 1`, `r_c = 0` et `x` n'intervient que dans un nœud jamais atteint : prendre `x = 0`. La loi est continue en masse et en composition
(contrôlé de 17 à 4 000 M⊕, `x` = 0, 0,5 et 1 : 2 × 10⁻¹⁴).

**Domaine.** Dedans : aucune marque. Dehors : calcul poursuivi, valeur marquée `Speculative`, motif « extrapolé », jamais bloquant (D27).

| Composition | Domaine |
|---|---|
| Sans gaz | `0,01 ≤ m ≤ 100` ([F07] § 5.3) |
| Avec gaz, `m < 20` | `1 ≤ m` et `10⁻⁴ ≤ x_g ≤ 0,20` ([LF14] : 1 à 20 M⊕, 0,01 à 20 %) |
| Avec gaz, `m ≥ 20` | `m ≤ 3594` et `(1 − x_g) m ≤ 100` |

Entre 17 et 20 M⊕ la branche N compte encore : à 17 M⊕ et `x_g = 1` elle donne 6,65 R⊕ contre 11,38 dans [F07], d'où la borne de 20 et non 17. Bornes
admises à `8 ε` relatif près (ε = 2⁻⁵²) : une masse saisie en M⊕ et relue depuis les kg peut s'en écarter de quelques ulp.

**Erreur.** Sources : 1,5 % (roche et fer), 2,5 % (glace et roche), jusqu'à 10 % à 0,01 M⊕ ; 0,1 dex, soit 26 %, sur l'enveloppe de [LF14]. Contre
les corps réels (rayons [NSSDC] ; compositions supposées, donc contrôle et non validation) :

| Corps | `x_i` ; `x_g` | Écart | Corps | `x_i` ; `x_g` | Écart |
|---|---|---|---|---|---|
| Terre | 0 ; 0 | 0,0 % | Titan | 0,35 ; 0 | −12,8 % |
| Vénus | 0 ; 0 | −0,7 % | Uranus | 0,65 ; 0,10 | +7,3 % |
| Mars | 0 ; 0 | −6,2 % | Neptune | 0,65 ; 0,10 | +10,4 % |
| Mercure | 0 ; 0 | +4,4 % | Saturne | 0,13 ; 0,737 | +6,4 % |
| Lune | 0 ; 0 | −5,1 % | Jupiter | 0,04 ; 0,921 | +4,9 % |

Retenir **± 15 %** dans le domaine. Contrôle par la moyenne des exoplanètes ([M24], `1,02 m^0,27` sous 4,37 M⊕) : 1,02 contre 1,00 à 1 M⊕.
[M24] ne dépend pas de la composition et **ne donne aucune borne basse de validité** : relation non utilisée.

Ignoré : chaleur reçue (une géante à 0,045 au est plus grande de 1 à 9 % ; [F07] Table 4, blocs 0,045 et 1,0 au), âge (le rayon vaut pour
~4,5 à 5 milliards d'années), épaisseur de l'atmosphère transparente, aplatissement. Le rayon ne dépend **pas** de l'orbite.

**Valeurs de contrôle** (`TOL-81`) :

| m | x_i | x_g | r (R⊕) | m | x_i | x_g | r (R⊕) |
|---|---|---|---|---|---|---|---|
| 1 | 0 | 0 | 1,000000 | 5 | 0 | 0,05 | 2,971508 |
| 1 | 0,5 | 0 | 1,207228 | 10 | 0,3 | 0,1 | 3,911773 |
| 1 | 1 | 0 | 1,414455 | 18,5 | 0,3 | 0,1 | 3,722883 |
| 0,1 | 0 | 0 | 0,487367 | 30 | 0,2 | 0,3 | 5,854752 |
| 0,001 | 0 | 0 | 0,11542084 (extrapolé) | 95,16 | 0,13 | 0,737 | 9,725029 |
| 5 | 0,25 | 0 | 1,685407 | 317,83 | 0,04 | 0,92 | 11,502882 |
| 0,1 | 0 | 0,05 | 1,435233 (extrapolé) | | | | |

**Masse modifiée après création** : rayon verrouillé → cette loi ; rayon déverrouillé → inchangé. La règle « densité constante » d'EF-17
reste celle des corps réels et des corps de `spawn-body`.

### 2.2 Classe, albédo, rotation, inclinaison par défaut

Classe (**convention**, sert aussi à la teinte unie) : `gaz` si `x_g ≥ 0,01` ; sinon `glace` si `x_i ≥ 0,05` ; sinon `roche`. Le seuil de 1 % suit [LF14] (dès
~1 % de H/He, l'enveloppe fixe le rayon) ; celui de 5 % est arbitraire.

| Classe | Albédo de Bond | Modèle réel | Période de rotation | Inclinaison |
|---|---|---|---|---|
| Roche | 0,250 | Mars, [NSSDC] | 23,934 471 h (Terre, [PCK11]) | 0° |
| Glace | 0,72 | Pluton, [BU17] (Charon : 0,25) | 23,934 471 h | 0° |
| Gaz | 0,503 | Jupiter, [LI18] (0,343 dans [NSSDC], plus ancien) | 9,924 920 h (Jupiter, système III, [PCK11]) | 0° |

Aucune loi ne prédit ces trois grandeurs : ce sont des valeurs d'analogues réels. Elles ne dépendent ni de l'étoile ni de la température.

**Un seul albédo : celui de Bond**, dans [0 ; 1].

- Température d'équilibre (§ 3) : utilisé tel quel.
- Rendu : réflectance lambertienne `ρ = A`, la même en R, V et B avant teinte. Une sphère lambertienne uniforme de réflectance `ρ` a exactement
  l'albédo de Bond `ρ` et l'albédo géométrique `2ρ/3`. Erreur : le Bond couvre tout le spectre, pas la bande V, et une vraie
  surface n'est pas lambertienne (Terre : 0,294 et 0,434, [NSSDC]).
- La surface générée doit garder une réflectance moyenne pondérée par l'aire égale à `A`.

Le formulaire écrit « albédo de Bond », jamais « albédo » seul.

## 3. Température d'équilibre

Pour toutes les étoiles k de la région, distance `d_k` centre à centre à l'instant affiché :

$$T_{eq} = \Big[\frac{(1-A)}{4\,\sigma}\sum_k \frac{L_k}{4\pi d_k^2}\Big]^{1/4}$$

- Facteur 1/4 : chaleur répartie sur toute la sphère, émissivité 1 ([CA11]). C'est une température de corps noir moyenne, pas celle du
  sol. Sans redistribution, l'hémisphère de jour monterait à `(8/3)^{1/4}` = 1,278 fois cette valeur ([CA11], facteur 2/3).
- Les flux s'ajoutent, jamais les températures. `L_k` calculée à la lecture par la forme normalisée du § 1, depuis le rayon et la température en vigueur (la même que celle publiée au rendu, `Emission`), jamais lue au magasin : une étoile d'E1.2 dont seul le rayon a changé y garde une valeur périmée. Soleil non modifié : `L☉ᴺ`.
- Mention affichée : « Température d'équilibre, sans atmosphère ». Aucune étoile, ou `A = 1` : afficher « — » ou 0 K, sans erreur.
- Instantanée : sur une orbite excentrique elle varie comme `r^{−1/2}` ; l'inertie thermique est ignorée.
- Ignoré : effet de serre, chaleur interne (Jupiter émet plus qu'il n'absorbe, [LI18]), éclipses, lumière d'une planète voisine, marées,
  temps de lumière, étoiles d'une autre région.
- **Incertitude** : `δT/T = δL/(4L)` et `δA/(4(1 − A))`. La dispersion de [EK18] (0,129 dex à 1 M☉, 0,165 dex à 5 M☉) donne ± 7 % et ± 9 % (1 σ), soit
  environ ± 20 K vers 270 K. Afficher au kelvin entier.

**Écart de 254,0 K avec la fiche NSSDC : réglé.** La formule est juste, la fiche n'est pas à jour. Les pages archivées de 2018 à début 2023 donnent
« Bond albedo 0.306, 1361.0 W/m², 254.0 K » ; celle du 2024-01-12 donne 0,294 **avec la même température**. Calcul : 254,03 K pour 0,306 et 255,12 K
pour 0,294. Avant, 1367,6 W/m² et 0,306 donnaient 254,3 K, valeur de la page de 2006. Mercure, Vénus, Mars, Jupiter à Neptune et la Lune sont
retrouvés à 0,08 K près. Pluton a le même défaut (0,72 donne 32,2 K, la page écrit 37,5). **Référence de test : 255,12 K, pas 254,0.**

| Cas (`TOL-82`) | A | `T_eq` (K) |
|---|---|---|
| Soleil (`L☉ᴺ`), 1 au | 0,306 | 254,0386 |
| Soleil, 1 au | 0,294 | 255,1297 |
| Étoile créée de 1 M☉ (3,766 795 × 10²⁶ W), 1 au | 0,25 | 257,9736 |
| Même étoile à 1 au + étoile créée de 0,3 M☉ (3,520 253 × 10²⁴ W) à 0,5 au | 0,25 | 260,3514 |
| Même étoile à 1 au + étoile créée de 5 M☉ (2,810 515 × 10²⁹ W) à 50 au | 0,25 | 275,3795 |
| Soleil, 0,05 au | 0,25 | 1158,351 |

### 3.1 Albédos de Bond des corps réels (rapport de système, EF-66)

Lus le 2026-12-28. À recopier dans une table du code (`crates/content`), pas dans `data/`. Un corps absent de la table : « non disponible », jamais une valeur par défaut.
Choix entre plusieurs sources : une valeur donnée comme bolométrique (tout le spectre) d'abord, puis la plus récente. « V » : mesurée en lumière visible seulement.

| Horizons | Corps | A | ± | Source, endroit lu | Autres valeurs, réserves |
|---|---|---|---|---|---|
| 199 | Mercure | 0,088 | 0,003 | Mallama 2017, arXiv:1703.02670, résumé et Table 1 | 0,068 [NSSDC] |
| 299 | Vénus | 0,76 | non publiée | Haus et al. 2016, Icarus 272:178, doi:10.1016/j.icarus.2016.02.048, prépublication DLR, résumé | Modèle ajusté : 0,750 à 0,768 selon les réglages. 0,80 ± 0,02 : Tomasko et al. 1980, doi:10.1029/ja085ia13p08187, résumé, « preliminary » |
| 399 | Terre | 0,294 | non publiée | [NSSDC], fiche Terre du 2024-11-15 | 99,1/340,0 = 0,2915 : Loeb et al. 2018, doi:10.1175/JCLI-D-17-0208.1, Table 5. Écart : 0,2 K |
| 301 | Lune | 0,11 | non publiée | [NSSDC], fiche Lune du 2024-01-11 | Mal fixé. 0,136 à 7° de phase (Matthews 2008, doi:10.1364/AO.47.004981, résumé) n'est pas un albédo de Bond. La loi des modèles thermiques (Hayne et al. 2017, arXiv:1711.00977, Table A1), intégrée sur la sphère, donne 0,23 (calcul), soit 261 K au lieu de 270 |
| 499 | Mars | 0,241 | 0,016 | Creecy et al. 2022, PNAS, doi:10.1073/pnas.2121084119, Résultats | Déduit de l'émission thermique **en supposant** le bilan annuel équilibré. 0,250 [NSSDC] |
| 599 | Jupiter | 0,503 | 0,012 | [LI18], résumé (Cassini) | 0,343 ± 0,032 avant Cassini, repris par [NSSDC] |
| 699 | Saturne | 0,41 | 0,02 | Wang et al. 2024, Nat. Commun. 15:5045, doi:10.1038/s41467-024-48969-9, résumé (Cassini) | 0,34 ± 0,03 (Voyager). Ombre et lumière des anneaux ignorées ici |
| 799 | Uranus | 0,349 | 0,016 | Irwin et al. 2025, arXiv:2502.18971, résumé : moyenne sur une orbite | 0,326 à 0,348 selon la saison (Wang et al. 2025, arXiv:2502.20722) ; 0,300 ± 0,049 (Voyager) |
| 899 | Neptune | 0,290 | 0,067 | Pearl, Conrath 1991, J. Geophys. Res. 96:18921, résumé (NTRS 19920029279) | Voyager ; aucune révision trouvée |
| 999 | Pluton | 0,41 | 0,06 | Verbiscer et al. 2022, PSJ 3:95, doi:10.3847/PSJ/ac63a6, Table 18 (New Horizons, V) | **Désaccord** : 0,72 ± 0,07 [BU17], « preliminary », avec l'intégrale de phase de Triton ; 0,54, bolométrique, au nord de 30° S seulement (Hofgartner et al. 2023, PSJ 4:132, doi:10.3847/PSJ/ace3ab, résumé). De 39 à 32 K. 0,54 n'est pas retenu : une partie du globe seulement, sans incertitude publiée |
| 901 | Charon | 0,29 | 0,05 | Buratti et al. 2019, ApJL 874:L3, doi:10.3847/2041-8213/ab0bff, résumé et éq. 4 : visible, « close to the bolometric » | 0,25 ± 0,04 (Verbiscer 2022, Table 18) ; 0,25 ± 0,03 [BU17] |
| 1; | Cérès | 0,037 | 0,002 | Li et al. 2019, arXiv:1812.08361, § 4 (Dawn) : mesuré à 555 nm, donné comme bolométrique | – |
| 501 | Io | 0,52 | non publiée | Simonelli et al. 2001, J. Geophys. Res. 106, doi:10.1029/2000JE001350, résumé : moyenne bolométrique | Chaleur interne non comptée |
| 502 | Europe | 0,64 | 0,06 | Lange et al. 2026, arXiv:2604.14374v2, § 3.1 (Galileo PPR) : dispersion de la carte, surface observée seulement | 0,68 ± 0,05 (Grundy et al. 2007, cité par Ashkenazy 2019, arXiv:1608.07372) |
| 503 | Ganymède | 0,35 | non publiée | Squyres, Veverka 1982, doi:10.1016/0019-1035(82)90172-5, résumé (NTRS 19830035745) (Voyager, 0,4 à 0,6 µm) | 0,42 ± 0,07, préliminaire (EPSC2026-1104) |
| 504 | Callisto | 0,11 | non publiée | Idem | – |
| 606 | Titan | 0,26 | 0,252 à 0,265 | Creecy et al. 2021, GRL, doi:10.1029/2021GL095356, Résultats (Cassini) : 0,264 en 2004-05, 0,252 en 2010, 0,265 en 2017 | Arrondi des trois |
| 705 | Miranda | 0,200 | 0,030 | Karkoschka 2001, Icarus 151:51, doi:10.1006/icar.2001.6596, Table VII, **lue dans** Detre et al. 2020, arXiv:2006.09795, Table 6 | Valeurs « q × I/F », domaine de longueur d'onde non vérifié ; article d'origine non lu |
| 701 | Ariel | 0,230 | 0,025 | Idem | 0,22 ± 0,1 (Nelson et al. 1987, doi:10.1029/JA092iA13p14905, résumé) |
| 702 | Umbriel | 0,100 | 0,010 | Idem | 0,07 ± 0,05 (idem) |
| 703 | Titania | 0,170 | 0,015 | Idem | 0,16 ± 0,12 (idem) |
| 704 | Obéron | 0,140 | 0,015 | Idem | 0,19 ± 0,22 (idem) |
| 801 | Triton | 0,85 | 0,05 | Hillier et al. 1991, J. Geophys. Res. 96:19203, doi:10.1029/91JA01736, résumé : bolométrique (Voyager) | 0,81 ± 0,04 (Verbiscer 2022, V) ; ~0,65 (1990, doi:10.1029/gl017i010p01761, résumé) : de 1,24 fois la température |

- Sans sous-système chargé, Mars à Pluton portent les identifiants de barycentre 4 à 9 : même albédo. Pallas et Vesta ne sont que comptées dans le rapport : pas de valeur à donner.
- **Limites** : température d'équilibre, pas de surface. Vénus : ~229 K ici, bien moins qu'au sol ; Terre : ~255 K, sans effet de serre. Les géantes émettent plus qu'elles n'absorbent, et leur chaleur interne n'est pas
  comptée (Neptune : 46,6 K d'équilibre, 59,3 K mesurés, Pearl et Conrath 1991). Albédo supposé constant : il changerait si l'atmosphère, la glace ou le spectre de l'étoile changeaient ; après une supernova, « estimation ».
- L'analogue « glace » du § 2.2 reste 0,72 : c'est une convention pour les astres créés, plus la valeur retenue pour Pluton.

Contrôle (`TOL-96` (b)) : `L☉ᴺ`, distance = demi-grand axe des fiches [NSSDC]. 1 361,1665 W/m² à 1 au.

| Corps | d (au) | A | `T_eq` (K) |
|---|---|---|---|
| Vénus | 0,72333199 | 0,76 | 229,0572 |
| Terre | 1,00000011 | 0,294 | 255,1297 |
| Jupiter | 5,20336301 | 0,503 | 102,4488 |

Dans le rapport, la distance est celle de l'instant : la Terre va de 253 à 257 K, Mercure de 398 à 491 K.

## 4. Placement

- **État posé** : `r = r_c + Δr`, `v = v_c + Δv` à `t_e`, `Δ` venant des éléments par `sim::kepler::state_from_elements`. Les corps existants gardent leur état.
- **Centre** : un corps, ou le barycentre d'une paire : `r_c = (μ₁r₁ + μ₂r₂)/(μ₁ + μ₂)`, de même pour `v_c`.
- **μ** : `μ_centre + μ_créé`, avec `μ_centre = μ₁ + μ₂` pour une paire. Pour une planète qui porte des lunes repliées, le GM intégré `μ_P'`. Exact
  pour un corps ; pour une paire, c'est le terme dominant (le quadripôle de la paire est ignoré, comme dans l'aperçu).
- **Orbites permises** : `0 ≤ e < 1`, `a > 0`, `i` de 0 à 180°. Refus si `|r_c| + a(1 + e) > 10¹⁵ m`, distance comptée depuis l'origine de la région
  (condition suffisante de EF-48 (2)). Non liée : par position et vitesse.
- **Plan de référence**, écrit dans la charge utile :

| Valeur | Plan et origine des longitudes | Par défaut pour |
|---|---|---|
| `ecliptic_j2000` | ICRF tourné autour de x de **84 381,448″** ([HZN]) ; origine : axe x ICRF | étoile, paire d'étoiles, système isolé, position et vitesse |
| `center_equator` | plan perpendiculaire au pôle du centre à `t_e` ; origine : nœud `(−sin α₀, cos α₀, 0)` | planète ou autre corps qui a un pôle |
| `icrf` | plan équatorial ICRF ; origine : axe x | jamais (choix manuel) |

  Centre sans pôle : `ecliptic_j2000`, écrit et affiché. On prend 84 381,448″ et non 84 381,406″ (ε₀ d'affichage) pour que des éléments
  copiés de JPL redonnent l'orbite de JPL ; l'écart vaut 2,0 × 10⁻⁷ rad, 30 km à 1 au.
- **Éléments dégénérés** : l'état est toujours défini. À la relecture, `ω` n'a pas de sens si `e = 0`, ni `Ω` si `i = 0` ou 180° : comparer
  `ω + M`, `Ω + ω` ou `Ω + ω + M`. Le formulaire garde les valeurs saisies.
- **Aller-retour** (`TOL-83`). Perte due à l'addition de `r_c` et `v_c` en f64. Avec `ε = 2⁻⁵²`, `q = a(1 − e)`, `v_a` la vitesse à l'apoastre :

$$\eta = 4\varepsilon + \frac{ulp(\max(|r_c|, q))}{q} + \frac{ulp(\max(|v_c|, v_a))}{v_a}$$

  Seuil `20 η`. Mesuré (portage Python de `kepler.rs`, 80 000 cas, `e ≤ 0,95`, centres au Soleil, à la Terre, à Neptune et à 9,9 × 10¹⁴ m) : pire rapport 7,0.
  Exemples de `η` : 1,2 × 10⁻¹⁵ autour du Soleil, 1,7 × 10⁻¹¹ pour 0,05 au à 9,9 × 10¹⁴ m.
- **Dérive d'ensemble.** Le corps créé apporte sa quantité de mouvement ([evenements-corps-massifs.md § 3](evenements-corps-massifs.md#3-repère--pas-de-recentrage)).
  Une étoile de 1 M☉ en orbite à 10 au du Soleil donne au système 6,7 km/s, soit 140 au par siècle. C'est la conséquence exacte de la saisie ;
  distances et vitesses relatives sont justes.

## 5. Orientation

Révise [orientation-corps.md](orientation-corps.md) pour les corps de `create-body`. Entrées : période sidérale `P ≥ 1 s`, inclinaison `ε` de 0 à 180°, calculées
une fois à `t_e`.

1. `ĥ` = normale de l'orbite saisie, `n̂` = direction de son nœud ascendant (`Ω` saisi, même si `i = 0`), en ICRF. Sans orbite : `ĥ` = normale du plan de
   référence, `n̂` = son origine des longitudes.
2. Pôle (sens de la rotation) : **`k = cos ε ĥ + sin ε (ĥ × n̂)`**. D154 ne donne pas de direction à l'inclinaison : ce choix est une
   **convention**, qui redonne la Terre (`ε` = 23,44°, `i = 0`, `Ω = 0` : pôle vers la longitude écliptique 90°).
3. `α₀ = atan2(k_y, k_x)`, `δ₀ = atan2(k_z, √(k_x² + k_y²))` ; si `√(k_x² + k_y²) < 10⁻¹²`, `α₀ = 0`. `α₀` est ramenée dans [0 ; 360°[ avant d'être écrite au magasin. Pas de terme en T ni périodique.
4. `W = W₀ + Ẇ d`, `Ẇ = 360 × 86 400/P` (degrés par jour, toujours > 0), `W₀ = −Ẇ d(t_e)` modulo 360 : méridien origine au nœud à `t_e`. Rotation
   rétrograde : `ε > 90°`, jamais `P < 0`.
   **Bornes de P** (conventions techniques, sans loi derrière) : pas de maximum, `P` finie suffit (`Ẇ → 0`, l'astre ne tourne plus). Minimum 1 s : en 2076
   `Ẇ d` vaut alors ~10¹² °, connu à 1,2 × 10⁻⁴ ° ; plus bas l'orientation perd son sens, puis `Ẇ d` déborde et `W₀` n'est plus un nombre.
5. **Modifier la période** à `t_m` : `W₀' = W(t_m) − Ẇ' d(t_m)`, sans saut d'image. **Modifier l'inclinaison** : `ĥ` = normale de l'orbite osculatrice
   autour du même centre à `t_m` (du plan de référence si le centre a disparu ou si l'orbite n'est plus liée), `k' = cos ε' ĥ + sin ε' û`. `û` garde l'azimut de
   l'axe actuel `k` : direction de `k − (k·ĥ) ĥ` ; si sa norme est < 10⁻¹² (axe sur la normale), `û = ĥ × n̂`. Là, `n̂` = nœud osculateur, ou origine du plan
   si `sin i < 10⁻¹²` (nœud réduit à l'arrondi). Reprendre toujours le nœud osculateur est faux : posé à `i = 0`, il est quelconque dès que
   les perturbations agissent (173° après 1 an, planète à 1 au avec Jupiter), et passer de 23° à 24° ferait basculer l'axe de ~47°. Modifier masse, rayon ou état ne change pas l'axe.
6. Le magasin garde `ε` tel que saisi. Si l'orbite précesse ensuite, l'inclinaison réelle s'écarte : libellé « inclinaison à la création ».

Avertissement non bloquant si `P < 2π √(R³/GM)` (vitesse orbitale à l'équateur) : « rotation plus rapide que la limite de cohésion ». Limite :
1,41 h pour la Terre, 2,87 h pour Jupiter, 2,78 h pour 1 M☉. Aplatissement ignoré.

| Cas (`TOL-84`), plan `ecliptic_j2000` | `ε` ; `i` ; `Ω` | `α₀` ; `δ₀` (°) |
|---|---|---|
| Sans inclinaison | 0 ; 0 ; 0 | 270,000000 ; 66,560709 |
| Terre idéale | 84 381,448″ ; 0 ; 0 | — ; 90,000000 |
| Couché | 97,77 ; 0 ; 0 | 90,000000 ; 15,669291 |
| Orbite inclinée | 30 ; 10 ; 50 | 213,296891 ; 71,732049 |
| Renversé | 180 ; 0 ; 0 | 90,000000 ; −66,560709 |

## 6. Avertissements de stabilité

Calculés à la saisie, sur les éléments osculateurs à `t_e`, pour toute paire qui contient **au moins un astre créé ou modifié**. Jamais bloquants.
Texte : « orbite probablement instable », avec le critère. L'absence d'avertissement ne se dit pas « orbite stable ».

| # | Situation | Avertir si | Domaine publié |
|---|---|---|---|
| S-1 | Contact | `a(1 − e) ≤ R_centre + R_créé` | exact à deux corps |
| S-2 | Roche | `a(1 − e) ≤ 2,456 R_S (μ_P/μ_S)^{1/3}`, règle R-1 d'[impacts.md](impacts.md#règle-sans-état-lot-p6-question-a2-2026-11-11--confirmé-avec-modification) (`μ_S ≤ 0,1 μ_P`) | satellite fluide |
| S-3 | Deux planètes du même centre | `p/a ≤ crit` **et** `r_ap ≤ Y` (ci-dessous) | deux planètes, coplanaires, hors résonance ; `Y` : `μ` de 10⁻⁴ à 10⁻², inclinaison mutuelle ≤ 40° |
| S-4 | Lune prograde | `a > 0,4031 (1 − 1,1230 e_p − 0,1862 e_s) R_H` ([RF20] Table 1) | coplanaire, `e_p`, `e_s` ≤ 0,5 ; 10⁵ ans |
| S-5 | Lune rétrograde | `a > max(f_haut, f_bas) R_H` ; `f_haut = 0,9309 (1 − 1,0764 e_p − 0,9812 e_s + 0,9446 e_p e_s)` ([D06] via Cuntz et al. 2013), `f_bas = 0,6684 (1 − 1,236 e_p)` ([Q21] éq. 9) | coplanaire, `e_p ≤ 0,8` ; [Q21] : lune circulaire, rapport de masses 10⁻³ |
| S-6 | Planète autour d'une étoile d'une paire | `a > a_b (0,464 − 0,380 μ − 0,631 e + 0,586 μe + 0,150 e² − 0,198 μe²)` ([HW99] éq. 1) | `0,1 ≤ μ ≤ 0,9`, `e ≤ 0,8`, planète circulaire et prograde ; 4 %, au pire 11 % ; hors prograde : ci-dessous |
| S-7 | Planète autour des deux étoiles | `a < a_b (1,60 + 5,10 e − 2,22 e² + 4,12 μ − 4,27 eμ − 5,09 μ² + 4,61 e²μ²)` ([HW99] éq. 3) | `0,1 ≤ μ ≤ 0,9`, `e ≤ 0,7`, planète circulaire et prograde ; 3 %, au pire 6 % ; hors prograde : ci-dessous |

**Inclinaison mutuelle `i`** : angle entre les moments cinétiques des deux orbites comparées (S-3 : les deux planètes ; S-4, S-5 : lune et planète ; S-6, S-7 : planète et paire). Trois zones :

| Zone | Limites | Pourquoi |
|---|---|---|
| Prograde | `cos i > √(3/5)`, soit `i < 39,2°` | Seuil de Kozai-Lidov ([GR17] § 3.1) ; [P15] et [Q20] trouvent la limite coplanaire inchangée jusqu'à 40° |
| Kozai | entre les deux | L'excentricité monte jusqu'à `√(1 − 5/3 cos² i)` ([GR17] éq. 6) : une orbite serrée peut finir au contact, ou survivre |
| Rétrograde | `cos i ≤ −√(3/4)`, soit `i ≥ 150°` | Kozai-Lidov s'arrête à 140,8°, mais la limite reste abaissée jusque vers 150° ([GR17] § 2, [BP24] § 10) |

| # | Prograde | Kozai | Rétrograde |
|---|---|---|---|
| S-1, S-2 | formule à deux corps : aucune dépendance en `i` | idem | idem |
| S-3 | tableau | **non évaluée**, critère atteint ou non | critère atteint : **non évaluée** ; sinon rien |
| S-4, S-5 | S-4 du tableau | `a > f_bas R_H` : S-4 si `i < 90°`, S-5 sinon ; en deçà : **non évaluée** | S-5 du tableau ; sinon `a(1 + e_s) > f_bas R_H` : **non évaluée** ; sinon rien |
| S-6 | tableau | `a > L_r` : S-6 ; en deçà : **non évaluée** | `a > 1,5 L_r` : S-6 ; sinon `a(1 + e_p) > L_r` : **non évaluée** ; sinon rien |
| S-7 | tableau | `a < 0,9 L_i` : S-7 ; `a < 1,1 L_e` : **non évaluée** ; sinon rien | comme Kozai |

- **S-3** : [P15] n'est fiable que jusqu'à 40° et n'a simulé que `i ≤ 80°`. Les paires rétrogrades sont plus stables que les progrades ([BP24] : 1 M_J face à une particule, limite à 1,1 en rapport de demi-grands axes
  contre 1,3) : la limite prograde, non atteinte, suffit donc à ne rien dire ; atteinte, elle ne prouve rien. Aucune formule publiée et lue ne couvre deux planètes massives rétrogrades.
- **S-5** : [Q21] montre que [D06], une seule phase de départ, est la limite **haute** (au-delà, tout s'échappe) et `f_bas` la limite **basse** (en deçà, les 20 phases survivent). Entre les deux, l'issue dépend de la phase.
  `f_haut` décroît trop vite avec `e_s` (à `e_s` = 0,8 et 0,25 `R_H`, 8 phases sur 8 survivent alors que `f_haut` = 0,20) : d'où le `max`.
- **S-6 rétrograde**, `L_r = a_b (0,617 − 0,457 μ − 0,787 e + 0,586 μe + 0,163 e² − 0,128 μe²)` ([Q20] Table 4, 180° ; `0,01 ≤ μ ≤ 0,99`, `e ≤ 0,8`, planète circulaire ; toutes les phases survivent 5 × 10⁵ ans).
  Au-delà, une partie des phases survit encore : le facteur **1,5 est une convention**, contrôlée par intégration et cohérente avec [MG12] (paire circulaire, `μ` > 0,15 : instable à partir de 0,6 `a_b`, contre 1,5 × 0,3885 = 0,583 à `μ` = 0,5).
- **Kozai, S-4 à S-6** : la limite rétrograde est la plus grande de toutes les inclinaisons ([GR17] éq. 3 croissante, éq. 7 ne fait que la réduire ; [Q20] Table 4) : la dépasser suffit pour avertir. En deçà, [GR17] donne une limite en `i`,
  mais ne compte pas la chute sur la planète, et sa Table 1 et son éq. 16 ne s'accordent pas sur un facteur `3^{1/3}` : non reprise.
- **S-7 hors prograde** ([G24] éq. 10 à 12, `e_p ≤ 0,8`, `e ≤ 0,9`, `0,01 ≤ μ ≤ 0,5`, 10⁶ périodes de la planète) : `L = a_b 10^{B·X}`, avec `ℓ = log₁₀ μ`, `i` en radians, `e` de la paire, `p = e_p` de la planète. En deçà de `L_i` aucune phase ne survit, au-delà de `L_e` toutes.
  - `L_i` : `0,20729 − 0,32875 ℓ + 0,10339 i + 0,58433 e + 0,36623 p − 0,25569 ℓ² − 0,06425 i² − 0,38387 e² + 1,01951 p² + 0,26910 ℓe + 0,38912 ℓp − 0,19863 ie − 0,25361 ℓe² − 0,30333 ℓp² + 0,09080 i²e − 0,05955 ℓ³`
  - `L_e` : `0,23612 − 0,29377 ℓ + 0,22710 i + 1,06753 e + 0,62109 p − 0,21512 ℓ² − 0,06648 i² − 1,52936 e² − 0,4748 p² − 0,31329 ie − 0,00869 ip + 0,11846 i²e − 0,03932 ℓ³ − 0,00933 i³ + 0,87506 e³ + 1,25895 p³`
  - Marge de 10 % : la majorité des écarts de l'ajustement est dans ± 10 % ([G24] § 3). L'excentricité de la planète est dans la formule : pas de règle des apsides ici. En prograde coplanaire circulaire cet ajustement est trop bas (2,02 `a_b`
    contre 2,39 pour [HW99] ; à 1,9 `a_b` tout s'échappe) : [HW99] reste la règle sous 39,2°.
- Conséquence connue : les lunes d'Uranus tournent à ~98° de son orbite. Modifier Uranus, ou lui créer une lune équatoriale, donne « non évaluée ». L'aplatissement peut y bloquer Kozai-Lidov, mais aucun critère retenu ici ne le juge.

**Autour de quoi tourne un corps** (**convention**, lue à `t_e` ; aucune source ne la fixe). « Compagnon » : corps dont la masse vaut au moins 0,1 de la somme avec son hôte.

1. Centre saisi : c'est lui. Une paire dont le plus léger fait moins de 0,1 du total est remplacée par son corps le plus lourd. Une paire n'a pas d'ordre.
2. Sinon, on traite les corps du plus lourd au plus léger, et on compare tous les centres possibles du corps `i`, corps seuls **et** paires, par leur sphère de Hill `R` :
   - **Corps seul** `C` : plus lourd que `i`, `i` lié à `C` (énergie à deux corps < 0), `|r_i − r_C| < R(C)`.
   - **Paire** `{h, c}` (`c` compagnon dont l'hôte est le corps seul `h`, `c` lié à `h`) : `i` fait moins de 0,1 du total des trois, il est lié au barycentre `P` avec `μ_P = μ_h + μ_c`, il est plus loin de `h` et de `c` qu'ils ne le sont l'un de l'autre,
     et `|r_i − r_P| < R(P)`. Plusieurs paires admises de même `h` : garder la plus écartée.
   - Une paire admise remplace ses membres : `h` et `c` ne sont plus candidats.
   - Le centre retenu est le candidat de plus petit `R` ; à `R` égaux (deux infinis), celui de plus grande attraction `μ/d²`, `d` étant la distance de `i` au corps ou au barycentre. Aucun candidat : lié à rien.
3. **`R(X)`**, `X` étant un corps ou une paire, `H` l'hôte du corps `X`, ou de `h` pour une paire (`H` peut être une paire : barycentre et somme des `μ`) :
   - `H` existe : `R = |r_X − r_H| (μ_X/(3 μ_H))^{1/3}`, distance à `t_e`.
   - `H` n'existe pas et `X` (ou `h`) est le plus lourd : `R` infini.
   - `H` n'existe pas, mais il y a plus lourd (planète ou étoile déliée) : même formule, `H` étant alors le corps plus lourd qui attire le plus `X` (`μ/d²`). Si `i` est au-delà, `R` infini, et non refus : une étoile déliée peut garder ses planètes lointaines.
4. Un astre non modifié garde son hôte d'avant quand on pose un astre près de lui : pour lui, ni l'astre posé, ni une paire dont il est le compagnon, ne sont candidats. Le rapport de système n'a pas d'astre « posé » : cette règle n'y joue pas.

Pourquoi (corrigé le 2026-12-28) : l'énergie d'une lune face à une paire compte sa vitesse autour de sa planète. Elle est donc liée ou non à la paire **par hasard**, selon sa phase. L'ancienne règle regardait la paire d'abord, sans sphère de Hill.
La sphère de Hill de la planète tranche maintenant, y compris si la planète est elle-même déliée (supernova, étoile allégée).

Conséquence admise : une lune déjà hors de la sphère de Hill et sans centre saisi compte comme planète, et S-3 la signale au lieu de S-4 ou S-5. Une erreur d'hôte
ne rend pas S-6 et S-7 muets : elle donne une orbite très allongée, prise par la règle des apsides ci-dessous.

**Limite connue, non corrigée** : entre deux étoiles de masses proches, la sphère de Hill du compagnon déborde du côté de l'autre étoile. Deux étoiles de 1 M☉ à 5 au : `R` = 3,467 au, donc un corps situé entre elles, à plus de 1,533 au de la plus lourde
et lié aux deux, est donné au compagnon alors que l'autre étoile est plus proche (jusqu'à 2,5 au).

**Cas de la règle** (`TOL-87` (b), `tools/physics-lab/e22_hosts.py`). `GM` = 1,3271244 × 10²⁰ par M☉ sauf le Soleil des données ; aucun centre saisi, aucun astre modifié.

*J1, système réel.* États de `data/` au 2026-01-01 00:00:00 TDB, plus une étoile de 1 M☉ à 5 au du Soleil, circulaire, `ecliptic_j2000`, angles à 0. Io : `d` = 4,222556 × 10⁸ m, `R` de Jupiter = 5,2461 × 10¹⁰ m ;
énergie face à la paire −2,627098 × 10⁸ m²/s², liée par hasard.

| Corps | Hôte avant la correction | Hôte attendu | `a` (m) | `e` |
|---|---|---|---|---|
| Io | paire (3,377 au ; 0,98504) | Jupiter | 4,220290 × 10⁸ | 0,003988 |
| Europe | paire | Jupiter | 6,713099 × 10⁸ | 0,009286 |
| Ganymède | paire | Jupiter | 1,070854 × 10⁹ | 0,002186 |
| Callisto | Jupiter | Jupiter | 1,882640 × 10⁹ | 0,007347 |
| Ariel | paire | Uranus | 1,909407 × 10⁸ | 0,000611 |
| Umbriel | paire | Uranus | 2,660060 × 10⁸ | 0,004152 |
| Titania | paire | Uranus | 4,362675 × 10⁸ | 0,002459 |
| Obéron | paire | Uranus | 5,836074 × 10⁸ | 0,002100 |
| Miranda | paire | Uranus | 1,298792 × 10⁸ | 0,001331 |
| Triton | paire | Neptune | 3,547664 × 10⁸ | 0,000139 |
| Charon | paire | Pluton | 1,959576 × 10⁷ | 0,000160 |
| Lune, Titan | Terre, Saturne | Terre, Saturne | inchangés | inchangés |
| Jupiter, Uranus, Neptune, Pluton | paire | paire | inchangés | inchangés |
| Saturne | Soleil | Soleil | 1,427733 × 10¹² | 0,055401 |
| Cérès | étoile créée | étoile créée | 2,450463 × 10¹¹ | 0,807351 |

- **Saturne, « Soleil » : conforme.** Elle est à 9,519 au du Soleil mais à 4,531 au de l'étoile, moins que l'écart de la paire (5 au) : elle n'entoure pas encore la paire. Elle est aussi hors de la sphère de Hill de l'étoile (3,467 au).
  Orbite sans valeur prédictive : l'étoile l'attire alors 4,4 fois plus que le Soleil.
- **Cérès, « étoile créée » : conforme.** Elle est à 2,803 au de l'étoile et à 2,887 au du Soleil, liée aux deux, dans la sphère de Hill de l'étoile.

*J2 à J5, cas fabriqués.* `z = v_z = 0`, mètres et m/s. J2 et J3 : étoiles A et B de 1 M☉ en (∓2,5 au, 0), `v_y` = ∓9 418,7465588 ; planète `P`, `GM` = 1,2668653 × 10¹⁷, en (15 au, 0), `v_y` = 10 878,4269142 ; `R(P)` = 1,215922393 × 10¹¹ m ;
lune, `GM` = 5,96 × 10¹², du côté de la paire, circulaire autour de `P` et de même sens.

| Cas | Configuration | Hôte avant | Hôte attendu |
|---|---|---|---|
| J2 | Lune à 0,5 `R(P)` : `x` = 2,183171941 × 10¹², `v_y` = 9 434,8580530 | paire | `P` : `a` = 6,079611963 × 10¹⁰ m, `e` = 0 |
| J3 | Lune **hors** de la sphère, à 1,5 `R(P)` : `x` = 2,061579702 × 10¹², `v_y` = 10 044,9820436 ; encore liée à `P` à deux corps (−3,473152 × 10⁵ m²/s²) | paire | paire : `a` = 1,694977414 × 10¹² m, `e` = 0,216287 |
| J4 | Planète déliée : étoile de 0,48 M☉ à l'origine ; planète, `GM` = 3,986 × 10¹⁴, en (1 au, 0), `v_y` = 29 784,6918297 ; lune, `GM` = 4,9 × 10¹², en (1 au − 3,844 × 10⁸, 0), `v_y` = 28 760,1490901 | étoile | planète : `a` = 3,844 × 10⁸ m, `e` = 0 |
| J5 | Étoile C de 4 M☉ à l'origine ; A et B, 1 M☉ chacune, en (49,9 au, 0) et (50,1 au, 0), `v_y` = -36 776,0129 et 57 411,4527 ; planète, `GM` = 3,986 × 10¹⁴, en (10 au, 0), `v_y` = 18 837,5002. A et B, prises seules, ne sont pas liées à C | A et B | C : `a` = 10 au, `e` = 0 |

Mêmes contrôles sur J1 avec une étoile de 0,2, 1 et 5 M☉ à 0,3, 1, 3, 5, 8, 15, 20, 40, 60 et 100 au : 0 à 11 lunes mal placées avant, aucune après. Étoile de 2 M☉ à 5 au réduite à 1,4 M☉ (supernova sans impulsion) : 9 avant, aucune après.

**Effet sur S-1 à S-7.** Les valeurs du jeu de cas A à I ne changent pas (centres saisis, ou règle 4). Un avertissement ne change que dans deux situations.

- *Une paire d'étoiles est déjà en place* (posée par une saisie d'avant), et l'on crée ou modifie un astre. Pour une lune qui était attribuée à la paire :
  S-7 (ou « non évaluée ») disparaît, ainsi que S-2 autour de la paire ; S-1 et S-2 face à sa planète, S-4 et S-5 sont évaluées face à chaque étoile, et apparaissent si leur critère est atteint (« non évaluée » si la planète n'est pas liée à deux corps à l'une des étoiles : c'est le cas de Jupiter dans J1) ; S-3 est évaluée avec les autres lunes de sa planète, et ne l'est plus avec les planètes qui entourent la paire. S-6 ne change pas pour une lune.
  Même effet, plus rare, pour une planète de l'étoile la plus lourde d'un système triple (J5) : S-7 et « non évaluée » disparaissent ; S-6 n'est évaluée que si l'une des deux autres étoiles a la première pour hôte.
- *Une planète déliée par la modification de son étoile* (J4) : ses lunes restent les siennes ; S-3 face aux planètes de l'étoile disparaît, « non évaluée » vient à la place si la lune, sa planète ou l'étoile est modifiée.
- La première étoile posée près du Soleil ne change aucun avertissement pour les astres existants : règle 4. L'estimation du débit et « est une lune » suivent le même hôte et deviennent justes dans les mêmes situations.

- **S-3** ([BG06] éq. 2), 1 = intérieure, `μ_k = m_k/M` (`M` = masse totale des trois corps), `α = μ₁ + μ₂`, `γ_k = √(1 − e_k²)`, `δ = √(a₂/a₁)` :
  `p/a = α⁻³ (μ₁ + μ₂/δ²)(μ₁γ₁ + μ₂γ₂δ)²` ; `crit = 1 + 3^{4/3} μ₁μ₂/α^{4/3}`. Pour des orbites circulaires et de petites masses, on retrouve la règle connue
  `a₂/a₁ > 1 + 2,40 (μ₁ + μ₂)^{1/3}` ; pour deux Jupiter elle donne 1,298 et la formule complète 1,346 : **coder la formule complète**.
  `p/a > crit` prouve l'absence de rencontre proche, mais `p/a ≤ crit` ne prouve **rien** : [P15] § 5.1 trouve stables une bonne part de ces systèmes. Quand `μ₁ ≪ μ₂`,
  `p/a → 1 − e₂²` : tout petit corps serait signalé avec une planète lourde un peu excentrique, même loin d'elle (Mars–Jupiter, ou 1 M⊕ à 2,5 au). D'où la seconde
  condition, [P15] : `r_ap = a₂(1 − e₂)/(a₁(1 + e₁))`, `Y = 2,4 max(μ₁, μ₂)^{1/3} (a₂/a₁)^{1/2} + 1,15` ; `r_ap > Y` : pas d'avertissement. Sous `μ` = 10⁻⁴, `Y` est
  prudent (0,01 M⊕ à 0,85 au est encore signalé avec la Terre) ; autour d'une planète, il est employé par analogie.
- `R_H = a_p (μ_p/(3 μ_étoile))^{1/3}`, `a_p` et `e_p` de l'orbite de la planète. `e`, `a_b` : orbite relative des deux étoiles.
- **S-2 autour d'une paire** : même formule, `μ_P = μ₁ + μ₂`, orbite autour du barycentre. S-1 n'y est pas nécessaire : au-delà de la limite de S-7 (≥ 1,96 `a_b`), toucher une étoile
  supposerait que les deux étoiles se touchent déjà.
- **Éléments de S-7** : toujours ceux de l'orbite autour du **barycentre de la paire**, avec `μ₁ + μ₂`, même si la planète tournait jusque-là autour d'une seule étoile. Planète non
  liée à la paire : S-7.
- **Règle des apsides** ([HW99] ne porte que sur des planètes circulaires) : S-6 non atteint mais `a(1 + e_p)` au-delà de sa limite, ou S-7 non atteint mais `a(1 − e_p)` en deçà : « stabilité non évaluée ».
- **S-6 et S-7** : `μ = m_autre/(m₁ + m₂)`, `m_autre` = l'étoile que la planète n'entoure pas (S-6) ; S-7 est à évaluer avec la plus petite masse. Créer une
  étoile examine aussi **toutes les planètes existantes** : c'est le cas « étoile trop près de la Terre ».
- Compagnon hors de `0,1 ≤ μ ≤ 0,9` : `μ < 0,1` → S-3 ; `μ > 0,9` → S-4 ou S-5, l'étoile hôte tenant le rôle de la planète. Excentricité hors domaine :
  « stabilité non évaluée ».
- **Étoile posée à l'intérieur d'une orbite existante** : S-7, pas S-6. La planète garde sa vitesse alors que la masse centrale et le barycentre changent d'un coup ; avec 1 M☉ en
  orbite circulaire autour du Soleil à 0,05, 0,2, 0,35 ou 0,8 au, 8 phases chacune, la Terre est éjectée ou absorbée dans les 32 cas, en moins de 100 ans.

**« Stabilité non évaluée »** (TX-08), jamais un silence, si l'astre ou l'un des corps cités est créé ou modifié, et si aucun critère n'est déjà atteint pour lui :

| Cas | Raison |
|---|---|
| Excentricité de la paire hors du domaine de S-6 ou S-7 ; règle des apsides | Hors de [HW99] ou de [Q20] |
| Inclinaison mutuelle dans la zone de Kozai sans dépassement de la limite rétrograde ; S-3 : aussi un critère atteint en rétrograde | Aucune limite publiée applicable |
| Bande entre limite basse et limite haute (S-5, S-6 rétrogrades ; S-7 hors prograde) | L'issue dépend de la phase de départ |
| `e_p > 0,8` : planète d'une lune non prograde ([Q21]), planète autour d'une paire hors prograde ([G24]) | Hors domaine |
| Compagnon dont l'hôte est une paire, a un autre compagnon, ou tourne lui-même autour d'un autre corps | Système triple : aucun critère retenu ici |
| Corps autour d'une paire qui a un troisième compagnon, ou qui tourne elle-même autour d'un autre corps | Idem |
| Corps lié à rien, sauf la racine ; y compris un corps **non modifié** délié par la modification d'un corps plus lourd | Pas d'orbite à juger |

Pour S-3, les deux planètes sont symétriques : « non évaluée » porte sur celles qui sont créées ou modifiées, sur les deux si seul leur centre l'est.

Deux corps seuls, même de masses proches : rien à juger au-delà de S-1 et S-2.

**Ce qu'aucun critère ne garantit** : trois planètes ou plus peuvent être instables alors que chaque paire passe S-3 ; S-3 interdit les
rencontres proches, pas l'éjection de la planète extérieure ; résonances et durées au-delà des simulations publiées
ne sont pas couvertes. **Fausses alertes** connues : corps co-orbitaux (troyens) et orbites croisées protégées par une résonance (type Neptune–Pluton).

**Jeu de cas** (`TOL-87`). Étoile de 1 M☉ sauf mention, coplanaire. Colonne « Intégré » : `pandora-sim` (build `56056d4`), Newton pur, durée indiquée.

| Cas | Configuration | Critère | Attendu | Intégré |
|---|---|---|---|---|
| A1 | 0,815 M⊕ à 0,7233 au ; 1 M⊕ à 1 au | S-3 : 1,019706 > 1,000332 | rien | 10⁴ ans, a stable à 0,01 % |
| A6 | 1 M⊕ à 1 au ; 1 M⊕ à 1,1 au | 1,001704 > 1,000357 | rien | 10⁴ ans, a stable à 0,05 % |
| A2 | Jupiter à 5,2 et 9,6 au, e = 0,05 | 1,069475 > 1,016626 | rien | 10⁴ ans, a stable à 0,8 % |
| A3 | Jupiter à 5,2 et 5,8 au, circulaires | 1,002238 < 1,016626 | S-3 | a de 5,2 à 16 au |
| A7 | 1 M⊕ à 2,5 au, circulaire ; Jupiter à 5,2 au, e = 0,05 | 0,998960 < 1,000131, mais `r_ap` 1,976 > 1,491 | rien | 10⁴ ans, a stable à 0,3 % |
| A8 | 0,1 M⊕ à 1,5 au, e = 0,09 ; Jupiter à 5,2 au, e = 0,05 | 0,997982 < 1,000013, mais 3,021 > 1,590 | rien | 10⁴ ans, a stable à 0,01 % |
| A4 | 10 M⊕ à 1 et 1,05 au | 1,000446 < 1,001659 | S-3 | a de 0,88 à 1,17 au |
| A5 | Jupiter à 1 au ; Jupiter à 1,3 au, e = 0,4 | 0,924860 < 1,016626 | S-3 | a de 0,82 à 3,6 au |
| B1, B2 | Lune à 0,257 puis 0,35 `R_H` de la Terre | S-4 : 0,4031 | rien | 2 000 ans, liée |
| B3 | Lune à 0,55 `R_H` | 0,4031 | S-4 | libérée en 1 an |
| B7 | Lune à 0,15 `R_H`, `e_p` = 0,5 | 0,1768 | rien | 2 000 ans, liée |
| B4 | Lune à 0,25 `R_H`, `e_p` = 0,5 | 0,1768 | S-4 | libérée en 2 ans |
| B5 | Lune rétrograde à 0,6 `R_H` | S-5 : 0,9309 | rien | 2 000 ans, liée |
| B6 | Lune rétrograde à 1,1 `R_H` | 0,9309 | S-5 | libérée en 2 ans |
| C1 | Étoile de 1 M☉ à 20 au, e = 0,5 ; planète à 1 au | S-6 : 2,355 au | rien | 10⁴ ans, stable |
| C2 | Même paire ; planète à 4 au | 2,355 au | S-6 | éjectée en 125 ans |
| C3 | Étoile de 1 M☉ à 10 au, circulaire ; planète à 1 au | 2,740 au | rien | 10⁴ ans, stable |
| C4 | Même paire ; planète à 5,2 au | 2,740 au | S-6 | éjectée en 10 ans |
| C5 | Étoile de 0,3 M☉ à 40 au, e = 0,2 ; planète à 5,2 au | 11,253 au | rien | 10⁴ ans, stable |
| D1 | Paire 1 + 1 M☉ à 0,2 au ; planète à 1 au | S-7 : 0,4775 au | rien | 2 000 ans, stable |
| D2 | Même paire ; planète à 0,36 au | 0,4775 au | S-7 | éjectée en 3 ans |
| D3 | Paire 1 + 1 M☉ à 1 au, e = 0,5 ; planète à 5 au | 3,603 au | rien | 10⁴ ans, stable |
| D4 | Même paire ; planète à 2,5 au | 3,603 au | S-7 | éjectée en 40 ans |
| E1 | 1 M⊕ circulaire à 1 au, non modifiée ; étoile de 1 M☉ posée à 0,2 au, circulaire, à 180° de la planète | non liée à la paire | S-7 | éjectée en 9 ans |
| E2 | Même cas, étoile à 90° | autour de la paire : a = 4,165 au, `a(1 − e)` = 0,35 < 0,4775 au | non évaluée | éjectée en 31 ans |

**Orbites rétrogrades et inclinées** (`TOL-87`, ajoutées le 2026-12-23). `i` : inclinaison de l'orbite jugée sur l'autre. « Avant » : verdict sans la règle d'inclinaison. « Intégré » : 8 phases de départ, trois corps newtoniens, Dormand-Prince 5(4)
(`tools/physics-lab/e21_retrograde_stability.py`), à l'échelle d'une paire à 1 au pour G et H.

| Cas | Configuration | Seuils | Attendu | Avant | Intégré |
|---|---|---|---|---|---|
| F1 | Lune à 0,75 `R_H`, 180° | 0,6684 et 0,9309 | non évaluée | rien | 6/8 survivent 100 ans |
| F2 | Lune à 0,25 `R_H`, `e_s` = 0,8, 180° | 0,6684 et 0,2002 | rien | S-5 | 8/8, 100 ans |
| F3 | Lune à 0,3 `R_H`, 60° | 0,6684 | non évaluée | rien | 8/8, 100 ans, e jusqu'à 0,75 |
| F4 | Lune à 0,2 `R_H`, 90° | 0,6684 | non évaluée | rien | 0/8 : contact en 9 à 11 ans |
| F5 | Lune à 0,72 `R_H`, 60° | 0,6684 | S-4 | S-4 | 0/8, 2 ans |
| F6 | Lune à 0,72 `R_H`, 120° | 0,6684 | S-5 | rien | 0/8, 2 ans |
| G1 | 1 + 1 M☉ à 20 au, circulaire ; planète à 6,6 au, 180° | 7,770 et 11,655 au | rien | S-6 | 8/8, 1 000 périodes de la paire |
| G2 | Même paire ; 9 au, 180° | idem | non évaluée | S-6 | 8/8 à 0,45 `a_b`, mais 6/8 à 0,42 et 4/8 à 0,50 ; 3 000 périodes |
| G3 | Même paire ; 13 au, 180° | idem | S-6 | S-6 | 0/8 |
| G4 | Même paire ; 2 au, 90° | 7,770 au | non évaluée | rien | 0/8 : contact |
| G5 | Même paire ; 8,4 au, 90° | 7,770 au | S-6 | S-6 | 0/8 |
| G6 | 1 + 1 M☉ à 20 au, e = 0,5 ; 2,8 au, 180° | 3,325 et 4,9875 au | rien | S-6 | 8/8, 1 000 périodes |
| H1 | 1 + 1 M☉ à 1 au, circulaire ; planète à 1,45 au, 180° | 0,9 × 0,94492 et 1,1 × 1,18623 au | rien | S-7 | 8/8, 10 000 périodes de la paire |
| H2 | Même paire ; 1,2 au, 180° | idem | non évaluée | S-7 | 6/8, 1 400 périodes |
| H3 | 1 + 1 M☉ à 1 au, e = 0,5 ; 1,7 au, 180° | 0,9 × 1,93307 et 1,1 × 2,67570 au | S-7 | S-7 | 0/8 |
| H4 | Même paire ; 3 au, 180° | idem | rien | S-7 | 8/8, 10 000 périodes de la paire |
| H5 | Paire circulaire ; 2,3 au, 90° | 0,9 × 1,94349 et 1,1 × 2,90179 au | non évaluée | S-7 | 8/8, 1 400 périodes |
| H6 | Paire circulaire ; 1,5 au, 90° | idem | S-7 | S-7 | 0/8 |
| I1 | Jupiter à 5,2 et 5,8 au, 180° (A3 retourné) | S-3 atteint | non évaluée | S-3 | 8/8, 5 000 ans, a stable à 1 % |
| I2 | Jupiter à 5,2 et 10,4 au, 90° | S-3 non atteint | non évaluée | rien | 8/8, 5 000 ans, trop court pour juger |
| I3 | Jupiter à 5,2 et 10,4 au, 180° | S-3 non atteint | rien | rien | non intégré (plus écarté que 5,2 et 6,5 au, 8/8) |

Limites publiées reproduites : S-5, 8/8 à 0,65 `R_H`, 6/8 à 0,75, 2/8 à 0,92, 0/8 à 1,0. Coefficient 1,5 de S-6 : à 1,2 `L_r`, 2 à 4 phases sur 8 survivent ; à 1,55 `L_r`, 0/8 pour `μ` = 0,1, 0,3 et 0,5 (e = 0,7), 1/8 et 4/8 pour `μ` = 0,9 (e = 0,4 et 0).
Étoile posée à l'intérieur de l'orbite de la Terre, plans inclinés de 60° à 180° (4 distances, 8 phases) : aucun verdict « rien » sur une orbite perdue ; « S-7 » faux dans 4 cas sur 128 en 300 ans. Fausse alerte résiduelle connue : planète à 145°, `μ` = 0,1, 1,08 `L_r` (8/8 survivent 700 ans).

A7, A8, E1, E2 : trois corps, DOP853 (Python, 2026-12-23), tolérance 10⁻⁹ ; A7 et A8 avec les éléments de 1980 (Jupiter e = 0,0479, Mars e = 0,0934).
Planètes des séries C et D : 3 M⊕. Lunes de la série B : 1,23 × 10⁻⁴ M⊕. Le cas le plus proche d'un seuil (A4) en est à 4 % en rapport de demi-grands axes : la classification d'un cas plus proche n'est pas garantie.

## 7. Photométrie d'une étoile créée

**Règle (D160, amendement d'ADR-0031 point 3)** : `luminance V du disque = luminance solaire × ρ_V(T)`, avec les corrections bolométriques mesurées de [PM13] :

$$\rho_V(T) = \Big(\frac{T}{5772}\Big)^4\, 10^{\,0{,}4\,(BC_V(T) + 0{,}085)}, \qquad 2\,800 \le T \le 44\,900\ \text{K}$$

`BC_V` est interpolée linéairement en `log T` entre les 22 nœuds ci-dessous, tirés de la table en ligne ; 20 sont des lignes de la table, 2 800 K (entre les lignes 2 740 et 2 810 K) et 5 772 K (lignes 5 770 et 5 860 K) sont interpolés (écart ≤ 0,07 magnitude avec la table complète) :

| T (K) | 2800 | 3060 | 3210 | 3430 | 3560 | 3850 | 4100 | 4440 | 4830 | 5270 | 5772 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `BC_V` | −4,199 | −3,110 | −2,510 | −1,930 | −1,620 | −1,150 | −0,930 | −0,630 | −0,375 | −0,195 | −0,085 |

| T (K) | 6550 | 7220 | 8100 | 9700 | 12 300 | 15 700 | 20 600 | 26 000 | 31 400 | 37 100 | 44 900 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| `BC_V` | −0,020 | 0,010 | 0,000 | −0,210 | −0,730 | −1,340 | −2,030 | −2,580 | −2,990 | −3,410 | −4,010 |

- **Hors des nœuds** (T déverrouillée), avec `T_b` = 2 800 ou 44 900 K, le nœud le plus proche, `λ_V = 555,5 nm`, `c₂ = hc/k_B` :

$$\rho_V(T) = \rho_V(T_b)\ \frac{\exp(c_2/(\lambda_V T_b)) - 1}{\exp(c_2/(\lambda_V T)) - 1}$$

  Forme de corps noir raccordée au nœud : continue, croissante, toujours finie (un dépassement de l'exponentielle, sous ~37 K, donne 0). Valeur marquée « extrapolé », jamais
  bloquante. Erreur : de 1 710 à 2 740 K, contre les lignes de [PM13] non retenues comme nœuds, jusqu'à 0,92 magnitude (2,3 fois trop brillante, à 2 570 K) ; au-dessus de
  44 900 K, **NON VÉRIFIÉE** (la table s'arrête là). Aucune étoile verrouillée de 0,179 à 31 M☉ n'est concernée : T de 3 290 à 41 421 K.
- **Soleil** : 5 772 K est un nœud. À un nœud, prendre sa valeur sans interpoler : `ρ_V(5772) = 1` exactement en f64. Le Soleil non modifié, sans L ni T au magasin,
  garde de toute façon le chemin et l'éclat actuels.
- **Éclairement** à la distance d : `E = E☉(d) ρ_V(T) (R/R☉ᴺ)²`, somme sur les étoiles, chacune avec son cosinus d'incidence.
- **Couleur** : `stars::color`, inchangée (corps noir, sans bandes moléculaires) ; sa chromaticité est bornée à 25 000 K, atteints vers 10 M☉.
- Le flux total du § 3 ne dépend pas de cette règle.

| M (M☉) | T (K) | `ρ_V` | `E/E☉` à distance égale |
|---|---|---|---|
| 0,179 | 3290,66 | 1,382562 × 10⁻² | 4,223213 × 10⁻⁴ |
| 0,3 | 3518,16 | 3,065870 × 10⁻² | 2,042665 × 10⁻³ |
| 0,5 | 3785,00 | 6,310796 × 10⁻² | 1,134530 × 10⁻² |
| 1 | 5771,92 | 0,9999313 | 0,9839964 |
| 2 | 8373,55 | 4,622269 | 21,46257 |
| 5 | 16 167,03 | 18,08968 | 215,7888 |
| 31 | 41 421,14 | 90,15999 | 8 113,014 |

Contrôles hors des nœuds : `ρ_V(2000)` = 3,095715 × 10⁻⁵ ; `ρ_V(60 000)` = 142,4778.

Comparaison : un corps noir pur serait 2,4 fois trop brillant à 0,179 M☉, 1,8 fois à 0,3 M☉ et 1,2 fois à 5 M☉ ; raison du choix de D160.

**Conditions d'usage de la table** : la page n'indique aucune licence. Elle demande de citer Pecaut & Mamajek 2013. Droit de redistribution : aucune licence ni interdiction trouvée ; usage avec citation accepté par l'owner (D164).
Dispersion entre étoiles réelles de même température : non chiffrée.

Aussi ignoré : assombrissement du bord propre à l'étoile (celui du Soleil pour toutes, ADR-0031), bandes V et `ȳ` assimilées ([rendu-photometrie.md § 3](rendu-photometrie.md#3-point-zéro-photométrique)).

## 8. Système isolé : distance minimale

L'attraction négligée a deux effets. La **chute commune** déplace tout le système solaire ensemble : inobservable de l'intérieur. Seule la **marée** déforme les
orbites. **Ordres de grandeur d'ADR-0030 confirmés** pour 1 M☉ à 5 × 10⁴ au pendant 100 ans : chute 11 811 km ; marée libre à 30 au `½ (2 GM r/d³) t²` = 14,2 km.

Mesure directe (`pandora-sim`, 14 corps, 1PN, 100 ans, avec et sans l'étoile, 3 directions), déplacement héliocentrique maximal :

| Étoile | Terre | Jupiter | Uranus | Neptune | Pluton |
|---|---|---|---|---|---|
| 1 M☉ à 5 × 10⁴ au | < 0,01 km | 0,15 km | 2,5 km | 13,9 km | **24,8 km** |
| 7 M☉ à 5 × 10⁴ au | 0,02 km | 1,1 km | 17 km | 97 km | 174 km |
| 41 M☉ à 9 × 10⁴ au | 0,02 km | 1,1 km | 17 km | 97 km | 174 km |

L'effet suit `M/d³`. **Critère** : déformation ≤ 300 km en 100 ans sur le corps le plus sensible (Pluton), un dixième de `TOL-03`. D'où, avec `M` la masse totale du
système isolé en M☉ :

$$d_{min} = 5 \times 10^4\ \text{au} \times \max\big(1,\ (M/12)^{1/3}\big)$$

| M (M☉) | ≤ 12 | 20 | 31 | 50 | 70 |
|---|---|---|---|---|---|
| `d_min` (au) | 50 000 | 59 282 | 68 606 | 80 457 | 90 007 (borne d'ADR-0030) |

- `M` compte tous les corps de la région, y compris ajoutés ensuite. La région ne bouge pas : si un ajout fait dépasser `d_min`, avertir.
- Au-delà de 69,98 M☉, aucune place entre 5 et 9 × 10⁴ au : placer à 9 × 10⁴ au et avertir « attraction négligée supérieure au seuil » (D27, non bloquant).
- Entre deux systèmes isolés, même règle avec la plus grande des deux masses et leur distance mutuelle.
- Dans la région, l'étoile est le primaire (indice 0). Le terme 1PN du code dépend du GM du primaire : il peut rester actif, c'est recommandé.

## 9. Précision d'une orbite serrée loin de l'origine

Orbite de 0,05 au (période 4,08 j) d'une planète de 1 M⊕ autour de 1 M☉, `pandora-sim` (build `56056d4`), Newton, `ε = 10⁻⁹`, orientations et vitesses du
système tirées au hasard, contre la solution de Kepler. Pire écart de position relative :

| Origine de la région à | Cas | 1 an | 10 ans | 100 ans |
|---|---|---|---|---|
| 0 | 56 | 1,3 cm | 26 cm | — |
| 4,5 × 10¹² m (Neptune) | 8 | 2,4 m | 117 m | — |
| 10¹⁴ m | 8 | 96 m | 2,0 km | — |
| 10¹⁵ m | 88 | 1,2 km | 40 km | 400 km (8 cas) |
| 10¹⁵ m, orbite de 0,387 au | 24 | 16 m | 0,24 km | — |

Cause : l'arrondi des positions absolues (0,125 m à 10¹⁵ m) bruite la force ; l'écart croît comme la distance et à peu près comme `t^1,5`. À 10 ans il vaut 5,3 × 10⁻⁶ rad
de phase, 600 fois moins que l'avance du périastre négligée (§ 10). **Aucune réduction de la distance permise n'est nécessaire** (ADR-0030 point 9), si le lot 0
confirme `TOL-85` sur la scène du produit. Coût : 3 210 pas par an (3 694 à e = 0,3).

## 10. Ce qui est négligé, à dire à l'utilisateur

| Négligé | Ordre de grandeur | Où l'afficher |
|---|---|---|
| Relativité (1PN) autour d'une étoile créée dans la région solaire | Avance du périastre : 1,9° par siècle à 0,05 au de 1 M☉ ; 0,011° à 0,387 au ; 0,001° à 1 au | Panneau de l'étoile créée |
| Aplatissement (J2) d'un astre créé, donc sa gravité et sa forme | Lune à 10 rayons d'une planète de J2 terrestre : nœud ~1,2° par an | Panneau |
| Marées : migration, rotation synchrone, circularisation, chauffage | Non chiffré ; livrable E2.4 | Panneau |
| Rupture par marée | Avertissement seul (S-2) ; E2.2 | Formulaire |
| Évolution, vent, perte de masse, pression de lumière | E2.2 et suivants | Panneau de l'étoile |
| Atmosphère, anneaux, champ magnétique | Étape 4 | Panneau de la planète |
| Attraction entre systèmes isolés | § 8 | Mention d'ADR-0030 point 6 |
| Rotation : axe fixe, sans précession, ni changement après un impact | [orientation-corps.md § 7](orientation-corps.md#7-cas-tranchés) | Panneau |
| Perturbations dans l'aperçu | — | Mention de D155 |

Texte proposé : « Astre créé : sphère parfaite, sans marées, sans atmosphère, sans évolution. Relativité calculée autour du Soleil seulement. » (seconde phrase omise
dans un système isolé).

## 11. NON VÉRIFIÉ

| Élément | Ce qui manque | Conséquence |
|---|---|---|
| Domingos et al. 2006 | L'article ; formules lues dans deux articles qui les citent ; son domaine en `e_p` et `e_s` | S-5 seulement, borné par [Q21] |
| Rétrograde et forte inclinaison | Hamilton et Burns 1991, Innanen 1980, Hong et van Putten 2021, Veras et Armitage 2004 : non lus, connus par [GR17], [G24] et [BP24] ; aucune valeur n'en est tirée | Aucun seuil ne repose sur eux |
| Deux planètes massives rétrogrades ou très inclinées | Aucune formule trouvée | S-3 « non évaluée » |
| Gladman 1993 | L'article ; formule lue dans [BG06] | S-3 ; contrôlée par les cas A |
| Borne basse de [M24] | L'article n'en donne pas | Relation non utilisée |
| Rayon d'une planète mixte roche, glace et gaz | Aucune loi publiée à trois composants trouvée ; assemblage contrôlé sur 10 corps | ± 15 % |
| Rayon des planètes de moins de 17 M⊕ à plus de 20 % de gaz | Hors de [LF14] éq. 3 | Marqué « extrapolé » |
| Table [PM13] | Aucune licence sur la page ; `ρ_V` au-dessus de 44 900 K | 22 nœuds repris dans le code, avec citation ; valeur « extrapolé » |
| Aspect des surfaces générées | Seuils de 70, 170 et 900 K pour les glaces et les roches : aucune source, conventions d'aspect ; l'ordre des teintes des gazeuses suit les classes I à IV de [SU00] | Affichage |
| Rotation des étoiles selon leur masse | Pas de loi retenue | Affichage |
