# Préréglages des formulaires de création (E2.1, lot 3b ; visiteurs, E2.2a)

_Version : 2026-12-24. Propriétaire : `astrophysicist`. Exigence EF-60, décision D169, CA-203 à CA-207 ([spec 005](../specs/005-e2.1-createur.md)). Sources consultées le 2026-12-24.
Calculs : `tools/physics-lab/e21_example_presets.py` (lois de [creation-astres.md](creation-astres.md), balayage des classes, compte des mots)._

Un préréglage **remplit** le formulaire ; il ne reproduit pas l'astre. Le rayon et la température d'une étoile, le rayon d'une planète viennent des lois du créateur : ce
sont ceux d'un astre moyen de cette masse. La **phrase dépend des valeurs en vigueur, jamais du préréglage cliqué**. **Convention** : choix de Pandora, sans source.

## 1. Valeurs à remplir

Les colonnes en gras sont les valeurs exactes à écrire dans les champs.

### 1.1 Étoile (rayon, température et rotation verrouillés)

| Nom FR | Nom EN | **Masse (M☉)** | Loi : R (R☉) ; T (K) ; L (L☉) | Astre réel : R ; T ; L | Écart R ; T ; L |
|---|---|---|---|---|---|
| Naine rouge · Lalande 21185 | Red dwarf · Lalande 21185 | **0,39** | 0,328 ; 3 563 ; 0,0157 | 0,392 ± 0,004 ; 3 464 ± 15 ; 0,020 (c) | −16 % ; +3 % ; −21 % |
| Naine orange · Epsilon Eridani | Orange dwarf · Epsilon Eridani | **0,82** | 0,762 ; 4 952 ; 0,315 | 0,74 ± 0,01 ; 5 039 ± 126 ; 0,32 (c) | +3 % ; −2 % ; −1 % |
| Naine jaune · Soleil | Yellow dwarf · Sun | **1** | 0,992 ; 5 772 ; 0,984 | 1 ; 5 772 ; 1 (valeurs nominales) | −0,8 % ; 0 ; −1,6 % |
| Type A · Sirius A | Type A · Sirius A | **2,063** | 2,195 ; 8 579 ; 23,5 | 1,714 ± 0,009 ; 9 845 ± 64 ; 24,7 ± 0,7 | **+28 %** ; −13 % ; −5 % |
| Type B · Algol A | Type B · Algol A | **3,39** | 2,709 ; 12 417 ; 157 | 2,87 ± 0,04 ; 12 550 ± 120 ; 184 (c) | −6 % ; −1 % ; −15 % |
| Type O · 10 Lacertae | Type O · 10 Lacertae | **21,6** | 7,59 ; 35 749 ; 84 800 | 7,4 ± 0,5 ; 34 550 ± 300 ; 69 200 (c) | +3 % ; +3 % ; +23 % |

(c) : calculé ici par `L = R² (T/5772)⁴`, pas lu dans la source. Incertitude des masses : 0,011 ; 0,05 ; — ; 0,023 ; 0,06 ; 0,5 M☉.
Les six masses sont dans le domaine de la loi : aucune marque « extrapolé ».

- **Proxima du Centaure écartée.** Sa masse est sous 0,179 M☉ ; le formulaire afficherait « extrapolé » (TX-02) dès le premier clic, et le curseur (§ 4) ne l'atteindrait pas.
  Lalande 21185 est une naine rouge proche, de rayon mesuré par interférométrie.
- **Sirius A** : l'écart le plus grand. Il vaut la dispersion de la loi (0,042 dex sur T et 0,140 dex sur L donnent environ ± 29 % sur R, 1 σ) : la loi mêle des étoiles jeunes et
  évoluées. Gardée pour sa notoriété ; la puissance, qui fixe l'effet affiché, est juste à 5 %.
- **Algol A** a reçu de la matière de sa compagne ; sa masse et son rayon restent proches de la loi. Le préréglage crée une étoile seule.
- « Naine rouge, orange, jaune » : noms d'usage des types M, K et G. La couleur affichée est celle du corps noir ; une « naine jaune » apparaît presque blanche.

### 1.2 Planète (rayon verrouillé ; roche = reste)

