# Ombres et éclipses (EF-04b, D101, D104, D106)

_Version : 2026-11-23. Propriétaire : `astrophysicist`. Fidélité « M2 + Lune cuivrée » (D101). Tolérances : `TOL-64`, `TOL-65`,
`TOL-70`, `TOL-71`, `TOL-75` à `TOL-78` ([tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12)). Dynamique et formes :
[lunes-et-aplatissement.md](lunes-et-aplatissement.md). Le rendu (GPU, échantillonnage) appartient à render-dev ; ce fichier fixe la
grandeur physique à approcher et sa référence._

## 1. Fonction d'ombre M2

### 1.1 Définition

Fraction du flux solaire reçue en un point `x` à l'instant `t` (TDB) :

$$F(\mathbf x,t)=\frac{\displaystyle\int_{\rm disque} I(\mu(\mathbf s))\;V(\mathbf x,\mathbf s)\,d\Omega}{\displaystyle\int_{\rm disque} I(\mu(\mathbf s))\,d\Omega}$$

- Disque solaire : sphère de rayon `R☉ = 695 700 km` (IAU 2015 B3, valeur nominale, [constantes.md](constantes.md#valeurs-nominales-iau-2015-résolution-b3)),
  centrée sur la position retardée du Soleil (§ 2). Le Soleil est vu comme un disque de demi-angle `asin(R☉/d)`.
- `s` : point du disque ; `μ(s)` = cosinus de l'angle entre la normale solaire en ce point et la direction de `x`
  (`μ = √(1 − ρ²)`, `ρ` = distance au centre du disque en rayons solaires).
- `V(x, s)` : transmission du rayon `s → x` : 0 s'il traverse un occultant opaque (ellipsoïde, § 1.3), `exp(−τ_n/|μ₀|)` par
  traversée d'anneau (§ 1.4), produit des facteurs, 1 sinon.
- Occultants : **tous les corps** ayant un rayon (Soleil exclu), sans liste d'exclusion (EF-04b (2)), y compris les masses-tests de
  rayon connu si render-dev le juge utile (effet invisible, non exigé).

### 1.2 Assombrissement centre-bord

Loi polynomiale `I(μ)/I(1) = a₀ + a₁ μ + a₂ μ²`, à 550 nm : `a₀ = 0,30`, `a₁ = 0,93`, `a₂ = −0,23` (Cox 2000, *Allen's Astrophysical
Quantities*, 4ᵉ éd., Springer ; valeurs lues dans une source secondaire, Wikipédia « Limb darkening », consultée le 2026-11-23 :
**source primaire à vérifier**). Contrôle : intensité moyenne du disque `2 (a₀/2 + a₁/3 + a₂/4) = 0,805` de l'intensité centrale
(valeur citée par la même page). Loi grise (même loi pour R, G, B) : `[proposition astrophysicist]`. Lois par longueur d'onde :
Neckel & Labs 1994, Solar Physics 153:91, doi:10.1007/BF00712494, polynômes d'ordre 5 de 303 à 1099 nm (référence vérifiée,
**coefficients non relus**) ; à adopter si render-dev veut une pénombre colorée.

Forme fermée pour un occultant circulaire centré sur le disque (éclipse annulaire centrale, rayon apparent `ρ_o < 1` en rayons
solaires) : flux masqué `∫₀^{ρ_o} I 2πρ dρ = 2π [a₀μ²/2 + a₁μ³/3 + a₂μ⁴/4]_{μ_o}^{1}`, `μ_o = √(1 − ρ_o²)`, sur le total
`2π (a₀/2 + a₁/3 + a₂/4)`. C'est la référence analytique de `TOL-70`.

### 1.3 Occultants aplatis (D104)

Ellipsoïde de révolution (rayons `a`, `c` de `pck00011`, axe `k̂` au pôle IAU à l'instant retardé de l'occultant). `V = 0` si le rayon
`s → x` coupe l'ellipsoïde (intersection rayon–ellipsoïde exacte : se ramener à la sphère unité par l'affinité `diag(1/a, 1/a, 1/c)`
dans le repère du pôle). Silhouette vue de `x` : une conique, pas un cercle ; l'approximation par un cercle de rayon moyen est
**refusée** pour Saturne (aplatissement 0,098 ; l'ombre de Saturne sur les anneaux est visiblement elliptique).

**Terre** : ellipsoïde `pck00011` **agrandi de 1/85** sur ses deux rayons (couche d'atmosphère opaque, règle de Danjon ; Espenak &
Meeus, *Five Millennium Canon of Lunar Eclipses*, NASA, page « Enlargement of Earth's shadow », 2009-02-02 : `R_u = 1,01 Pm − Ss + Ps`,
`1,01 ≈ 1 + 1/85 − 1/594`, le terme 1/594 étant l'aplatissement, ici porté par l'ellipsoïde). Cette surface fixe la limite de l'ombre
géométrique ; la lumière réfractée à l'intérieur est traitée au § 3. Les autres atmosphères (Vénus, Titan, géantes) : pas
d'agrandissement (non sourcé), ombre du corps solide ou du niveau 1 bar.

### 1.4 Anneaux de Saturne

Transmission d'une traversée du plan des anneaux au rayon `r` : `T = exp(−τ_n(r)/|μ₀|)`, `μ₀` = cosinus de l'angle entre le rayon
et la normale aux anneaux (`|μ₀| = |sin B|`, B = élévation du rayon sur le plan). `τ_n(r)` : profondeur optique normale de la bande
livrée ([constantes.md § Photométrie](constantes.md#photométrie-du-rendu-r2), [rendu-photometrie.md](rendu-photometrie.md)) ; même
`τ_n` pour l'ombre des anneaux sur Saturne et pour la photométrie des anneaux. Ombre de Saturne sur les anneaux : un point du plan
des anneaux est un `x` comme un autre (§ 1.1, Saturne ellipsoïde). Lumière diffusée par les anneaux vers le globe et lumière
renvoyée par Saturne : **différées** (D101). Domaine : couche mince ; à `|μ₀|` → 0 (équinoxe), `T` → 0 et l'épaisseur réelle des
anneaux (non modélisée) domine.

### 1.5 Validation

`TOL-70` : 5 points au moins (pleine lumière, pleine ombre, deux pénombres, annulaire centrale) contre la référence (§ 1.2, forme
fermée, ou quadrature f64 à 4 096 anneaux × 4 096 secteurs), mêmes points derrière un ellipsoïde (Saturne) ; `TOL-77` anneaux.

## 2. Temps de lumière (EF-04b (3))

Dans le repère barycentrique (repère de la simulation), la lumière va en ligne droite ; aucune aberration n'intervient pour
l'éclairement d'un point (l'aberration n'apparaît qu'en changeant de repère vers un observateur en mouvement).

- Récepteur `x` à `t` (position géométrique à `t`).
- Soleil : `r☉(t − τ☉)`, `τ☉ = |x − r☉(t − τ☉)|/c` ; occultant j : `r_j(t − τ_j)`, `τ_j = |x − r_j(t − τ_j)|/c`.
- Résolution : point fixe à partir de `τ = |x − r(t)|/c`, **2 itérations** (contraction ~`v/c` ≤ 10⁻⁴ : erreur ≤ 10⁻⁸ τ). Positions
  retardées lues sur les polynômes (global ou sous-système) qui contiennent l'instant retardé ; l'anneau des polynômes doit couvrir
  `t − 0,1 j` (temps de lumière Soleil–Pluton ≤ 7 h).
- Ordres de grandeur (estimation) : Io retardé de ~1,2 s, ombre déplacée de ~20 km (1,2 s sur l'instant) ; Lune, ~1,3 s, ~1,3 km ;
  Soleil, quelques dizaines de km sur 7,8 × 10⁸ km (sans effet). L'effet le plus fort est donc celui de l'occultant ; c'est le cas
  à tester (`TOL-71`, avec contrôle négatif : sans retard, l'écart sur Io dépasse le seuil).
- **Rendu** : la caméra montre les positions géométriques à `t` (pas de temps de lumière caméra–objet) ; seul l'éclairement est
  retardé. Choix explicite, sans effet sur les captures (cadrage à `t`).

## 3. Lune cuivrée (lumière réfractée dans l'ombre de la Terre)

**Physique.** Pendant une éclipse de Lune, la lumière solaire qui traverse l'atmosphère terrestre en rasant le limbe est réfractée
vers l'axe de l'ombre (déviation de l'ordre de deux fois la réfraction à l'horizon, ~1° pour un rayon tangent au sol, décroissant
avec l'altitude du rayon) et rougie par la diffusion Rayleigh (`∝ λ⁻⁴`) le long d'un trajet rasant ; l'ozone (bandes de Chappuis
vers 600 nm) bleuit le bord de l'ombre ; aérosols et nuages en fixent la brillance (échelle de Danjon). Sources : García-Muñoz, A.,
Pallé, E. 2011, « Lunar eclipse theory revisited: Scattered sunlight in both the quiescent and the volcanically perturbed
atmosphere », JQSRT 112(10):1609-1621, doi:10.1016/j.jqsrt.2011.03.017 (références bibliographiques vérifiées sur la page de l'IAC ;
**texte non relu**) ; García-Muñoz et al. 2012, ApJ, arXiv:1206.4344 (**non relu**). Ordres de grandeur de ce paragraphe :
**à vérifier** dans ces sources.

**Modèle retenu** (M2, `[proposition astrophysicist]`, à valider par render-dev pour le coût) :

1. Profil radial pré-calculé hors ligne `E_umbra(q, λ)` : éclairement RGB à la distance de la Lune en fonction de `q` = distance à
   l'axe de l'ombre / rayon de l'ombre, obtenu en traçant des rayons solaires à travers l'atmosphère terrestre de rendu existante
   (`atmosphere::EARTH`, coefficients Rayleigh, Mie, ozone de [HIL20], [rendu-photometrie.md § 1.1](rendu-photometrie.md#11-modèle)),
   avec réfraction par un indice `n(h) − 1 ∝ exp(−h/H)` (indice au sol et échelle : **à sourcer** par render-dev, ex. formule
   d'Edlén) et un sol opaque, intégration sur tout le limbe (anneau d'atmosphère vu depuis la Lune), disque solaire étendu.
2. À l'exécution : dans l'ombre géométrique de la Terre agrandie (§ 1.3), éclairement = `F × E☉ + E_umbra(q)`, aucun lancer de
   rayons en ligne. Nuages et aérosols : un facteur de transmission global `T_aer` (paramètre de rendu), valeur par défaut choisie
   pour un Danjon L ≈ 2 à 3 (**à vérifier** contre les mesures de la source).
3. Validation : `TOL-76` (profil rendu contre profil de référence) ; critère produit d'EF-04b (5) (R > G > B, luminance > 0) vérifié
   sur la capture (b).

**Ombre de la Lune dans l'atmosphère terrestre** (EF-04b (6)) : la diffusion simple de l'atmosphère de rendu est pondérée par `F`
évaluée au point de diffusion (pas seulement au sol) ; l'ombre de la Lune assombrit donc la colonne d'air. Diffusion multiple dans
l'ombre (lumière venant de l'air éclairé hors de l'ombre) : approximation de [HIL20], erreur non chiffrée, consignée.

## 4. Références des cinq captures (D106, EF-04b (4), CA-123)

Instants en **TDB** (temps de la simulation ; TT − TDB < 2 ms). UTC pour le cadrage : `TDB − UTC = 69,18 s` en 2026 (ΔAT = 37 s,
[README](README.md#échelles-de-temps)) ; 1988 : 56,18 s (ΔAT = 24 s, table `LEAP_SECONDS`).

| # | Capture | Instant retenu (TDB) | Géométrie de référence | Source |
|---|---|---|---|---|
| (a) | Éclipse totale de Soleil, vue de l'espace | **2026-08-12 17:47:05** (maximum) | Totale, magnitude 1,039, gamma 0,8976, Saros 126 ; point du maximum 65°13′N, 25°13′W, durée 2 min 18 s ; bande : Groenland, Islande, Espagne ; contacts de l'ombre U1 16:57:54, U4 18:33:57 UT (avec ΔT = 83,8 s) | NASA GSFC (Espenak), tableau « Solar Eclipses 2021-2030 » (instant TD) et carte SE2026Aug12T (gamma, point, contacts ; carte ancienne : éphémérides Newcomb/ILE, ΔT prédit 83,8 s, d'où 17:47:07,5 TD, écart de 2,5 s au tableau) |
| (b) | Éclipse totale de Lune | **2026-03-03 11:34:52** (maximum) | Magnitude d'ombre 1,1507, de pénombre 2,1838, gamma −0,3765 ; rayons de l'ombre 0,6983°, de la pénombre 1,2361° (règle de Danjon) ; totalité 11:05:41 à 12:04:00 TD (U2 11:04:26, U3 12:02:45 UT avec ΔT = 75 s), durée 58 min 19 s | NASA GSFC (Espenak), carte LE2026Mar03T (VSOP87/ELP2000-85) ; tableau « Lunar Eclipses 2021-2030 » (11:34:52 TD) |
| (c) | Transit de l'ombre d'Io sur Jupiter | **2026-01-13 04:19** (milieu ; ±1 min, pas de calcul 1 min) | Ombre (axe, centre) sur le disque de 03:11 à 05:27 TDB **à Jupiter** ; au milieu, axe de l'ombre à 10 580 km (0,148 R_eq) du centre ; Jupiter à l'opposition le 2026-01-10, l'ombre est donc vue de la Terre tout près d'Io. Vu de la Terre (temps de lumière 2 112,7 s) : 03:45 à 06:01 UTC | Calcul astrophysicist (`io_shadow.py`) sur vecteurs Horizons (`jup365_merged` ; Soleil corrigé du temps de lumière ; ellipsoïde 71 492 / 66 854 km). Recoupement : astronomy.com, « The Sky Today on Monday, January 12 » (2026) : début du transit de l'ombre « about four minutes » après 10:40 P.M. EST, soit ~03:44 UTC, fin peu après minuit CST (~06:0x UTC) : accord ≤ 1 min (source secondaire). Les tables de l'université de Grenade (janvier 2026) donnent les mêmes durées avec 61 min de plus (heure CET probable, **non vérifié**) |
| (d) | Saturne et ombres des anneaux | **2026-07-01 00:00:00** | Soleil à −6,29° du plan des anneaux (face sud éclairée), Terre à −9,01°, Saturne à 9,4628 au du Soleil ; ombre des anneaux sur l'hémisphère sud, ombre de Saturne sur les anneaux visible depuis un point éloigné de la direction du Soleil (angle de phase ≥ ~30°, possible seulement depuis l'espace) | Calcul astrophysicist (`geom.py`) : pôle IAU 2015 de Saturne, vecteurs Horizons (DE441, `sat441l`). Cohérent avec 3,58° au 2026-01-01 ([constantes.md](constantes.md#photométrie-du-rendu-r2)) ; élévation croissante depuis l'équinoxe de Saturne de 2025 |
| (e) | Pluton–Charon | **Recommandé : 1988-01-07 01:20** (ombre de Charon centrée sur Pluton, axe à 58 km du centre ; ombre sur Pluton de 00:00 à 02:50 TDB, pas de 10 min) | Soleil à 0,15° du plan orbital de Charon : saison des événements mutuels 1985-1990 (Tholen, Buie & Binzel 1987, prédictions pour 1987 ; rapports Binzel, NASA NTRS : fin de saison en 1990) ; barycentre hors de Pluton visible | Calcul astrophysicist (`geom.py`) sur vecteurs Horizons `plu060_merged`. **Recoupement de cet événement précis : NON VÉRIFIÉ** (tables de 1988 non relues). **Variante** : 2026-01-01 00:00 TDB, aucune ombre mutuelle possible (Soleil à 59,8° du plan de Charon) ; choix final au PO |

Cadrage suggéré (indicatif, CA-123 le fixe) : (a) caméra sur la ligne Soleil–Terre côté Soleil à ~1,5 × 10⁶ km (géométrie de
DSCOVR), Terre entière dans le champ ; (b) caméra près de la Terre, Lune entière ; (c) caméra à ~3 × 10⁶ km de Jupiter, côté Soleil
décalé de 20° ; (d) caméra à angle de phase ~60°, au-dessus de la face sud ; (e) caméra à ~10⁵ km, Pluton et Charon dans le champ.
Pour (c) et (e), les instants viennent d'Horizons : Pandora, partie de T0 = 2026-01-01 (resp. 1988-01-01), y arrive à l'écart de
`TOL-63` près (Io à + 12 jours : quelques km, soit < 1 s ; Charon à + 6 jours : < 1 km).

## 5. Événements de contrôle D103 (EF-04 (2), CA-104)

**T0 = 2026-01-01 00:00 TDB** (T0 du banc ENF-06). Instants de référence : **calculés par le même algorithme** sur la trajectoire
Horizons et sur la trajectoire Pandora (CA-104) ; les instants NASA ci-dessous servent de contrôle de l'algorithme (`TOL-75`), pas de
référence de `TOL-64`.

| Événement | Définition géométrique | Contrôle externe |
|---|---|---|
| Éclipse totale de Lune du 2036-02-11 | Maximum (distance minimale de la Lune à l'axe de l'ombre, temps de lumière § 2) et contacts U1 à U4 avec l'ombre agrandie (§ 1.3) | NASA « Lunar Eclipses 2031-2040 » : maximum 22:13:06 TD, totale, magnitude 1,299, totalité 1 h 14 min |
| Éclipse totale de Soleil du 2035-09-02 | Maximum (distance minimale de l'axe de l'ombre de la Lune au centre de la Terre) | NASA « Solar Eclipses 2031-2040 » : 01:56:46 TD, totale, magnitude 1,032 |
| Transits d'ombre galiléens | Pour Io, Europe, Ganymède, Callisto : les deux premières entrées et sorties de l'ombre (axe de l'ombre sur le limbe de l'ellipsoïde de Jupiter) après 2036-01-01 00:00 TDB ; si l'ombre de Callisto manque Jupiter (hors saison), entrée et sortie de Callisto dans l'ombre de Jupiter | Aucun (calcul Horizons, méthode de `io_shadow.py`) |

Seuils : `TOL-64` (±60 s), `TOL-65` (±120 s). Second T0 facultatif : 1976-01-01 (éclipses de Lune du 1986-04-24 et du 1986-10-17 ;
**dates à vérifier** dans le tableau NASA 1981-1990 avant usage).

## 6. Ce que le modèle ignore

Lumière renvoyée par les géantes et par les anneaux (D101), diffusion de la lumière dans l'ombre de la Terre autre que le profil
pré-calculé, réfraction des autres atmosphères, pénombre colorée (loi grise), épaisseur des anneaux, temps de lumière vers la
caméra, aberration (sans objet pour l'éclairement).
