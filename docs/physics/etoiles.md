# Étoiles — relations simples R1 (EF-18, EF-19)

_Version : 2026-10-11. Décision d'entrée (D05) : en R1, règles instantanées publiées (rayon, luminosité, température /
couleur) avec avertissement hors domaine ; modèle évolutif en R2 (EF-35). 2026-12-23 : bornes de masse vérifiées, étoile créée d'E2.1 renvoyée à
[creation-astres.md](creation-astres.md#1-étoile-créée)._

## Source

Eker, Z., Bakış, V., Bilir, S., et al. 2018, « Interrelated main-sequence mass–luminosity, mass–radius, and
mass–effective temperature relations », MNRAS 479(4):5491–5511, doi:10.1093/mnras/sty1834, arXiv:1807.02568 —
**vérifiée le 2026-10-11** (Tables 4 et 5 relues dans le preprint).

Pourquoi cette source : un seul jeu cohérent (L, R, T liés par la loi de Stefan–Boltzmann), empirique (509 étoiles de
la séquence principale dans des binaires à éclipses détachées du voisinage solaire), domaine 0,179–31 M☉, coefficients
simples (pas de table de modèles à embarquer).

## Relations

Notation : `M = μ / (GM)☉ᴺ` (masse en masses solaires nominales, IAU 2015 B3 point 4), `x = log₁₀ M`. Résultats en
unités solaires, convertis avec `L☉ᴺ = 3,828 × 10²⁶ W`, `R☉ᴺ = 6,957 × 10⁸ m`, `T☉ᴺ = 5772 K` ([constantes.md](constantes.md#valeurs-nominales-iau-2015-résolution-b3)).

### Masse–luminosité (Eker et al. 2018, Table 4)

| Domaine | Intervalle de masse (M☉) | `log₁₀(L/L☉) =` | σ |
|---|---|---|---|
| Ultra-faible masse | 0,179 ≤ M ≤ 0,45 | 2,028 x − 0,976 | 0,076 |
| Très faible masse | 0,45 < M ≤ 0,72 | 4,572 x − 0,102 | 0,109 |
| Faible masse | 0,72 < M ≤ 1,05 | 5,743 x − 0,007 | 0,129 |
| Masse intermédiaire | 1,05 < M ≤ 2,40 | 4,329 x + 0,010 | 0,140 |
| Forte masse | 2,40 < M ≤ 7 | 3,967 x + 0,093 | 0,165 |
| Très forte masse | 7 < M ≤ 31 | 2,865 x + 1,105 | 0,152 |

### Masse–rayon et masse–température (Eker et al. 2018, Table 5)

| Intervalle | Rayon | Température effective |
|---|---|---|
| 0,179 ≤ M ≤ 1,5 | `R/R☉ = 0,438 M² + 0,479 M + 0,075` (σ = 0,176) | `T = T☉ (L/L☉)^{1/4} (R/R☉)^{−1/2}` (Stefan–Boltzmann) |
| 1,5 < M ≤ 31 | `R/R☉ = (L/L☉)^{1/2} (T☉/T)²` (Stefan–Boltzmann) | `log₁₀ T = −0,170 x² + 0,888 x + 3,671` (σ = 0,042 dex) |

La valeur de T☉ utilisée par Eker et al. pour la conversion Stefan–Boltzmann n'est pas citée dans le texte relu
(**NON VÉRIFIÉ**) ; on prend T☉ᴺ = 5772 K. Effet d'un écart de 5 K : 0,1 % sur T, négligeable devant σ.

### Discontinuités (propriété de la source, conservée)

Les morceaux ne se raccordent pas exactement. Sauts calculés le 2026-10-11 : L de −1,9 % à 0,45 M☉, −15 % à 0,72,
−2,9 % à 1,05, −12 % à 2,40, +20 % à 7 ; à 1,5 M☉, R de +3,4 % et T de −1,6 %. On applique la relation publiée telle
quelle (EF-18 exige l'égalité avec la relation citée) ; une modification de masse qui traverse un point de rupture
produit un petit saut de L, R ou T. Pas de lissage en R1.

## Ancrage sur le Soleil

Problème : la relation brute donne pour 1 M☉ `L = 0,984 L☉`, `R = 0,992 R☉`, `T = 5771,9 K`. Appliquée telle quelle,
la première modification de la masse du Soleil (même de 10⁻⁶) ferait sauter sa luminosité de 1,6 %.

Règle proposée (point ouvert P3 du [README](README.md#points-ouverts-décisions-à-présenter-pas-tranchées-ici)) :

| Cas | Calcul |
|---|---|
| Étoile créée par l'utilisateur (EF-21, EF-47) | valeurs brutes : `L = f_L(M) L☉ᴺ`, `R = f_R(M) R☉ᴺ`, `T = f_T(M)` ; en E2.1, si R ou T est déverrouillé : `L = L☉ᴺ (R/R☉ᴺ)² (T/T☉ᴺ)⁴` ([creation-astres.md § 1](creation-astres.md#1-étoile-créée)) |
| Étoile ayant des valeurs réelles de référence (le Soleil) | `X(M) = X_ref × f_X(M) / f_X(M_ref)` pour X ∈ {L, R, T} ; référence du Soleil : `M_ref = μ☉(DE440) / (GM)☉ᴺ = 1,000 000 000 311`, `L_ref = L☉ᴺ`, `R_ref = R☉ᴺ`, `T_ref = T☉ᴺ` |

La règle ancrée est indépendante du chemin (aller-retour de masse → valeurs d'origine exactes) et reste cohérente avec
Stefan–Boltzmann (les valeurs nominales IAU la vérifient à 2,4 × 10⁻⁶ près, calcul du 2026-10-11).

Après fusion avec une étoile (impact) : même règle, avec la nouvelle masse.

Rayon d'une étoile : la relation stellaire est la règle par défaut ; « densité constante » et « rayon constant »
restent sélectionnables (voir [modele-dynamique.md](modele-dynamique.md#rayon-après-changement-de-masse)).

## Domaines de validité et avertissements (EF-19)

| Condition sur M (M☉) | Comportement |
|---|---|
| 0,179 ≤ M ≤ 31 | Relations d'Eker et al. 2018 ; aucun avertissement |
| M < 0,179 ou M > 31 | Avertissement « hors domaine de la relation (0,179–31 M☉) » ; valeurs extrapolées avec le morceau le plus proche (MLR, MRR ou MTR), affichées comme extrapolées ; simulation non bloquée |
| M < ~0,08 | Message complémentaire « en dessous de la masse minimale de combustion de l'hydrogène (ordre de grandeur, NON VÉRIFIÉ) : ce ne serait pas une étoile » |

Bornes vérifiées dans la source le 2026-12-23 (Tables 4 et 5) : 0,179 à 31 M☉ est l'étendue de l'échantillon. Les auteurs donnent eux-mêmes
des masses de 35, 44 et 64 M☉ comme valeurs extrapolées (texte de la Table 7).

Ce que ces relations ignorent : âge et évolution (l'échantillon mêle des étoiles de la séquence principale d'âges
variés ; le Soleil réel est à mi-vie), métallicité, rotation, géantes et naines blanches. En R1, L et T n'ont **aucun
effet dynamique** (pas de pression de radiation) : ils servent à l'affichage et à la couleur. R sert au rendu et à la
détection de collision.

Tests EF-18 (valeurs de référence calculées le 2026-10-11 avec les formules ci-dessus ; tolérance [tolerances.md](tolerances.md)) :

| Cas | M (M☉) | L (W) | R (m) | T (K) |
|---|---|---|---|---|
| Étoile créée | 0,3 | 3,520 253 × 10²⁴ | 1,795 741 × 10⁸ | 3518,163 1 |
| Étoile créée | 1,0 | 3,766 795 × 10²⁶ | 6,901 344 × 10⁸ | 5771,922 4 |
| Étoile créée | 5,0 | 2,810 515 × 10²⁹ | 2,402 819 × 10⁹ | 16 167,032 9 |
| Soleil ancré | 0,5 | 1,293 191 × 10²⁵ | 2,973 556 × 10⁸ | 3785,052 8 |
| Soleil ancré | 2,0 | 8,000 751 × 10²⁷ | 1,511 206 × 10⁹ | 8373,658 2 |
| Soleil ancré | 10,0 | 3,630 546 × 10³⁰ | 3,763 249 × 10⁹ | 24 490,961 5 |

## Couleur

Affichage seulement. Hypothèse : spectre de corps noir à `T` (ignore raies et bandes d'absorption ; couleur approchée).

1. Spectre de Planck `B_λ(T) = (2hc²/λ⁵) / (exp(hc/(λ k_B T)) − 1)`, constantes exactes h, c, k_B ([constantes.md](constantes.md#constantes-fondamentales)).
2. Intégration avec les fonctions colorimétriques CIE 1931 2° : jeu de données CIE 2019, doi:10.25039/CIE.DS.xvudnb9b,
   fichier `CIE_xyz_1931_2deg.csv`, pas de 1 nm (page consultée le 2026-10-11 ; conditions d'utilisation non affichées
   sur la page, à vérifier avant d'embarquer le fichier, règle ENF-14) → X, Y, Z.
3. XYZ → sRGB linéaire avec la matrice de la norme IEC 61966-2-1 (valeurs à prendre dans la norme ou à dériver des
   primaires et du blanc D65 qu'elle définit — **NON VÉRIFIÉ** ici, norme payante non relue), puis normalisation par la
   composante maximale (seule la chromaticité compte ; la luminance est gérée par le rendu HDR).
4. Pré-calcul au build d'une table de 1000 K à 50 000 K, pas de 100 K, interpolation linéaire à l'exécution (aucune
   exponentielle dans le Worker).