| Nom FR | Nom EN | **Masse (M⊕)** | **Roche ; glace ; gaz (%)** | Loi : rayon (R⊕) ; gravité (Terre = 1) | Réel : rayon ; gravité | Écart |
|---|---|---|---|---|---|---|
| Planète tellurique · Mars | Terrestrial planet · Mars | **0,10745** | **100 ; 0 ; 0** | 0,499 ; 0,43 | 0,532 ; 0,38 | −6 % ; +14 % |
| Planète tellurique · Terre | Terrestrial planet · Earth | **1** | **100 ; 0 ; 0** | 1,000 ; 1,00 | 1,000 ; 1,00 | 0 ; 0 |
| Super-Terre · Kepler-10 b | Super-Earth · Kepler-10 b | **3,33** | **100 ; 0 ; 0** | 1,377 ; 1,76 | 1,47 (+0,03/−0,02) ; 1,54 | −6 % ; +14 % |
| Géante de glaces · Neptune | Ice giant · Neptune | **17,15** | **25 ; 65 ; 10** | 4,265 ; 0,94 | 3,865 ; 1,15 | +10 % ; −18 % |
| Géante gazeuse · Saturne | Gas giant · Saturn | **95,16** | **13,3 ; 13 ; 73,7** | 9,725 ; 1,01 | 9,140 ; 1,14 | +6 % ; −12 % |
| Géante gazeuse · Jupiter | Gas giant · Jupiter | **317,8** | **4 ; 4 ; 92** | 11,503 ; 2,40 | 10,973 ; 2,64 | +5 % ; −9 % |

Rayon réel : rayon moyen, divisé par 6 371 km. Toutes dans le domaine, sans marque. Écarts dans les ± 15 % annoncés pour le rayon.

