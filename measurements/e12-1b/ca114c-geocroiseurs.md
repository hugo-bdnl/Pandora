# CA-114 (c) : géocroiseurs, J2 terrestre (D113)

1999 géocroiseurs (populations `neo` et `pha` du jeu complet, astéroïdes), 0 écartés faute des trois époques annuelles. Départ : état Horizons du 2026-07-02 ; référence : états Horizons stockés du 2027-07-02 (+ 1 an) et du 2036-07-02 (+ 10 ans). Modèle : chemin de production à 26 corps.

| Grandeur (m) | horizon | médiane | p90 | p99 | max |
|---|---|---|---|---|---|
| effet du J2 terrestre (écart J2T / sans) | + 1 an | 3.052e-5 | 1.332e-4 | 1.464e-2 | 2.096e0 |
| effet du J2 terrestre (écart J2T / sans) | + 10 ans | 2.199e-2 | 9.433e-1 | 8.304e1 | 5.423e6 |
| effet du produit (écart prod / sans) | + 1 an | 2.951e-4 | 2.620e-3 | 3.421e-2 | 2.817e1 |
| effet du produit (écart prod / sans) | + 10 ans | 1.351e-1 | 2.002e0 | 1.208e2 | 5.423e6 |
| écart à Horizons, sans J2 | + 1 an | 4.955e1 | 3.111e2 | 3.247e3 | 9.081e3 |
| écart à Horizons, J2 terrestre | + 1 an | 4.955e1 | 3.111e2 | 3.247e3 | 9.081e3 |
| écart à Horizons, produit | + 1 an | 4.955e1 | 3.111e2 | 3.247e3 | 9.081e3 |
| écart à Horizons, sans J2 | + 10 ans | 2.662e3 | 2.415e4 | 3.540e5 | 6.904e7 |
| écart à Horizons, J2 terrestre | + 10 ans | 2.662e3 | 2.415e4 | 3.540e5 | 7.446e7 |
| écart à Horizons, produit | + 10 ans | 2.662e3 | 2.415e4 | 3.540e5 | 7.446e7 |

+ 1 an : le J2 terrestre déplace 2 objets de plus de 1 m ; il les rapproche d'Horizons pour 0, les éloigne pour 2.

+ 10 ans : le J2 terrestre déplace 196 objets de plus de 1 m ; il les rapproche d'Horizons pour 98, les éloigne pour 98.

## 15 objets où le J2 terrestre pèse le plus à + 10 ans

| objet | pop. | q (au) | effet J2 + 1 an (m) | effet J2 + 10 ans (m) | écart Horizons sans J2 + 10 ans (m) | écart Horizons J2T + 10 ans (m) |
|---|---|---|---|---|---|---|
| 99942 | pha | 0.746 | 5.244e-5 | 5.423e6 | 6.904e7 | 7.446e7 |
| 153814 | pha | 0.912 | 0.000e0 | 2.226e5 | 2.647e5 | 4.219e4 |
| 137108 | pha | 0.639 | 5.887e-5 | 1.678e4 | 9.692e3 | 7.227e3 |
| 536531 | pha | 0.919 | 1.267e-4 | 4.623e3 | 1.356e4 | 9.054e3 |
| 292220 | pha | 0.972 | 4.354e-5 | 2.379e3 | 8.352e3 | 6.003e3 |
| 445305 | pha | 0.924 | 7.629e-6 | 1.946e3 | 6.011e2 | 2.245e3 |
| 172678 | pha | 0.760 | 0.000e0 | 5.950e2 | 5.328e3 | 5.911e3 |
| 462550 | pha | 0.294 | 1.301e-4 | 4.753e2 | 4.038e3 | 4.485e3 |
| 35396 | pha | 0.744 | 7.475e-5 | 4.729e2 | 4.884e3 | 4.426e3 |
| 839444 | pha | 0.565 | 4.641e-5 | 3.795e2 | 1.862e3 | 1.504e3 |
| 418416 | pha | 0.783 | 9.361e-4 | 3.210e2 | 4.982e3 | 4.668e3 |
| 152664 | pha | 0.721 | 0.000e0 | 2.366e2 | 8.951e3 | 8.715e3 |
| 415713 | pha | 0.469 | 1.469e-4 | 1.782e2 | 1.970e3 | 1.971e3 |
| 458116 | pha | 0.447 | 5.068e-5 | 1.511e2 | 1.963e3 | 2.061e3 |
| 350751 | pha | 0.797 | 7.780e-5 | 1.395e2 | 6.923e4 | 6.909e4 |

