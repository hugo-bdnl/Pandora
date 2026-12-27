# Effets visuels des événements (E2.3) : formules relues

_Version : 2026-12-25. Statut : **projet, à valider par l'`astrophysicist`** et à rapprocher du modèle d'E2.2, non vu ici. Aucune tolérance
attribuée. Les formules citées avec une équation ont été relues dans le texte des articles ; le reste est signalé. À ajouter à l'index
([README.md](README.md)) une fois validé. Usage : [préparation d'E2.3](../00-cadrage/preparation-e2.3.md)._

## 1. Éclair d'impact, cible sans atmosphère

| Grandeur | Valeur | Source relue |
|---|---|---|
| Efficacité lumineuse η (part de l'énergie cinétique rayonnée) | 5 × 10⁻⁴ à 5 × 10⁻³ ; valeur utilisée : 1,5 × 10⁻³ | NELIOTA 2024, arXiv:2403.19613, § 4.1 |
| Température | 85 % des éclairs validés entre 2 000 et 4 500 K ; 46 % entre 2 500 et 3 500 K | même source, § 4.2 |
| Durée | 33 à 165 ms, **bornes supérieures** (cadence de la caméra) ; la plupart < 66 ms | Bonanos et al. 2018, arXiv:1710.08915 ; NELIOTA 2024 |

- Part visible (380 à 750 nm) d'un corps noir, calculée ici : 4,9 % à 2 500 K, 10,9 % à 3 000 K. L'éclair est surtout infrarouge.
- **Domaine** : plus de 75 % des corps observés pèsent 1 à 200 g (NELIOTA 2024). Un météore de 10 m (10⁷ kg) est très loin au-delà : à marquer « extrapolé ». Aucune loi de durée en fonction de la
  taille n'a été trouvée.
- η n'est pas défini de la même façon partout (rayonnement total ou bande observée) : à fixer avant tout calcul de luminance.

## 2. Boule de feu, cible à atmosphère

Collins et al. 2005 (déjà source d'[impacts.md](impacts.md)), éq. 32, 33 et 35, unités SI :

$$R_f = 0{,}002\,E^{1/3}, \qquad T_t = \frac{R_f}{V_i}, \qquad \tau = \frac{\eta E}{2\pi R_f^2\,\sigma T_*^4}, \qquad \eta = 3\times10^{-3},\ T_* = 3\,000\ \text{K}$$

- Condition : `V_i > 15 km/s`. η est incertaine de 10⁻⁴ à 10⁻². Établi pour la **Terre** ; Mars, Vénus et Titan sont une extrapolation.
- Cas de test publié (Table 6) : 1,75 km, E = 1,5 × 10²¹ J → `R_f` = 23 km, `T_t` = 1,2 s, `τ` = 300 s. Recalculé ici : 22,9 km et 298 s.
- La source prend `E` avant l'entrée dans l'atmosphère ; ici le freinage n'est pas modélisé (E4.2).

## 3. Matière éjectée

- **Vitesse selon le point de départ** `r` (Housen & Holsapple 2011, écrit par Raducan et al., arXiv:2105.01474, éq. 3), `a` et `δ` rayon et
  densité du projectile, `U` sa vitesse, `R` rayon du cratère, `ρ` densité de la cible :

$$\frac{v(r)}{U} = C_1\left[\frac{r}{a}\left(\frac{\rho}{\delta}\right)^{\nu}\right]^{-1/\mu}\left(1-\frac{r}{n_2R}\right)^{p}, \qquad n_1 a \le r \le n_2 R$$

  Jeu de constantes relu, pour du **sable** : µ = 0,38, C₁ = 1,23, ν = 0,4, n₁ = 1, n₂ = 1,2, p = 0,3. L'article donne aussi n₁ ≈ 1,2 : écart à lever.
- **Matière plus rapide que la vitesse de libération** (Hyodo & Genda 2020, arXiv:2006.00732, éq. 1) :
  `M/m_p = C (v_lib / (V_i sin θ))^{−3µ}`, µ = 0,55 (roche et glace non poreuses), `C = (3k/4π) C₀^{3µ}`, k = 0,3, C₀ = 1,5, soit C ≈ 0,14.
  Surestime jusqu'à ≈ 70 fois quand `V_i` est inférieure à ≈ 12 `v_lib`.
- À trancher : constantes pour la roche. Le texte original de 2011 n'a pas été lu.

Le trajet de la matière est ensuite balistique : aucune loi supplémentaire sans atmosphère.

## 4. Panache sur une planète géante

Shoemaker-Levy 9 sur Jupiter (arXiv:1102.3117) : hauteur observée 3 000 km. Un tir balistique à 45° demande ≈ 17 km/s ; avec une inclinaison
de départ de 6 à 15°, 11 à 12 km/s suffisent. Masse au-dessus d'une vitesse `v` : ∝ `v^{−1,4}` entre 0,1 et 10 km/s (fragment de 1 km). Simulation d'**un** cas :
pas de loi générale en fonction de l'énergie.

## 5. Planète détruite

**Par marée** (Malamud & Perets 2020, arXiv:1911.12068, planète de la taille de la Terre, naine blanche de 0,6 M☉, limite de Roche ≤ 2,73 R☉) :

| Distance minimale | Résultat |
|---|---|
| 1 R☉ | Rupture partielle : planète presque intacte et petit courant de matière |
| 0,5 R☉ | Rupture totale : long filament étroit, qui se regroupe en gros fragments en ≈ 0,46 jour ; fusions entre fragments jusqu'à ≈ 1,2 jour |
| 0,1 R☉ | Rupture totale et violente : débris trop dispersés pour se regrouper |

Un seul type d'étoile hôte : la transposition à une étoile ordinaire est à justifier.

**Par collision** (Carter et al. 2020, arXiv:1912.04936) : l'astre obtenu est fortement dilaté, avec un manteau en partie vaporisé. **Non trouvés** : température de la
surface lumineuse et temps de refroidissement. Il les faut pour l'astre « reformé en fusion » (choix 1 de l'owner).

## 6. Supernova d'une étoile à enveloppe d'hydrogène

Kasen & Woosley 2009 (arXiv:0910.1590), `E₅₁ = E/10⁵¹ erg`, `M₁₀ = M_éj/10 M☉`, `R₅₀₀ = R₀/500 R☉`, `X_He` fraction d'hélium **à lire dans
l'article pour sa normalisation** :

| Grandeur | Formule | Éq. |
|---|---|---|
| Vitesse typique | `3 000 km/s × M₁₀^{−1/2} E₅₁^{1/2}` | 1 |
| Luminosité au jour 50 | `1,26 × 10⁴² erg/s × E₅₁^{5/6} M₁₀^{−1/2} R₅₀₀^{2/3} X_He` | 11 |
| Durée du plateau | `122 j × E₅₁^{−1/4} M₁₀^{1/2} R₅₀₀^{1/6} X_He^{1/2}` | 11 |
| Température de la surface lumineuse pendant le plateau | ≈ 6 000 K | § 2 |
| Vitesse de cette surface au jour 50 | 4 959 km/s (15 M☉, 1,2 × 10⁵¹ erg) ; 3 125 à 8 479 selon les modèles | Table 2 |

Domaine : étoiles de 12 à 25 M☉, énergie 0,3 à 5 × 10⁵¹ erg. **Le Soleil forcé en est très loin** (« extrapolé »). Le nickel allonge le
plateau : correction d'éq. 13. Des travaux ultérieurs jugent l'éclat surestimé (vu en résumé seulement).

**Premier éclat** (Nakar & Sari 2010, arXiv:1004.2496) : montée en `R/c`, soit ≈ 20 min pour 500 R☉ et ≈ 2 min pour 50 R☉. Température initiale
≈ 25 eV (≈ 290 000 K) pour une supergéante rouge : **rayons ultraviolets, presque rien en lumière visible par rapport au total**. L'éclat visible culmine
≈ 2 semaines plus tard. Le modèle ne couvre pas la suite, quand l'hydrogène se recombine.

**Non traités** : supernova d'une étoile sans hydrogène, aspect du reste après le plateau, éclairage des planètes prises dans la matière.

## 7. À faire par l'`astrophysicist`

1. Valider ou corriger ces formules, fixer les tolérances et les domaines « extrapolé ».
2. Trouver : durée d'un éclair selon la taille, constantes d'éjection pour la roche, refroidissement d'une planète après impact géant.
3. Passer des luminosités aux luminances visibles (corps noir et table de [creation-astres.md](creation-astres.md), valable jusqu'à quelle température ?).
4. Choisir la forme de la courbe d'éclat entre le premier éclat, le plateau et l'extinction.