- **Compositions : approximations, non mesurées** (celles de [creation-astres.md § 2.1](creation-astres.md#21-rayon)). Contrôles publiés : hydrogène et hélium de Neptune 9 à 24 % [HE11] ; éléments lourds de
  Jupiter environ 20 à 60 M⊕ [HS24] (préréglage : 25) ; de Saturne 5 à 50 M⊕ selon les modèles [FO23] (préréglage : 25). Le partage entre roche et glace n'est contraint par aucune de ces sources.
- Terre et Mars : 100 % roche veut dire « 2/3 silicates, 1/3 fer » ; le vrai noyau de Mars est différent, d'où une partie de l'écart.
- Kepler-10 b : masse ± 0,49 M⊕ ; des analyses plus récentes donnent 3,3 à 3,7 (extraits de recherche, articles **non lus**).
- Un préréglage ne touche ni l'orbite, ni l'albédo, ni la rotation : ils gardent leurs valeurs par défaut.

### 1.3 Astéroïde

| Nom FR | Nom EN | **Masse (kg)** | **Rayon (km)** | Masse volumique (kg/m³) | Source et incertitude |
|---|---|---|---|---|---|
| Géocroiseur · Bennu | Near-Earth asteroid · Bennu | **7,327 × 10¹⁰** | **0,24222** | 1 231 | [SBDB] : GM 4,8904 ± 0,0009 m³/s² ; diamètre 484,44 ± 0,30 m |
| Géocroiseur · Éros | Near-Earth asteroid · Eros | **6,687 × 10¹⁵** | **8,42** | 2 674 | [SBDB] : GM 4,463 ± 0,001 × 10⁵ m³/s² ; diamètre moyen 16,84 ± 0,06 km |
| Impacteur · Chicxulub | Impactor · Chicxulub | **6,766 × 10¹⁵** | **8,5** | 2 630 | [CO20] : **modèle**, pas une mesure : 17 km, 2 630 kg/m³, impact à 60° et 12 km/s (21 km à 30°) |
| Astéroïde · Vesta | Asteroid · Vesta | **2,5903 × 10²⁰** | **261,385** | 3 463 | [constantes.md](constantes.md), [SBDB] : diamètre 522,77 ± 0,1 km |
| Planète naine · Cérès | Dwarf planet · Ceres | **9,3836 × 10²⁰** | **469,7** | 2 162 | [constantes.md](constantes.md), [SBDB] : diamètre 939,4 ± 0,2 km |

- Bennu : [SBDB] donne 1 194 kg/m³ pour la vraie forme ; la sphère de même diamètre publié donne 1 231 (+3 %). Éros mesure 34,4 × 11,2 × 11,2 km : Pandora en fait une sphère.
- **Vesta et Cérès dépassent 10¹⁶ kg** : corps massifs, qui attirent les autres et ralentissent un peu le calcul. Les trois autres sont des masses-tests.

### 1.4 Météore

| Nom FR | Nom EN | **Masse (kg)** | **Rayon (m)** | Masse volumique (kg/m³) | Source et incertitude |
|---|---|---|---|---|---|
| Astéroïde métrique · 2008 TC3 | Metre-sized asteroid · 2008 TC3 | **83 000** | **2,05** | 2 300 | [JE09] : 4,1 ± 0,3 m ; 83 ± 25 t (densité 2,3 ± 0,2 supposée). Des analyses plus récentes donnent 40 à 50 t (extraits, **non lues**) |
| Bolide · Tcheliabinsk | Bolide · Chelyabinsk | **1,2 × 10⁷** | **9,5** | 3 341 | [BO13] : environ 19 m et 12 000 t ; [BR13] : 17 à 20 m, 500 ± 100 kt |
| Explosion aérienne · Toungouska | Airburst · Tunguska | **4,8 × 10⁸** | **32,5** | 3 338 | **Estimation** : 65 m, milieu de l'intervalle 50 à 80 m de [MO18], corps pierreux ; masse calculée avec la masse volumique de Tcheliabinsk |
| Météorite de fer · Canyon Diablo | Iron meteorite · Canyon Diablo | **5,14 × 10⁸** | **25** | 7 853 | [AP09] : objet de fer de 50 m au sol, cratère Barringer ; avant l'atmosphère 4 × 10⁸ à 1,2 × 10⁹ kg (46 à 66 m), d'où 7 850 kg/m³ |

- Contrôles : Tcheliabinsk à 19 km/s [BO13] donne 518 kt, publié 500 ± 100. Toungouska : 10 à 20 Mt [MO18] demandent 13 à 19 km/s, plausible.
- Un « météoroïde » mesure au plus 1 m environ [IMO] : 2008 TC3 (4 m) n'en est pas un. « Bolide » : météore plus brillant que la magnitude −4 [IMO].

### 1.5 Visiteur interstellaire (E2.2a, EF-39)

| Nom FR | Nom EN | **v∞ (km/s)** | **Provenance λ ; β (°)** | **q (au)** | **Côté θ (°)** | **Diamètre** | **Masse volumique (kg/m³)** | Masse déduite (kg) |
|---|---|---|---|---|---|---|---|---|
| Objet interstellaire · ʻOumuamua | Interstellar object · ʻOumuamua | **26,39** | **284,50 ; 56,83** | **0,2561** | **171,5** | **62,4 m** (modèle) | **1 000** (supposée) | 1,27 × 10⁸ |
| Comète interstellaire · Borisov | Interstellar comet · Borisov | **32,28** | **54,32 ; 42,88** | **2,0065** | **11,2** | **700 m** (supposé) | **500** (supposée) | 8,98 × 10¹⁰ |
| Comète interstellaire · 3I/ATLAS | Interstellar comet · 3I/ATLAS | **57,97** | **293,60 ; 2,34** | **1,3564** | **184,3** | **2,6 km** (estimé) | **500** (supposée) | 4,60 × 10¹² |

Entrées de [evenements-astres.md § 3.2](evenements-astres.md#32-visiteurs-inventés) ; `λ`, `β` : écliptique J2000. À droite du nom, afficher « supposé », « modèle » ou « estimé » comme ici.

- **Trajectoire** : calculée ici, pas recopiée. `v∞` et provenance : asymptote d'arrivée de l'état Horizons barycentrique du 1976-01-01 (JD TDB 2442778,5), masse du Soleil et des planètes géantes ; `q` : passage du
  § 3.1. `θ` est choisi pour redonner la vraie direction du périhélie, à 0,03° près. Contrôles publiés : 25 km/s pour 1I [JE17], 58 km/s pour 3I [SE25] ; aucun lu pour 2I.
- Sans `θ`, le visiteur passerait du mauvais côté du Soleil : le préréglage le remplit, le défaut de 0° ne vaut que pour une saisie libre.
- **Le préréglage ne reproduit pas l'astre** : autre date, donc autres planètes sur la route, et pas de force non gravitationnelle. Il ne remplit pas la date. Pour la vraie trajectoire : « Voir le passage ».
- **ʻOumuamua** : taille d'un modèle de courbe de lumière, disque de 115 × 111 × 19 m pour un albédo supposé de 0,1 [MA19], ramené à la sphère de même volume. Mesure directe : seulement une borne haute, 98 à 440 m
  selon l'hypothèse thermique [TR18]. Masse volumique : valeur nominale de [JE17].
- **Borisov** : le rayon est entre 0,2 et 0,5 km [JE20], bornes qui supposent un albédo de 0,04 et 500 kg/m³. Le préréglage prend le **milieu**, 0,35 km : **convention**.
- **3I/ATLAS** : rayon 1,3 ± 0,2 km, pour un albédo supposé de 0,04 ; 500 kg/m³ supposés [HU26].
- Aucune masse volumique n'a été mesurée. Les trois sont des masses-tests (moins de 10¹⁶ kg).
- **Phrase** (§ 3.3) : I-d pour ʻOumuamua ; I-1 pour les deux autres, dont la masse volumique est sous 1 000 kg/m³. Dessin : § 2, repères des petits corps.

## 2. Objet familier

Règle : comparer les **diamètres en vigueur**, dessinés à la même échelle, avec le rapport écrit.

| Type | Objet | Taille | Rapport dans le domaine |
|---|---|---|---|
| Étoile | Soleil / Sun | diamètre 1 391 400 km (`2 R☉ᴺ`) | 0,17 à 9,5 |
| Planète | Terre / Earth | diamètre 12 742 km (`2 × 6 371 km`) | 0,25 à 12,3 |

Astéroïde et météore : un seul jeu de repères, celui dont la taille est la plus proche en rapport. Seuils : moyenne géométrique de deux repères voisins.

| Diamètre D du corps | Repère FR / EN | Taille | Source |
|---|---|---|---|
| D < 35,5 m | Autobus / City bus | 12 m (longueur) | Fiche constructeur d'un autobus « 12 m », 12 000 mm : extrait de recherche, **page non lue** |
| 35,5 à 186 m | Terrain de football / Football pitch (soccer) | 105 m (longueur) | Milieu de la règle internationale, 100 à 110 m [FA] : **convention** |
| 186 m à 1,709 km | Tour Eiffel / Eiffel Tower | 330 m (hauteur) | Le Figaro, 2022-03-15 (titre lu) ; dossier de presse de l'exploitant : extrait seulement |
| 1,709 à 40,24 km | Mont Everest / Mount Everest | 8 849 m (altitude) | 8 848,86 m, annonce Chine-Népal du 2020-12-08 [EV20] |
| 40,24 à 797,4 km | Corse / Corsica | 183 km (nord-sud) | INSEE et préfecture de Corse : extraits de recherche, **pages non lues** |
| D ≥ 797,4 km | Lune / Moon | 3 474,8 km (diamètre) | [constantes.md](constantes.md) : rayon 1 737,4 ± 0,1 km |

De 1 m à 1 000 km le rapport reste entre 1/12 et 5,2. L'Everest est une **altitude** : écrire « altitude de l'Everest », pas « taille de la montagne ».

## 3. Phrases

`{ D }` : pour une étoile ou une planète, rapport des diamètres ; pour un petit corps, diamètre avec son unité (m, km). `{ C }` : température en °C (`T − 273,15`). `{ L }` : `L/L☉ᴺ`, luminosité en vigueur. `{ g }` : `m/r²` en unités terrestres
(gravité au rayon moyen, sans rotation). Deux chiffres significatifs, trois au plus pour les températures ; jamais de puissance de dix. Première ligne vraie de haut en bas. Bornes basses incluses, bornes hautes exclues, sauf mention.

### 3.1 Étoile

| ID | Condition | Français | English |
|---|---|---|---|
| **E-0** | Rayon ou température déverrouillés | Rayon ou température fixés par vous. À la place du Soleil, elle fournirait à la Terre { L } fois l'énergie actuelle. | Radius or temperature set by you. In place of the Sun, it would give Earth { L } times its current energy. |
| **E-1** | M < 0,075 | Trop légère pour entretenir la fusion de l'hydrogène : naine brune et non étoile. Valeurs extrapolées. | Too light to sustain hydrogen fusion: a brown dwarf, not a star. Extrapolated values. |
| **E-2** | M > 31 | Étoile plus massive que les étoiles mesurées par la loi : taille, température et puissance extrapolées. | Star more massive than those measured for the relation: size, temperature and power are extrapolated. |
| **E-M** | T < 3 890 K | Naine rouge, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Red dwarf, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-K** | 3 890 à 5 325 K | Naine orange, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Orange dwarf, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-G** | 5 325 à 5 960 K | Naine jaune, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Yellow dwarf, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-F** | 5 960 à 7 310 K | Type F, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Type F, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-A** | 7 310 à 10 050 K | Type A, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Type A, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-B** | 10 050 à 31 650 K | Type B, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Type B, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |
| **E-O** | T ≥ 31 650 K | Type O, diamètre : { D } fois celui du Soleil, { C } °C en surface. À la place du Soleil, la Terre recevrait { L } fois l'énergie actuelle. | Type O, diameter: { D } times the Sun's, { C } °C at surface. In the Sun's place, Earth would receive { L } times its current energy. |

- Seuils de température : milieu entre le dernier sous-type d'une classe et le premier de la suivante, table [PM13] (M0 V 3 850 et K9 V 3 930 K, … B0 V 31 400 et O9,5 V 31 900 K). Le milieu est une **convention**.
- Avec la loi, cela donne les masses : M jusqu'à 0,523 ; K jusqu'à 0,900 ; G jusqu'à 1,058 (sauf 1,044 à 1,050, déjà F : saut de la loi à 1,05) ; F jusqu'à 1,687 ; A jusqu'à 2,536 ; B jusqu'à 16,52 ; O au-delà.
  Tester **la température**, pas la masse.
- 0,075 M☉ : masse minimale de fusion de l'hydrogène [CH23]. Elle dépend de la composition et du modèle : la phrase ne vaut que pour une composition solaire. De 0,075 à 0,179 M☉, la phrase E-M reste valable et TX-02 s'affiche en plus.
- « Énergie » : énergie totale reçue par seconde, toutes longueurs d'onde, à la distance Terre-Soleil. Pas la lumière visible, ni la température de la Terre.

### 3.2 Planète

| ID | Condition (m en M⊕) | Français | English |
|---|---|---|---|
| **P-0** | Rayon déverrouillé | Taille fixée par vous : { D } fois le diamètre de la Terre, gravité { g } fois celle de la Terre. | Size set by you: { D } times Earth's diameter, gravity { g } times Earth's. |
| **P-2** | m > 4 131 | Plus de 13 fois la masse de Jupiter : limite d'usage entre planète et naine brune. Taille extrapolée. | More than 13 times Jupiter's mass: the conventional limit between planet and brown dwarf. Extrapolated size. |
| **P-1** | Hors du domaine du rayon ([creation-astres.md § 2.1](creation-astres.md#21-rayon)) | Taille extrapolée, hors des lois publiées : { D } fois le diamètre de la Terre, gravité { g } fois celle de la Terre. | Extrapolated size, outside published relations: { D } times Earth's diameter, gravity { g } times Earth's. |
| **P-GG** | Gaz ≥ 50 % | Géante gazeuse, sans surface solide : { D } fois le diamètre de la Terre, gravité { g } fois celle de la Terre. | Gas giant, no solid surface: { D } times Earth's diameter, gravity { g } times Earth's. |
| **P-GL** | Gaz de 1 à 50 %, m ≥ 10, glace ≥ la moitié du reste | Géante de glaces, sans surface solide : { D } fois le diamètre de la Terre, gravité { g } fois celle de la Terre. | Ice giant, no solid surface: { D } times Earth's diameter, gravity { g } times Earth's. |
| **P-EG** | Gaz de 1 à 50 %, autres cas | Planète à épaisse enveloppe d'hydrogène et d'hélium : { D } fois le diamètre de la Terre, gravité { g } fois celle de la Terre. | Planet with a thick hydrogen and helium envelope: { D } times Earth's diameter, gravity { g } times Earth's. |
| **P-I** | Gaz < 1 %, glace ≥ 50 % | Planète de glace : { D } fois le diamètre de la Terre. Un corps y pèserait { g } fois son poids terrestre. | Icy planet: { D } times Earth's diameter. A body there would weigh { g } times its weight on Earth. |
| **P-RI** | Gaz < 1 %, glace de 5 à 50 % | Planète de roche et de glace : { D } fois le diamètre de la Terre. Un corps y pèserait { g } fois son poids terrestre. | Planet of rock and ice: { D } times Earth's diameter. A body there would weigh { g } times its weight on Earth. |
| **P-T** | Gaz < 1 %, glace < 5 %, m < 2 | Planète tellurique, rocheuse : { D } fois le diamètre de la Terre. Un corps y pèserait { g } fois son poids terrestre. | Terrestrial, rocky planet: { D } times Earth's diameter. A body there would weigh { g } times its weight on Earth. |
| **P-ST** | Idem, 2 ≤ m ≤ 10 | Super-Terre rocheuse : { D } fois le diamètre de la Terre. Un corps y pèserait { g } fois son poids terrestre. | Rocky super-Earth: { D } times Earth's diameter. A body there would weigh { g } times its weight on Earth. |
| **P-RM** | Idem, m > 10 | Planète rocheuse très massive : { D } fois le diamètre de la Terre. Un corps y pèserait { g } fois son poids terrestre. | Very massive rocky planet: { D } times Earth's diameter. A body there would weigh { g } times its weight on Earth. |

- **Température : ligne séparée**, car elle dépend de l'orbite et change sans que la masse change. C'est TX-15, déjà affichée ; y ajouter les degrés Celsius : « Température d'équilibre, sans atmosphère : { T } K ({ C } °C) » /
  « Equilibrium temperature, without atmosphere: { T } K ({ C } °C) ». Sans étoile : « — ». Un préréglage ne promet donc aucune température : la Terre préréglée loin de son étoile est glaciale.
- Seuils 1 % et 5 % : classes du § 2.2 de creation-astres.md. Seuils 50 %, 10 M⊕ et 2 M⊕ : **conventions**. Une super-Terre va d'usage de 1 à 10 M⊕ [ESO] ; 2 évite de classer ainsi une planète à peine plus lourde que la Terre.
- 13 masses de Jupiter : valeur d'usage ; la fusion du deutérium commence entre 11 et 16 selon la composition ([SP11], résumé). 13 × GM de Jupiter = 4 131,7 M⊕.

### 3.3 Astéroïde et météore : une seule table

`D = 2R`, `ρ = 3m/(4πR³)`. Le type choisi n'intervient pas.

| ID | Condition | Français | English |
|---|---|---|---|
| **I-1** | D > 1 000 km, ou ρ hors de [1 000 ; 4 000] et de [7 000 ; 8 500] kg/m³, ou métal (ρ ≥ 7 000) de moins de 30 m | Corps de { D } de diamètre. Effets d'un impact non estimés pour cette taille ou cette masse volumique. | Body { D } in diameter. Impact effects not estimated for this size or density. |
| **I-M** | ρ de 7 000 à 8 500, D de 30 à 140 m | Corps métallique de { D } de diamètre. Il pourrait atteindre le sol terrestre et creuser un cratère de l'ordre du kilomètre. | Metallic body { D } in diameter. It could reach the ground on Earth and dig a crater about a kilometre wide. |
| **I-a** | D < 1 m | Météoroïde de { D } de diamètre. Dans l'atmosphère terrestre, il se consumerait très probablement, sans dégât au sol. | Meteoroid { D } in diameter. In Earth's atmosphere it would very likely burn up, with no damage on the ground. |
| **I-b** | 1 à 10 m | Corps de { D } de diamètre. Dans l'atmosphère terrestre, il se désintégrerait probablement, avec peu ou pas de dégâts au sol. | Body { D } in diameter. In Earth's atmosphere it would probably disintegrate, with little or no damage on the ground. |
| **I-c** | 10 à 25 m | Corps de { D } de diamètre. Il exploserait probablement dans l'atmosphère terrestre ; l'onde de choc pourrait briser des vitres. | Body { D } in diameter. It would probably explode in Earth's atmosphere; the shock wave could break windows. |
| **I-d** | 25 à 140 m | Corps de { D } de diamètre. Un impact sur la Terre pourrait causer des dégâts locaux, avec ou sans cratère. | Body { D } in diameter. An impact on Earth could cause local damage, with or without a crater. |
| **I-e** | 140 m à 1 km | Corps de { D } de diamètre. Un impact sur la Terre creuserait un cratère d'au moins un kilomètre et pourrait dévaster une région. | Body { D } in diameter. An impact on Earth would dig a crater at least a kilometre wide and could devastate a region. |
| **I-f** | 1 à 10 km | Corps de { D } de diamètre. Un impact sur la Terre creuserait un cratère d'au moins 10 km et pourrait avoir des conséquences mondiales. | Body { D } in diameter. An impact on Earth would dig a crater at least 10 km wide and could have worldwide consequences. |
| **I-g** | 10 à 1 000 km (inclus) | Corps de { D } de diamètre. Un impact sur la Terre creuserait un cratère d'environ 100 km ou plus et pourrait provoquer une extinction de masse. | Body { D } in diameter. An impact on Earth would dig a crater about 100 km wide or more and could cause a mass extinction. |

- Source des effets : NASA [NA1] (effets à 10 m, 50 m, 140 m, 1 km et 10 km) et [NA2] (moins de 25 m : « most likely burn up » ; de 25 m à 1 km : dégâts locaux). **Étendre un point à tout un intervalle est un choix** : le texte prend l'effet de la borne basse. La source parle de corps
  rocheux, sans vitesse. Bornes de masse volumique : **convention** autour des corps des § 1.3 et 1.4 ; hors d'elles, I-1.
- I-M : un seul cas mesuré, Canyon Diablo (30 à 50 m [NA1], cratère de 1,2 km). Au-delà de 140 m, les lignes I-e à I-g s'appliquent aussi au métal.
- **La phrase décrit la Terre réelle, pas la partie en cours.** Elle ne dépend ni de la cible ni de la vitesse saisie. Le rapport d'impact, calculé avec [impacts.md](impacts.md), prévaut pour un tir donné.
- **Pandora ne simule pas l'atmosphère** : 2008 TC3 ou Tcheliabinsk y touchent le sol. Avec I-a à I-d et I-M, afficher : « Pandora ne simule pas l'atmosphère : dans la simulation, le corps atteint le sol. » / « Pandora does not
  simulate the atmosphere: in the simulation, the body reaches the ground. »

## 4. Curseurs

Tous **logarithmiques** (`valeur = min × (max/min)^s`, `s` de 0 à 1). Le curseur reste dans le domaine validé ; les champs précis vont au-delà, avec leur marque.

| Type | Grandeur | Bornes | Raison |
|---|---|---|---|
| Étoile | Masse | 0,179 à 31 M☉ | Domaine de la loi |
| Planète, sans gaz | Masse | 0,01 à 100 M⊕ | Domaine de la loi de rayon |
| Planète, gaz de 0,01 à 20 % | Masse | 1 à `min(3 594 ; 100/(1 − x_g))` M⊕ | Idem ; noyau ≤ 100 M⊕ |
| Planète, gaz de plus de 20 % | Masse | 20 à `min(3 594 ; 100/(1 − x_g))` M⊕ (3 594 si `x_g` = 1) | Idem |
| Astéroïde | Diamètre | 100 m à 1 000 km | **Convention** ; couvre Bennu à Cérès |
| Météore | Diamètre | 1 à 100 m | **Convention** ; couvre 2008 TC3 à Toungouska |

- Gaz entre 0 et 0,01 % (exclus) : sous 20 M⊕ le rayon est toujours « extrapolé ». Garder les bornes « sans gaz ».
- Petits corps : le curseur change le diamètre à **masse volumique constante** (celle en vigueur), donc la masse comme D³. À 2 674 kg/m³, le seuil de 10¹⁶ kg (corps massif) est franchi vers 19 km.
- Si la composition change et que la masse sort des nouvelles bornes : ne pas la modifier, placer le curseur en butée et afficher TX-02. Même règle pour une valeur tapée hors du curseur.

## 5. Sources

| Réf. | Source | Ce qui a été lu |
|---|---|---|
| [ST20] | Stock et al. 2020, A&A 643:A112, doi:10.1051/0004-6361/202038820 | arXiv:2010.00474 : masse de Lalande 21185, 0,390 ± 0,011 M☉ ; rayon 0,392 ± 0,004 |
| [BY12] | Boyajian et al. 2012, ApJ 757:112, doi:10.1088/0004-637X/757/2/112 | arXiv:1208.2431, Table 6 : GJ 411 (= Lalande 21185), 0,3924 ± 0,0033 R☉, 3 464 ± 15 K |
| [BA12] | Baines, Armstrong 2012, ApJ 748:72, doi:10.1088/0004-637X/748/1/72 | arXiv:1112.0447, texte et Table 3 : Epsilon Eridani, 0,82 ± 0,05 M☉ |
| [BD17] | Bond et al. 2017, ApJ 840:70, doi:10.3847/1538-4357/aa6af8 | arXiv:1703.10625 : Sirius A, 2,063 ± 0,023 M☉, R, T et L |
| [KO15] | Kolbas et al. 2015, MNRAS 451:4150, doi:10.1093/mnras/stv1261 | arXiv:1506.01254, table des paramètres : Algol A, 3,39 ± 0,06 M☉ |
| [AS23] | Aschenbrenner, Przybilla 2023, A&A 671:A36, doi:10.1051/0004-6361/202244906 | arXiv:2301.09462, Table 4 : HD 214680 (= 10 Lacertae), 21,6 ± 0,5 M☉ (masse **spectroscopique**, dépend de modèles d'évolution) |
| [CH23] | Chabrier et al. 2023, A&A 671:A119, doi:10.1051/0004-6361/202243832 | arXiv:2212.07153, résumé et texte : 0,075 M☉ |
| [PM13] | Pecaut, Mamajek 2013, table en ligne 2022.04.16 | Températures par type ; [creation-astres.md](creation-astres.md#sources) |
| [DU14] | Dumusque et al. 2014, ApJ 789:154, doi:10.1088/0004-637X/789/2/154 | arXiv:1405.7881 : Kepler-10 b, 3,33 ± 0,49 M⊕ |
| [HE11] | Helled et al. 2011, ApJ 726:15, doi:10.1088/0004-637X/726/1/15 | arXiv:1010.5546, Table 3 |
| [HS24] | Helled, Stevenson 2024, « The fuzzy cores of Jupiter and Saturn » | arXiv:2403.11657 |
| [FO23] | Fortney et al. 2023, « Saturn's Interior After the Cassini Grand Finale » | arXiv:2304.09215, Table 4.2 |
| [SP11] | Spiegel, Burrows, Milsom 2011 | arXiv:1008.5150, **extrait du résumé seulement** |
| [ESO] | ESO, communiqué eso0950, note 1 | https://eso.org/public/news/eso0950/ : « between one and ten times the mass of the Earth » |
| [SBDB] | JPL Small-Body Database | https://ssd-api.jpl.nasa.gov/sbdb.api , objets 101955, 433, 4 et 1 |
| [CO20] | Collins et al. 2020, Nat. Commun. 11:1480, doi:10.1038/s41467-020-15269-x | Légendes des Fig. 2 et 3 |
| [JE09] | Jenniskens et al. 2009, Nature 458:485, doi:10.1038/nature07920 | Article, p. 486 et 487 |
| [BO13] | Borovička, « The Chelyabinsk event », Proc. IAU (Cambridge) | Résumé, page de l'éditeur : 19 m, 12 000 t, 19 km/s, 500 kt |
| [BR13] | Brown et al. 2013, Nature 503:238, doi:10.1038/nature12741 | Résumé |
| [MO18] | Morrison, *Tunguska Workshop*, NASA Ames, NTRS 20190002302 | https://ntrs.nasa.gov/citations/20190002302 , résumé |
| [AP09] | Artemieva, Pierazzo 2009, MAPS 44:25, doi:10.1111/j.1945-5100.2009.tb00715.x | Résumé (Crossref) |
| [IMO] | Définitions IAU 2017, copie de l'IMO | https://imo.net/definitions-of-terms-in-meteor-astronomy-iau |
| [NA1] | NASA, *Asteroids: Facts* | https://science.nasa.gov/solar-system/asteroids/facts/ |
| [NA2] | NASA, *Asteroid Fast Facts* | https://www.nasa.gov/solar-system/asteroids/asteroid-fast-facts/ |
| [JE17] | Jewitt et al. 2017, « Interstellar Interloper 1I/2017 U1 » | arXiv:1711.05687 : ~25 km/s, masse volumique nominale 10³ kg/m³ |
| [MA19] | Mashchenko 2019, MNRAS 489:3003, doi:10.1093/mnras/stz2380 | arXiv:1906.03696 : disque 115 × 111 × 19 m, albédo 0,1 |
| [TR18] | Trilling et al. 2018, AJ 156:261 | arXiv:1811.08072, **extrait du résumé seulement** |
| [JE20] | Jewitt et al. 2020, ApJL, « The Nucleus of Interstellar Comet 2I/Borisov » | arXiv:1912.05422, résumé et § 3 |
| [SE25] | Seligman et al. 2025, découverte de 3I/ATLAS | arXiv:2507.02757, résumé |
| [HU26] | Hui et al. 2026, ApJL, noyau de 3I/ATLAS par Hubble | arXiv:2601.21569v2, résumé et § IV.1 |
| [HOR] | API Horizons, vecteurs ICRF, TDB, lus le 2026-12-24 | 1I, 2I, 3I ; script `tools/physics-lab/e22_open_points.py` |
| [FA] | The FA, *Law 1, the field of play* | https://www.thefa.com/football-rules-governance/lawsandrules/laws/football-11-11/law-1---the-field-of-play |
| [EV20] | Al Jazeera, 2020-12-08 | https://www.aljazeera.com/news/2020/12/8/mt-everest-nepal-china-announce-revised-height-at-8848-metres |

Masses et rayons des planètes et de Vesta et Cérès : [constantes.md](constantes.md). Autres constantes : [creation-astres.md](creation-astres.md).

## 6. NON VÉRIFIÉ

| Élément | Ce qui manque | Conséquence |
|---|---|---|
| Longueur d'un autobus, hauteur de la tour Eiffel, longueur de la Corse | Pages officielles inaccessibles ; valeurs vues dans des extraits de recherche ou un titre de presse | Repères de comparaison seulement |
| Part de glace de Neptune, Saturne, Jupiter | Non mesurée | Rayon seulement, erreur dans les ± 15 % |
| Masse et taille de Toungouska et de l'impacteur de Chicxulub | Estimations par modèles | Le dire dans les crédits |
| Masse volumique des trois visiteurs ; taille de ʻOumuamua et de Borisov | Jamais mesurées ; hypothèses, modèle ou milieu de deux bornes | Mention « supposé », « modèle » ou « estimé » ; aucun effet sur la trajectoire |
| Limite de 13 masses de Jupiter | Texte de l'IAU non lu | Texte P-2 |
| Effets d'impact entre les tailles citées par la NASA | Aucune loi continue retenue ici | Texte prudent, au conditionnel |