## Lecture (ajoutée après revue du lot 1b ; le tableau et la liste ci-dessus sont la sortie du test, le reste est rédigé à la main)

**Ce que « l'effet du J2 » mesure.** La variante « J2 terrestre » applique le J2 à la Terre dans la région massive à 26
corps, donc aussi à la Lune : l'effet cité inclut l'effet indirect par la Lune (la Terre est déplacée de 0,645 km en 2029, chiffre de l'astrophysicist
dans la variante). Ce n'est pas la seule accélération du J2 sur la masse-test.

**Plancher numérique à + 1 an.** La médiane de l'effet à + 1 an, 3,052e-5 m, vaut 2^-15 m : c'est 1 ulp d'une position à
1 - 2 au (2^37 m <= x < 2^38 m, ulp = 2^-15 m). Elle ne mesure pas le J2. Sur les 1999 objets : 532 sont à 0 exact, 565 sont
dans ]0 ; 2^-15 m] (579 avec une marge de 1 % sur 2^-15 m, des positions un peu plus proches du Soleil ayant un ulp plus
petit), 902 au-dessus. Le seul chiffre de + 1 an qui dépasse le bruit d'arrondi est la queue (p99 1,5e-2 m, max 2,1 m).

**Lecture stratifiée à + 10 ans (astrophysicist).** Sur les 1999 objets, la médiane et le p99 de l'écart à Horizons ne
changent pas avec le J2 : la grande majorité des géocroiseurs ne passe jamais assez près de la Terre. Ne garder que les
objets où l'effet du J2 à + 10 ans vaut au moins 0,3 fois l'erreur sans J2 isole la population où il peut se voir : il en
reste 4. Trois se rapprochent d'Horizons :

| objet | effet J2 + 10 ans (m) | écart Horizons sans J2 (m) | avec J2 (m) | lecture |
|---|---|---|---|---|
| 153814 | 2,226e5 | 2,647e5 | 4,219e4 | facteur 6,3 (de 265 à 42 km) |
| 137108 | 1,678e4 | 9,692e3 | 7,227e3 | se rapproche |
| 536531 | 4,623e3 | 1,356e4 | 9,054e3 | se rapproche |
| 445305 | 1,946e3 | 6,011e2 | 2,245e3 | s'éloigne |

**Apophis (99942)** (éléments relevés par l'astrophysicist, non revérifiés par ce lot). JPL applique le J2 terrestre à Apophis : l'en-tête Horizons de la solution JPL#220 porte
`EOBL_MOD = 2x0 (J2 only)`. Pandora s'en éloigne (6,90e7 m sans J2, 7,45e7 m avec) parce que son erreur sans J2 vient
surtout du Yarkovsky absent, que la rencontre de 2029 amplifie : le J2 déplace la trajectoire du bon côté de la physique
sans compenser un terme manquant d'une autre origine. Recoupement indépendant de l'astrophysicist : l'effet du J2 sur Apophis
vaut 5 379 km, contre 5 423 km dans Pandora.

**Recommandation.** Garder le J2 terrestre actif. Il est sans effet mesurable sur la médiane et le p99 ; là où il pèse (les
4 objets ci-dessus), il rapproche d'Horizons dans 3 cas sur 4 ; et JPL l'applique. La population où il s'éloigne est
dominée par une erreur sans rapport avec lui (Yarkovsky d'Apophis).
