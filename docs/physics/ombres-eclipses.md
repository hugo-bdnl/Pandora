# Ombres et éclipses (EF-04b, D101, D104, D106)

_Version : 2026-11-23 ; 2026-11-25 (revue CA-99 : assombrissement centre-bord sourcé, § 1.2 ; Callisto, § 5) ; 2026-12-02 (lot 1e : temps de lumière, § 2) ; 2026-12-03 (revue du lot 2b : évaluation et domaine de l'ellipsoïde, § 1.3 ; 48 rayons, sources et validité de la transmission, § 1.4 ; § 4 (d) corrigé, ombre des anneaux au NORD) ; 2026-12-15 (lot 2e : récepteur pris au centre, mouvement de la surface, § 2) ; 2026-12-22 (lot 4d : `T_aer` calé, § 3 ; événement Pluton–Charon recoupé, cadrages et contrôles, § 4). Propriétaire : `astrophysicist`. Fidélité « M2 + Lune cuivrée » (D101). Tolérances : `TOL-64`, `TOL-65`,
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

Loi polynomiale `I(μ)/I(1) = a₀ + a₁ μ + a₂ μ²` : **`a₀ = 0,29462`, `a₁ = 0,98032`, `a₂ = −0,27494`** à λ = 552,200 nm
(Pierce, A. K., Slaughter, C. D. 1977, « Solar Limb Darkening. I: λλ(3033-7297) », Solar Physics 51:25-41,
doi:10.1007/BF00240442, éq. 10 et Table III, ligne 5522,00 Å, relues sur le scan ADS le 2026-11-25 ; [constantes.md](constantes.md#photométrie-du-rendu-r2)).
Contrôles : `a₀ + a₁ + a₂ = 1,00000` ; intensité moyenne du disque `2 (a₀/2 + a₁/3 + a₂/4) = 0,81070` de l'intensité centrale.
Domaine : les auteurs jugent leurs polynômes d'ordre 5 (Table IV) fiables jusqu'à `μ = 0,1` ; le quadratique a des résidus
systématiques en `μ` (leur Fig. 6). Écart du quadratique au polynôme d'ordre 5 de la même ligne (`A`…`F` = 0,24092 ; 1,61047 ;
−2,79815 ; 4,46819 ; −3,75831 ; 1,23687) : ≤ 0,012 de `I(1)` pour `μ ≥ 0,1`, 0,054 au bord (`μ = 0`) ; effet sur `F` : ≤ 9,1 × 10⁻⁴
(annulaire centrale, forme fermée). Le quadratique est retenu pour sa forme fermée (référence de `TOL-70`). Loi grise (même loi
pour R, G, B) : `[proposition astrophysicist]`. Lois par longueur d'onde : Pierce & Slaughter 1977 (Tables III et IV, 303 à
730 nm) ou Neckel & Labs 1994, Solar Physics 153:91, doi:10.1007/BF00712494 (polynômes d'ordre 5, 303 à 1 099 nm ; **coefficients
non relus**, article inaccessible le 2026-11-25) ; à adopter si render-dev veut une pénombre colorée.

**Changement du 2026-11-25 (revue CA-99) et effet.** Les coefficients précédents (0,30 / 0,93 / −0,23, attribués à Cox 2000,
*Allen's Astrophysical Quantities*, lus sur Wikipédia, **jamais vérifiés**) sont remplacés. Calcul (script de session `limb.py`) :
profil `|ΔI/I(1)|` ≤ 0,0087 (maximum en `μ` = 0,56) ; intensité moyenne du disque 0,80500 → 0,81070 (+ 0,71 %) ; fraction reçue
`F` : `|ΔF|` ≤ 1,6 × 10⁻³ (maximum en éclipse annulaire centrale, rayon apparent de l'occultant ~0,6 R☉ ; 1,4 × 10⁻³ à 0,5 R☉,
≤ 8 × 10⁻⁴ pour un occultant de 0,9 à 1,2 R☉, cas Lune–Soleil). Conséquences : (1) `TOL-70` (a) et (b) comparent le modèle à une
référence **avec la même loi** : ils ne dépendent pas de la valeur des coefficients, **à condition** que le modèle CPU, le shader et
la référence utilisent les mêmes ; un mélange ancien/nouveau échoue (`1,6 × 10⁻³` > `10⁻⁴`).
(2) Le lot 2a (fusionné) lit la constante `SUN_LIMB_DARKENING` de `crates/render/src/photometry.rs` côté CPU (`shadows/disc.rs`,
`shadows/umbra.rs`, donc aussi le profil de la Lune cuivrée) ; les valeurs sont **écrites en dur** ailleurs, à changer ensemble :
`shaders/shadows/shadow.part.wgsl` (`SH_A0`, `SH_A1`, `SH_A2` **et `SH_TOTAL`** = `a₀/2 + a₁/3 + a₂/4`, de 0,4025 à 0,405350),
`shaders/planet/sphere.wgsl` (luminance du disque solaire), et deux tests qui figent l'ancienne loi (`shadows/disc.rs:267`,
`0,805` à 10⁻³ près : échouerait de 5,7 × 10⁻³ ; `shadows/tests.rs:394`, `0,4025` à 10⁻¹² près) ; corriger aussi le commentaire de
source de `photometry.rs`. Puis rejouer `TOL-70` et `TOL-76`. Effet visible : nul (≤ 0,9 % sur le disque, ≤ 0,16 % sur la
fraction reçue) ; si la luminance du disque est normalisée par l'intensité moyenne, le centre baisse de 0,7 %.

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

**Évaluation retenue (lot 2b, `crates/render/src/shadows/ellipsoid.rs`, miroir `shadow.part.wgsl` ; revue astrophysicist du
2026-12-03).** Vu de `x`, le disque solaire est ramené au plan tangent à la direction du Soleil (projection gnomonique, exacte pour le
cône solaire), en coordonnées `p` exprimées en rayons solaires apparents ; l'affinité ellipsoïde → sphère donne la région masquée
comme une conique `q(p) = q₀ + g·p + ½ pᵀHp > 0`. Trois régimes :

1. **Bornes exactes** de `q` sur `|p| ≤ 1` : `F = 1` ou `F = 0`, sans erreur.
2. **Grand occultant** (taille apparente `R_o` ≳ 10 rayons solaires ; pénombre de Saturne sur ses anneaux : `R_o` de 10² à 10³) :
   la frontière de la conique est remplacée par son **cercle osculateur** au point le plus proche du centre du Soleil, puis `F` est la
   fonction de deux disques du lot 2a. Erreur de forme estimée `~ 5 × 10⁻³ / R_o²` du flux (render-dev).
3. **Centre de la silhouette dans le disque** (éclipse annulaire) : intégrale du flux sur l'ellipse, en polaire autour de son centre,
   intégrale radiale **exacte** (forme fermée de § 1.2), trapèze à 64 secteurs en angle (périodique).

Mesuré (`TOL-70` (a), quadrature de rayons 4 096 × 4 096, `measurements/e12-2b/README.md`) : pénombre ≤ 3,0 × 10⁻⁵ (7 points, Soleil
à −26,7°, −6,29° et +3,58° du plan), annulaire ≤ 9,2 × 10⁻⁶ (`R_o` = 0,3 à 0,8).

**Domaine non couvert à 10⁻⁴** : silhouette de `R_o` ~0,5 à ~8 rayons solaires **dont le centre est hors du disque** (recouvrement
partiel par un bord). Le cercle osculateur y sort de son domaine ; render-dev mesure (Saturne) 2 à 3 × 10⁻⁴ à `R_o` = 4 à 6 et
3,5 à 5,7 × 10⁻³ pour `R_o` = 0,5 à 2,5, centre à 1,5 rayon solaire. Contrôle astrophysicist
(`tools/physics-lab/e12_2b_osculating_domain.py` : ellipse plane, intégrale radiale exacte, 6 000 secteurs, 3 orientations) :
**l'erreur est proportionnelle à l'aplatissement de la silhouette** ; Saturne (`c/a` = 0,902) 1,4 × 10⁻³ à `R_o` = 1,5, 7 × 10⁻⁵ à
4,1 ; Jupiter (0,935) 6,4 × 10⁻⁵ à 3,5 ; **Terre** (0,99665) **2,1 × 10⁻⁶ à `R_o` = 3,6**. Mes valeurs pour Saturne sont 4 à 14 fois
plus petites que celles de render-dev (référence 1 024² bruitée, orientations, conique en perspective : non tranché, sans effet sur
le verdict). Corps concernés :

- **Saturne (lot 2b)** : aucun corps simulé. Titan voit Saturne à `R_o` ≈ 100 ; Hypérion, Japet et Phœbé, seules lunes assez
  lointaines (`R_o` ≈ 9 pour Phœbé), sont abandonnées ([lunes § 2](lunes-et-aplatissement.md#2-ce-qui-est-simulé)). Les lunes
  des lots 2c et 2e voient leur planète à `R_o` ≥ 30 (Galiléennes ≥ 42, Uranus et Neptune ≥ 100, Charon derrière Pluton, sphère).
- **La Lune dans la pénombre de la Terre** (`R_o` ≈ 3,4 à 3,9, Terre agrandie de 1/85) **est dans ce domaine** dès que la Terre
  sera un occultant ellipsoïdal (lot 2c) : écart attendu ~2 × 10⁻⁶. **Condition** : le lot 2c ajoute à `TOL-70` (a) un point de
  pénombre Terre–Lune avec la Terre ellipsoïde.
- **Corps créés par l'utilisateur** à 10⁷–10⁸ km derrière Saturne : accepté hors tolérance, écart ≤ 5,7 × 10⁻³ du flux
  (≈ 1,5 niveau de 255 en tons moyens).

### 1.4 Anneaux de Saturne

Transmission d'une traversée du plan des anneaux au rayon `r` : `T = exp(−τ_n(r)/|μ₀|)`, `μ₀` = cosinus de l'angle entre le rayon
et la normale aux anneaux (`|μ₀| = |sin B|`, B = élévation du rayon sur le plan). `τ_n(r)` : profondeur optique normale de la bande
livrée ([constantes.md § Photométrie](constantes.md#photométrie-du-rendu-r2), [rendu-photometrie.md](rendu-photometrie.md)) ; même
`τ_n` pour l'ombre des anneaux sur Saturne et pour la photométrie des anneaux. Ombre de Saturne sur les anneaux : un point du plan
des anneaux est un `x` comme un autre (§ 1.1, Saturne ellipsoïde). Lumière diffusée par les anneaux vers le globe et lumière
renvoyée par Saturne : **différées** (D101). Domaine : couche mince ; à `|μ₀|` → 0 (équinoxe), `T` → 0 et l'épaisseur réelle des
anneaux (non modélisée) domine.

**Évaluation retenue (lot 2b, `crates/render/src/rings/shadow.rs`, miroir `ring_shadow.part.wgsl`).** `F` est la moyenne de `T`
sur **48 rayons** vers le disque solaire, disposés en **tournesol** (angle d'or) et pondérés par l'assombrissement centre-bord
(§ 1.2) ; chaque rayon traverse le plan au rayon `r` et `τ_n(r)` est lu sur la bande livrée comme dans `rings.wgsl` (τ par zone ×
`α_tex/⟨α_tex⟩`, [rendu-photometrie.md § 2.2](rendu-photometrie.md)). Un rayon pèse au plus `1/(48 × 0,81070)` = 0,0257. Contre une
quadrature de 2 048 × 2 048 rayons, avec la bande livrée : 1,05 × 10⁻³ hors des bords (48 rayons échantillonnent le détail de la
bande à l'échelle du texel, 25 à 35 texels dans l'empreinte du Soleil ; accepté, `TOL-77` (e) 2,5 × 10⁻³ ; 96 rayons doubleraient le
coût, 0,78 → ~1,5 ms au pire, pour un gain non visible) ; 7,7 × 10⁻³ dans la bande ; pour un bord opaque → transparent rectiligne,
**3,3 à 5,9 × 10⁻² selon l'orientation du bord** sur le disque (2,3 poids de rayon au pire, `tools/physics-lab/e12_2b_tournesol_orientation.py`).
**Base du tournesol** (`70d6464`) : liée au plan des anneaux, `e₁ = n × ŝ`, `e₂ = ŝ × e₁` (repli sur une base fixe si `n × ŝ` ≈ 0,
Soleil au pôle des anneaux, impossible pour Saturne, |B′| ≤ 27°). Le motif est arbitraire mais **indépendant du repère et de la caméra**
(une base liée au repère de calcul le faisait tourner de 90° entre GPU et CPU). Pas de biais d'orientation notable : l'erreur dans la
bande varie de 3,3 à 5,9 × 10⁻² sans direction privilégiée, et 0° (bord parallèle à `e₁`, cas du méridien subsolaire) donne 4,3 × 10⁻².
Seul biais systématique : le barycentre pondéré des 48 rayons est à 5,0 × 10⁻³ rayon solaire du centre, ce qui décale le milieu de la
pénombre d'un bord de 5 × 10⁻³ fois sa demi-largeur (~25 m pour 10 km), négligeable où le disque solaire, vu du point du
globe, est coupé par la projection d'un bord d'anneau (pénombre propre du bord, ~10 km au sol). Accepté (`TOL-77` (e)) : ~1 poids
de rayon, ≤ ~8 niveaux de 255 sur ~5 px à 2 km/px, 0,1 px à l'échelle du disque entier ; l'incertitude de position des bords de la
bande de texture (résidus ≤ 1 795 km en `r`, `rings/mod.rs`) déplace les bords de l'ombre sur le globe de `Δr tan|B′| / cos φ`,
~200 km à |B′| = 6,3°, vingt fois la largeur de la bande.

**Sources et validité de `T = exp(−τ_n/|μ₀|)`.** Loi de Beer–Lambert sur le trajet oblique d'une couche « classique » (particules
réparties au hasard, couche mince devant les échelles horizontales). C'est la définition même de la profondeur optique normale
mesurée en occultation (`τ_n = −|μ| ln(I/I₀)`) et le facteur `exp(−τ/μ₀)` de [CFM18] éq. 3.5/3.6 (`data/sources.json` id 20), déjà
retenu pour la photométrie des anneaux : ombre et photométrie sont cohérentes par construction, avec le même `τ_n(r)`. Ignoré :
(1) l'épaisseur verticale (bords d'ombre décalés de `h / tan|B′|`, ~100 m pour `h` ~ 10 m à 6°, **`h` NON VÉRIFIÉ** ; domine près de
l'équinoxe) ; (2) les sillages gravitationnels de A et B, qui rendent le τ apparent dépendant de l'azimut du trajet (ampleur **NON
VÉRIFIÉE** ici) ; (3) la lumière diffractée et diffusée vers l'avant dans l'ombre (D101, différée). Sensibilité au 2026-07-01
(|B′| = 6,28°, `μ₀` = 0,1095) : B (τ = 2) `T` = 1,2 × 10⁻⁸, A (0,438) 0,018, C (0,082) 0,47 ; seuls C et la division de Cassini
donnent une ombre partielle, avec `ΔT/T = −Δτ/μ₀` (0,01 sur τ_C : 9 % sur `T`). Le profil τ(r) est celui de la bande de texture
ajustée par zone (R2), dans les plages Voyager du NSSDC ; un profil d'occultation (Cassini UVIS/VIMS) n'est pas exigé pour E1.2.

### 1.5 Validation

`TOL-70` : 5 points au moins (pleine lumière, pleine ombre, deux pénombres, annulaire centrale) contre la référence (§ 1.2, forme
fermée, ou quadrature f64 à 4 096 anneaux × 4 096 secteurs), mêmes points derrière un ellipsoïde (Saturne) ; `TOL-77` anneaux.

## 2. Temps de lumière (EF-04b (3))

Dans le repère barycentrique (repère de la simulation), la lumière va en ligne droite ; aucune aberration n'intervient pour
savoir si un **autre** corps cache le Soleil en un point (l'aberration n'apparaît qu'en changeant de repère vers un observateur en
mouvement). Le mouvement de la surface éclairée elle-même donne un effet d'ordre `v/c` sur l'ombrage propre, négligé (« Rendu »).

- Récepteur `x` à `t` (position géométrique à `t`).
- Soleil : `r☉(t − τ☉)`, `τ☉ = |x − r☉(t − τ☉)|/c` ; occultant j : `r_j(t − τ_j)`, `τ_j = |x − r_j(t − τ_j)|/c`.
- **Résolution (précisée le 2026-12-02, lot 1e)** : `τ₀ = |x − r(t)|/c` est le point de départ, **pas** une itération ; on applique
  ensuite **2 fois** `τ_k = |x − r(t − τ_{k−1})|/c`, puis la position est lue à `t − τ₂` (couple instant–position cohérent). La
  contraction de l'application vaut `|n·v_j|/c ≤ v_j/c`, avec `v_j` la vitesse **barycentrique** du corps lu (le récepteur est fixé à
  `t`, sa vitesse n'intervient pas) et `n` la direction récepteur–corps. Erreur : `|τ_k − τ| ≤ (v_j/c)^{k+1} τ`. Pour les corps de la
  scène, `v_j/c ≤ 2 × 10⁻⁴` (Mercure : 47,6 km/s le 2026-01-31, Horizons ; ~59 km/s au périhélie, **NON VÉRIFIÉ**), d'où `|τ₂ − τ| ≤ 8 × 10⁻¹² τ`,
  soit `≤ 1,4 × 10⁻⁷ s` pour `τ ≤ 1,8 × 10⁴ s` (Mercure–Pluton). Une seule application donne `(v/c)² τ ≤ 4 × 10⁻⁸ τ`, jusqu'à
  `7 × 10⁻⁴ s` : hors `TOL-71`. L'ancien texte (« 2 itérations, ≤ 10⁻⁸ τ ») supposait `v/c ≤ 10⁻⁴` (faux pour Mercure et Vénus) ;
  la lecture correcte est « `τ₀` puis 2 applications », celle du code (`crates/world/src/light_time.rs`, `LIGHT_TIME_ITERATIONS`).
  Mesures (2026-12-02) : scène à 26 corps, 650 paires, `t` = T0 + 30 j (2026-01-31 TDB) : 2 applications, pire `|Δτ|` = 3,5 × 10⁻⁸ s ;
  1 application, 318 paires hors `TOL-71`, pire 2,3 × 10⁻⁴ s. Reproduction indépendante (Horizons, mêmes instant et paires
  Soleil, planètes, Lune, Galiléennes, Pluton, mouvement uniforme sur `τ`) : pire paire **Mercure vu d'Uranus**, 2,281 × 10⁻⁴ s
  (1 application) et 3,497 × 10⁻⁸ s (2 applications) ; `n·v/c` = 1,3 × 10⁻⁴ pour cette paire.
- Positions retardées lues sur les polynômes (global ou sous-système) qui contiennent l'instant retardé ; l'anneau des polynômes doit
  couvrir `t − 0,1 j` (temps de lumière Soleil–Pluton ≤ 7 h).
- **Instant retardé illisible** : si `t − τ` précède `earliest_readable_tdb_s` (juste après un événement massif, la sortie dense
  d'avant la coupe est abandonnée, ADR-0021/0022 ; ou avant le début de la scène), la lecture est une **erreur**, jamais une valeur
  approchée en silence. La valeur physiquement juste existe (la lumière est partie de l'état d'**avant** l'événement) mais n'est plus
  lisible. Repli de l'appelant, au plus pendant `τ` après `t_e` : position géométrique à `t` (erreur `v_j τ_j` : Soleil vu de Jupiter
  ~34 km, soit 4 × 10⁻⁸ rad, ombre d'Io déplacée de ~1,5 cm ; lune occultante, 5 à 130 km pendant ≤ 6 s) ou image précédente ; le
  repli est consigné, jamais muet. Cas limite : un événement qui **déplace** le Soleil (EF-22) ; le repli montre le nouvel éclairement
  `τ☉` trop tôt (≤ 5,5 h pour Pluton, estimation) : approximation acceptée, documentée.
- **Domaine de `TOL-71`** : récepteur = tout point (centre ou surface) d'un corps de la scène, position géométrique à `t` ; source =
  le Soleil ; occultants = tout corps massif lu par la vue, y compris les membres d'un sous-système (lus sur l'anneau du système).
  `TOL-71` porte sur l'**erreur numérique** du point fixe (contre la solution itérée à convergence, même équation), pas sur le modèle.
- **Ce que le modèle ignore** : retard de Shapiro (`2GM☉/c³` = 9,85 × 10⁻⁶ s, fois un logarithme de 1 à ~15 : ≤ ~1,5 × 10⁻⁴ s pour
  un rayon rasant le Soleil, soit ≤ ~10 m sur la position de Mercure ; < 10⁻⁸ s et < 1 mm pour une paire planète–lune ; estimation),
  réfraction atmosphérique (sauf § 3), aberration du récepteur (sans objet pour l'occultation par un autre corps ;
  `v/c` sur l'ombrage propre, voir « Rendu »).
- **Ordres de grandeur, corrigés le 2026-12-02** : le décalage de l'occultant sans retard est `|r_j(t) − r_j(t − τ_j)| ≈ |v_j| τ_j`,
  avec `v_j` **barycentrique** = vitesse de la planète + vitesse planétocentrique de la lune (dans le repère de la planète, c'est
  l'aberration de la lumière solaire, `v_planète/c`, plus le mouvement propre de la lune). Il dépend donc de la **phase** :
  `|v_P − v_m| τ ≤ décalage ≤ (v_P + v_m) τ`. Le déplacement de l'ombre sur le récepteur est la composante perpendiculaire à la
  direction du Soleil. Mesure de CA-122 (contrôle négatif, récepteur = point de Jupiter tourné vers Io, T0 + 30 j) : Io 9,8 km,
  Europe 61 km, Ganymède 75 km, Callisto 92 km ; reproduit sur Horizons (DE441 + JUP365) à 9,74 / 61,4 / 75,3 / 92,3 km
  (`|v|` barycentrique 8,3 / 25,9 / 20,9 / 15,1 km/s ; `v_Jupiter` = 13,0 km/s). Bornes de phase au même instant : Io 5 à 35 km,
  Europe 2 à 64 km, Ganymède 8 à 86 km, Callisto 29 à 130 km. **Pendant un transit d'ombre** (lune entre le Soleil et la planète),
  la vitesse planétocentrique d'une lune prograde s'oppose à celle de la planète : on est près de la borne **basse** (Europe : ~2 km,
  peut descendre sous 1 km selon la phase orbitale de Jupiter et l'inclinaison ; à vérifier sur la date d'un test). Éclipse d'une lune
  par sa planète (récepteur = lune, occultant = planète) : `v_P · a/c`, Io ~18 km (estimation). Lune vue de la Terre : **~37 km**
  (Horizons, même instant : `τ` = 1,20 s depuis le point sublunaire, `|v|` = 31,2 km/s ; l'ancienne valeur « ~1,3 km » oubliait la
  vitesse orbitale de la Terre) ; c'est l'ordre de l'aberration annuelle (20,5″) que les calculs d'éclipse appliquent au Soleil.
  Soleil : `v☉ τ☉` ~34 km à 5,2 au, sans effet sur la direction (4 × 10⁻⁸ rad). Le contrôle négatif exige une géométrie où
  `|v_j| τ_j ≫ 1 m`, à vérifier sur l'instant choisi (vrai pour les quatre Galiléennes à T0 + 30 j).
- **Rendu** : la caméra montre les positions géométriques à `t` (pas de temps de lumière caméra–objet) ; seul l'éclairement est
  retardé. Choix explicite, sans effet sur les captures (cadrage à `t`). Le récepteur est lui aussi géométrique à `t` : c'est le
  point éclairé à l'instant affiché, ce qui est exact dans le repère barycentrique.
- **Rendu, récepteur pris au centre (lot 2e, 2026-12-15 ; approximation acceptée)** : un seul jeu de positions retardées par corps
  récepteur, calculé pour son **centre**, sert à tous ses points. `τ` est faux d'au plus `R/c`, la position de l'occultant d'au plus
  `(v_j/c) R`, soit ≤ 0,05 px sur un disque de 1 000 px pour `v_j/c` = 10⁻⁴ (hors étirement au limbe). Calculé (vecteurs Horizons,
  récepteur sphérique, `tools/physics-lab/e12_2e_receiver_centre.py`), erreur transverse maximale **pendant un transit d'ombre** : Io 1,04 km,
  Europe 0,26, Ganymède 0,48, Callisto 0,99 (janvier-février 2026) ; Lune sur la Terre 0,27 (2026-08-12) et 0,56 (2035-09-02) ;
  Charon sur Pluton 0,025 (1988-01-07) ; Titan 1,07, Mimas 1,47 sur Saturne (2025). Étirée au sol par l'incidence rasante : ≤ 9,2 km
  (Io, au limbe), ≤ 0,07 px. La pénombre est au moins 30 fois plus large au même point (Mimas au limbe ; Io ≥ 80 fois, Lune
  ≥ 5 000 fois). `TOL-71` s'applique au récepteur **transmis** (le centre) : elle ne garantit pas 1 m en chaque point éclairé. Un
  récepteur de surface par paire ajouterait de la complexité pour un gain invisible : non retenu.
- **Rendu, ombrage propre** : `N·L` garde la direction géométrique du Soleil. Écart à la direction retardée : `v☉/c` ≤ 4,1 × 10⁻⁸ rad
  (calculé au 2026-01-31, `v☉` = 12,3 m/s). Effet distinct et plus grand : la surface avance pendant que la lumière arrive, la
  direction effective est `ŝ + v_récepteur/c` (l'aberration, vue du corps) : 1,0 × 10⁻⁴ rad pour la Terre, 4,3 × 10⁻⁵ pour Jupiter,
  1,6 × 10⁻⁴ pour Mercure (calculé, même date). Terminateur déplacé de 0,64 km (Terre) et 3,1 km (Jupiter), ≤ 0,08 px sur un disque
  de 1 000 px : négligé. Même effet, négligé aussi, pour les ombres mutuelles de Saturne et de ses anneaux, lues sans retard :
  ≤ ~4,4 km au bord extérieur de A (estimation, `v_⊥/c` = 3,2 × 10⁻⁵).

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
   pour un Danjon L ≈ 2 à 3 (0,12, calage ci-dessous).
3. Validation : `TOL-76` (profil rendu contre profil de référence) ; critère produit d'EF-04b (5) (R > G > B, luminance > 0) vérifié
   sur la capture (b).

**Calage de `T_aer`** (astrophysicist, 2026-12-22, lot 4d) : **`T_aer` = 0,12**, facteur **unique** pour les trois canaux
(`AEROSOL_TRANSMISSION`, `f64`, multiplie le poids R, V et B de la même façon). Degré de Danjon visé : L ≈ 2,5 à 3. Statut :
**calé sur des mesures publiées**, à un facteur ~1,5 près. Script : `tools/physics-lab/e12_4d_t_aer_calibration.py` (réplique du
profil de `umbra.rs`).

- **Profil clair, premier contrôle externe.** À `T_aer` = 1 le modèle donne `e_R(0)` = 8,8 × 10⁻⁴ (680 nm) ; la courbe théorique
  « atmosphère gazeuse » de [UMK11] (fig. 2, 677 nm) vaut ~8,7 × 10⁻⁴ au centre (lue sur la figure, ± 5 %). Géométrie et réfraction
  du modèle sont donc cohérentes avec un calcul indépendant.
- **Ancre 1, photométrie.** Chute de magnitude de la Lune entière, pleine Lune → mi-totalité, contre la luminance intégrée du modèle
  (poids Rec. 709, albédo uniforme, `gamma` du catalogue d'Espenak) :

  | Éclipse | Chute mesurée (mag) | Source | Modèle, `T_aer` = 1 | `T_aer` déduit |
  |---|---|---|---|---|
  | 1990-02-09 | 9,6 ± 0,1 | [HSV08], Table 2 | 8,67 | 0,42 |
  | 2003-05-16 | 10,73 ± 0,07 | [SCH04], résumé | 8,68 | 0,15 |
  | 2004-10-28 | 10,61 ± 0,15 | [SCH04], résumé | 9,06 | 0,24 |
  | 2007-03-03 | 11,15 ± 0,35 | [HSV08], Table 2 | 8,99 | 0,14 |

  Moyenne géométrique 0,21, dispersion d'une éclipse à l'autre ×/÷ 1,7 (×/÷ 1,3 sur la moyenne) ; sans l'éclipse de 1990, isolée, 0,17 (L = 3 : 0,12). Recoupement au centre de l'ombre :
  [UMK11] mesure à 677 nm ~1,75 × 10⁻⁴ à 0,13° de l'axe (2011-06-15), soit 0,2 fois la courbe claire.
- **Ancre 2, modèle de Mallama** [MAL21], atmosphère claire : −2 à mi-éclipse le 2026-03-03 (appendice C, pas de 0,5 mag), pleine
  Lune −12,7, soit `T_aer` = 0,18 pour la limite claire.
- **Correspondance avec Danjon.** [STO04] (§ 3, d'après Keen 1983) : profondeur optique stratosphérique en excès 0,10 ou plus ; 0,04 ;
  0,02 ; 0,01 ; 0,00 pour L = 0 ; 1 ; 2 ; 3 ; 4. [KEE19] : une demi-magnitude sous la prédiction claire ↔ ~0,01, et moyenne 0,002 sur
  1996-2018 (fond des éclipses de 2003, 2004 et 2007 ; appliqué aussi, faute de mieux, à celle de 1990). D'où `T_aer` (ancre 1 / ancre 2) : L = 4 : 0,21 / 0,18 ; **L = 3 : 0,15 / 0,11 ;
  L = 2,5 : 0,12 / 0,09 ; L = 2 : 0,09 / 0,07**.

La valeur 0,12 correspond à L = 2,5 avec l'ancre 1 (L = 3 sans 1990) et à L ≈ 3,2 avec l'ancre 2 (0,1 mag au-dessus de L = 3, sous le
pas de 0,5 mag de [MAL21]). La plage admise, 0,07 à 0,15, est la réunion des deux ancres pour L = 2 à 3. À 0,12 : luminance au centre de l'ombre 2,5 × 10⁻⁵ de la Lune non éclipsée
(critère de [tolerances.md](tolerances.md#lunes-sous-systèmes-et-aplatissement-e12) : plage L = 2 à 3 = 1,4 à 3,0 × 10⁻⁵, **satisfait**) ;
Lune entière le 2026-03-03 : chute 11,1 mag, `m_V` ≈ −1,6. Contrôle absolu : 11,3 mag pour l'éclipse de 2007, soit
0,13 cd m⁻², contre 0,14 ± 0,04 mesuré par [HSV08].

- **Incertitude** : plage admise pour L = 2 à 3, 0,07 à 0,15 (−0,2 à +0,6 mag). **Sensibilité** : la luminance est proportionnelle
  à `T_aer` (0,01 de plus = +8 %, −0,09 mag) ; la teinte ne change pas. `TOL-76` est insensible à la valeur (rapport au même profil).
- **Limites du facteur unique.** L'extinction réelle dépend de l'altitude du rayon : à 677 nm, le rapport mesure / clair de [UMK11] passe
  de ~0,2 près de l'axe à ~1 vers 0,6° (`q` ≈ 0,8) ; un facteur constant calé au centre rend donc le **bord de l'ombre trop sombre**, jusqu'à
  ~5 à 8 fois. Il absorbe aussi l'écart entre la luminance Rec. 709 (canal R à 680 nm, 92 % de la luminance au centre) et la réponse
  visuelle V : ce n'est pas une transmission mesurée de l'atmosphère. Le canal B au centre (~3 × 10⁻⁹) est sous la lumière diffusée,
  ignorée ici : ~10⁻⁷ à 503 nm, notable sous 400-450 nm (García-Muñoz et Pallé 2011, **cités par** [UMK11]).
- **Exposition automatique** : pendant la totalité la Lune entière est dans l'ombre ; l'exposition compense l'essentiel de `T_aer`, qui se
  voit surtout par rapport aux étoiles et à l'arc terrestre. Consigner l'exposition de la capture (b) avec son cadrage.
- **NON VÉRIFIÉ** : texte de García-Muñoz et Pallé 2011 (non accessible) et de Keen 1983 (cité par [STO04] et [KEE19]) ; [SCH04] lu par
  le résumé seul (résultat de recherche) ; aucun degré de Danjon observé trouvé pour l'éclipse du 2026-03-03 ni pour celles de l'ancre 1.

Sources : [HSV08] Hernitschek, N., Schmidt, E., Vollmer, M. 2008, « Lunar eclipse photometry: absolute luminance measurements and
modeling », Applied Optics 47(34):H62-H71 (page Optica, Table 2) ; [SCH04] Schmude, R. W. 2004, Georgia J. of Science 62(2) ; [UMK11]
Ugolnikov, O. S., Maslov, I. A., Korotkiy, S. A. 2011, arXiv:1106.6178 ; [MAL21] Mallama, A. 2021, arXiv:2112.08966v3 ; [STO04] Stothers,
R. B. 2004, PASP 116:886-893, doi:10.1086/425537 ; [KEE19] Keen, R. A. 2019, affiche GMAC 2019 (NOAA GML, 41-Keen) ; `gamma` : NASA GSFC,
*Five Millennium Catalog of Lunar Eclipses* (LEcat5). Toutes consultées le 2026-12-22.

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
| (d) | Saturne et ombres des anneaux | **2026-07-01 00:00:00** | Soleil à −6,29° du plan des anneaux (face sud éclairée), Terre à −9,01°, Saturne à 9,4628 au du Soleil ; **ombre des anneaux sur l'hémisphère NORD** (corrigé le 2026-12-03, était « sud » : le Soleil étant au sud du plan, le rayon d'un point du globe vers le Soleil descend vers le plan et ne traverse les anneaux que depuis l'hémisphère nord ; au méridien subsolaire, bord intérieur de B à +3,3°, bord extérieur de A à +8,1° de latitude planétocentrique, `tools/physics-lab/e12_2b_ring_shadow_latitudes.py`), ombre de Saturne sur les anneaux visible depuis un point éloigné de la direction du Soleil (angle de phase ≥ ~30°, possible seulement depuis l'espace) | Calcul astrophysicist (`geom.py`) : pôle IAU 2015 de Saturne, vecteurs Horizons (DE441, `sat441l`). Cohérent avec 3,58° au 2026-01-01 ([constantes.md](constantes.md#photométrie-du-rendu-r2)) ; élévation croissante depuis l'équinoxe de Saturne de 2025. **Recoupement du 2026-12-03** : Horizons (`sat441l`, centre `500@399`, quantités 14 et 15, 2026-07-01 00:00 TT) donne les latitudes planétodétiques du point subsolaire −7,7068° et du point sous l'observateur −11,0252°, soit en planétocentrique (`tan φc = (c/a)² tan φd`, pck00011) **−6,284°** et **−9,008°** : accord ; latitude subsolaire négative de 2025-05 (+0,10° le 2025-05-01) à 2026-07 |
| (e) | Pluton–Charon | **Recommandé : 1988-01-07 01:20** (ombre de Charon centrée sur Pluton, axe à 58 km du centre ; ombre sur Pluton de 00:00 à 02:50 TDB, pas de 10 min) | Soleil à 0,15° du plan orbital de Charon : saison des événements mutuels 1985-1990 (Tholen, Buie & Binzel 1987, prédictions pour 1987 ; rapports Binzel, NASA NTRS : fin de saison en 1990) ; barycentre hors de Pluton visible | Calcul astrophysicist (`geom.py`) sur vecteurs Horizons `plu060_merged`. **Recoupé le 2026-12-22** (`tools/physics-lab/e12_4d_pluto_charon_1988.py`) avec Tholen, Buie & Swift 1987, AJ 94:1681, Table I, événement « Inf » (Charon et son ombre devant Pluton) du 1988-01-07, en UT vu de la Terre, précision annoncée 5 min : contact 1 (Charon) 03:02, contact 4 (**sortie de l'ombre**) 07:43. Horizons, avec 250,1 min de temps de lumière et TDB − UTC = 56 s : 03:01 et 07:45, **écarts −1 et +2 min** (rayons du projet ; +5 et −4 min avec les rayons de l'article, 1 122,7 et 600 km ; milieu à 0,5 min près). Maximum de lumière perdue : 05:17 contre 05:06, écart de 11 min, moins probant (maximum plat, dépendant de l'albédo supposé). Ombre centrée à 01:22 (50 km de l'axe), 2 min après l'instant retenu ; contacts extérieurs de l'ombre 23:08 (le 6) et 03:36. Une observation de cet événement précis n'a pas été cherchée dans les courbes de lumière publiées. **Variante**, non nécessaire : 2026-01-01 00:00 TDB, aucune ombre mutuelle possible (Soleil à 59,8° du plan de Charon) ; choix final au PO |

Cadrage suggéré (indicatif, CA-123 le fixe ; **(a), (d) et (e) corrigés le 2026-12-22**, calcul
`tools/physics-lab/e12_4d_framing_checks.py`) :

- (a) caméra à ~1,5 × 10⁶ km côté Soleil, **écartée de 5 à 15° de la ligne Soleil–Terre, vers le nord** (côté de l'ombre). **Pas sur la
  ligne même** (ancien texte) : la Lune, à 1,18 rayon terrestre du centre du disque et large de 0,36 rayon, y cache toute la tache d'ombre ;
- (b) caméra près de la Terre, côté Lune, Lune entière (diamètre 0,52° vu du centre de la Terre) ;
- (c) caméra à ~3 × 10⁶ km de Jupiter, côté Soleil, décalée de 20° ; pour garder Io dans le champ, viser entre les deux : Io est à
  2,3 rayons de Jupiter du centre du disque ;
- (d) angle de phase ~60°, **caméra à 20° ou plus au sud du plan des anneaux** : à 9°, les anneaux A et B cachent ~60 % de leur propre
  ombre sur le globe, à 15° ~20 %, à 20° rien ;
- (e) caméra à ~10⁵ km, **écartée de 10 à 20° de la direction du Soleil** : dans l'axe, Charon cache son ombre ; à 20°, Charon est à
  4,7° de Pluton.

Pour (c) et (e), les instants viennent d'Horizons : Pandora, partie de T0 = 2026-01-01 (resp. 1988-01-01), y arrive à l'écart de
`TOL-63` près (Io à + 12 jours : quelques km, soit < 1 s ; Charon à + 6 jours : < 1 km).

### 4.1 Ce qui doit être visible et vrai sur chaque image (contrôle CA-123)

Un point faux = capture non figée. Rayons en rayons apparents du corps ; calculs des deux scripts ci-dessus.

- **(a)** Terre presque pleine. Une tache sombre et petite **entre le Groenland et l'Islande** (65° N, 25° O), à 0,76-0,86 rayon du centre pour
  une caméra écartée de 15 à 5° vers le nord, allongée par la perspective (Soleil à 26° de hauteur à cet endroit). Autour, pénombre large et
  graduelle : ~17 % de l'hémisphère éclairé. Une seule tache, bord sans arête nette. Pôle nord éclairé (août). La Lune, si elle est dans
  le champ, est nettement hors du disque terrestre.
- **(b)** Lune entière, **sans aucune zone en lumière directe** (`q` de 0,14 à 0,89). Teinte rouge cuivré, R > V > B partout. Le disque
  n'est pas uniforme : le bord **nord-est** (30° à l'est du nord céleste, vers le centre de l'ombre) est le plus sombre et le plus rouge, le
  bord **sud-ouest** ~4 fois plus lumineux et plus orangé. Face visible habituelle (mers reconnaissables). Pas de bord d'ombre courbe
  visible sur le disque : ce serait une phase partielle.
- **(c)** Ombre d'Io : disque noir, rond, petit (rayon ~0,021 rayon de Jupiter, liseré de pénombre jusqu'à ~0,03), dans l'hémisphère **sud**
  (−7° de latitude planétocentrique), à ~0,38 rayon du centre du disque. Io hors du disque, du côté opposé à la direction où la caméra s'est
  écartée. Un terminateur étroit est visible (phase 20°). Une seule ombre d'Io ; l'ombre n'est pas teintée.
- **(d)** Anneaux vus par leur face **sud, éclairée**. Ombre des anneaux sur le globe : bande étroite dans l'hémisphère **nord**
  (B et A : de +3° à +13° selon le méridien ; l'anneau C, ténu, assombrit à peine sous cette bande), jamais au sud. Ombre du globe sur les anneaux, du côté opposé au Soleil : coupure nette, qui
  traverse B et A jusqu'au bord extérieur. Phase ~60° : globe gibbeux, terminateur visible. Globe aplati.
- **(e)** Ombre de Charon : disque noir à bord net (umbra 603 km, pénombre 609 km), de **la moitié du rayon de Pluton**, centrée près du
  point subsolaire, à ~0,2-0,4 rayon du centre du disque pour une caméra à 10-20°. Aucune lumière dans l'ombre. Charon entier, éclairé, hors
  du disque de Pluton, du côté du Soleil, de rayon ~0,6 rayon de Pluton (plus proche de la caméra). Pluton montre sa face
  **tournée vers Charon** (longitude ~1°) : Sputnik Planitia (« le cœur », 25° N, 175° E, Hamilton et al. 2016, Nature 540:97) est derrière et
  **ne doit pas être visible**. Le sud (au-delà de ~24-38° S) est la zone non cartographiée, gris neutre : lacune des données (D105), pas une ombre.

## 5. Événements de contrôle D103 (EF-04 (2), CA-104)

**T0 = 2026-01-01 00:00 TDB** (T0 du banc ENF-06). Instants de référence : **calculés par le même algorithme** sur la trajectoire
Horizons et sur la trajectoire Pandora (CA-104) ; les instants NASA ci-dessous servent de contrôle de l'algorithme (`TOL-75`), pas de
référence de `TOL-64`.

| Événement | Définition géométrique | Contrôle externe |
|---|---|---|
| Éclipse totale de Lune du 2036-02-11 | Maximum (distance minimale de la Lune à l'axe de l'ombre, temps de lumière § 2) et contacts U1 à U4 avec l'ombre agrandie (§ 1.3) | NASA « Lunar Eclipses 2031-2040 » : maximum 22:13:06 TD, totale, magnitude 1,299, totalité 1 h 14 min |
| Éclipse totale de Soleil du 2035-09-02 | Maximum (distance minimale de l'axe de l'ombre de la Lune au centre de la Terre) | NASA « Solar Eclipses 2031-2040 » : 01:56:46 TD, totale, magnitude 1,032 |
| Transits d'ombre galiléens | Io, Europe, Ganymède : les deux premières entrées et sorties de l'ombre (axe de l'ombre sur le limbe de l'ellipsoïde de Jupiter) après 2036-01-01 00:00 TDB. **Callisto** : les deux premières entrées et sorties après 2037-05-15 00:00 TDB (T0 + 11,4 ans), seule exception à « T0 + 10 ans » (§ 5.1) | Aucun (calcul Horizons, méthode de `io_shadow.py`) |

Seuils : `TOL-64` (±60 s), `TOL-65` (±120 s).

### 5.1 Transits galiléens : instants attendus et saison de Callisto (revue CA-99, 2026-11-25)

**Callisto n'a aucun événement en 2036.** En 2036, le Soleil est à 3,12° → 2,56° de l'équateur de Jupiter (latitude jovicentrique
du Soleil, pôle IAU de Jupiter) : l'ombre de Callisto passe au mieux à 1,31 `R_eq` du centre de Jupiter (métrique aplatie, axe
polaire étiré par `R_eq/R_pol`), et Callisto passe au mieux à 1,25 `R_eq` de l'axe de l'ombre de Jupiter : ni transit d'ombre ni
éclipse de Callisto. Le repli « Callisto dans l'ombre de Jupiter » de la version du 2026-11-23 était donc vide aussi. Saison
suivante (balayage 2036-01-01 à 2038-12-31, pas de 2 h, script de session `callisto_scan.py`, vecteurs Horizons `500@599`,
Callisto `jup365_merged`, Soleil DE441 corrigé du temps de lumière) : premières éclipses de Callisto par Jupiter le 2037-03-29
(rasante, 0,988 `R_eq`), premiers transits d'ombre le 2037-05-10 (rasant, 0,973 `R_eq`, Soleil à 2,16° de l'équateur) ; la saison
dure jusqu'au-delà de fin 2038 (Soleil dans le plan de l'équateur le 2038-10-28).

**Règle retenue pour Callisto** : deux premiers transits d'ombre de **paramètre d'impact ≤ 0,95** (`d_min/R_eq`, métrique
aplatie) après 2037-05-15 00:00 TDB ; le transit rasant du 2037-05-10 est exclu, ses contacts sont trop sensibles à l'écart
transverse (facteur `b/√(1 − b²)` = 4,1, ci-dessous) et à la définition du limbe. À T0 + 10 ans, Callisto est contrôlée en
position par `TOL-63` (exigence 950 km).

Instants de référence Horizons (méthode de `io_shadow.py` : axe de l'ombre contre l'ellipsoïde 71 492 / 66 854 km, Soleil corrigé
du temps de lumière, pas de 1 min ; **le banc les recalcule** à 0,1 s par la méthode de [validation.md](validation.md#événements-de-contrôle-d103-ca-104)) :

| Lune | Entrée (TDB) | Milieu | Sortie | Paramètre d'impact `b` (aplati) | `S = b/√(1 − b²)` |
|---|---|---|---|---|---|
| Io | 2036-01-01 17:29 | 18:33 | 19:38 | 0,35 | 0,37 |
| Io | 2036-01-03 11:58 | 13:02 | 14:07 | 0,35 | 0,37 |
| Europe | 2036-01-02 15:24 | 16:40 | 17:55 | 0,47 | 0,53 |
| Europe | 2036-01-06 04:42 | 05:57 | 07:13 | 0,47 | 0,53 |
| Ganymède | 2036-01-02 17:49 | 18:35 | 19:20 | 0,91 | 2,2 |
| Ganymède | 2036-01-09 21:50 | 22:35 | 23:21 | 0,91 | 2,2 |
| Callisto | 2037-05-27 04:20 | 05:23 | 06:27 | 0,93 | 2,6 |
| Callisto | 2037-06-12 22:19 | 23:30 | 2037-06-13 00:42 | 0,89 | 2,0 |

`b` : minimum de la distance aplatie sur le balayage au pas de 2 h (Io : 10 min), arrondi à 0,01 ; `S` : sensibilité d'un contact à
l'écart transverse (ci-dessous).

**Sensibilité d'un contact.** Pour une trajectoire rectiligne de vitesse `v` relative à l'occultant, de paramètre d'impact `b`
(en unités du rayon de contact `D`), un contact a lieu à `t_max ± √(D² − b²)/v`. Un écart de position le long de la trajectoire
`δs_∥` décale le contact de `δs_∥/v` ; un écart transverse `δs_⊥` (dans le plan du ciel vu du Soleil) de `S δs_⊥/v`,
`S = b/√(1 − (b/D)²)` en unités de `D`. Majorant pour un écart de norme `δs` d'orientation inconnue : `√(1 + S²) δs/v`. Le
maximum (milieu) ne dépend de `δs_⊥` qu'au second ordre. Attendu à + 10 ans (Pandora, B0 officiel, `TOL-63`) : Io 13,5 km × 1,07 /
17,3 km s⁻¹ = 0,8 s ; Europe 16,6 × 1,13 / 13,7 = 1,4 s ; Ganymède 7,5 × 2,4 / 10,9 = 1,7 s ; Callisto à + 11,4 ans (écart
extrapolé linéairement, 91,5 × 1,14 = 104 km) × 2,8 / 8,2 = 35 s ; seuil `TOL-65` 120 s, marge ≥ 3,4.
 Second T0 facultatif : 1976-01-01 (éclipses de Lune du 1986-04-24 et du 1986-10-17 ;
**dates à vérifier** dans le tableau NASA 1981-1990 avant usage).

## 6. Ce que le modèle ignore

Lumière renvoyée par les géantes et par les anneaux (D101), diffusion de la lumière dans l'ombre de la Terre autre que le profil
pré-calculé, réfraction des autres atmosphères, pénombre colorée (loi grise), épaisseur des anneaux, temps de lumière vers la
caméra, effet du mouvement de la surface sur l'ombrage propre (≤ 2 × 10⁻⁴ rad, § 2 « Rendu »).
