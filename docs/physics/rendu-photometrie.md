# Rendu physique : atmosphère, anneaux, point zéro photométrique (lot R2)

_Version : 2026-11-04 (astrophysicist, lot R2 de la spec 003 ; seconde passe : § 2.2 révisé, `TOL-46`, `TOL-47`). Tolérances : `TOL-43` à `TOL-47` dans
[tolerances.md](tolerances.md#rendu-r2) ; protocoles : [validation.md § Banc B6](validation.md#banc-b6--atmosphère-r2) ;
constantes et sources : [constantes.md § Photométrie du rendu](constantes.md#photométrie-du-rendu-r2)._

Ce fichier dit quelles grandeurs du rendu sont physiques, d'où viennent leurs valeurs, et ce que chaque modèle ignore.
Script de contrôle : `tools/physics-lab/r2_b6_reference_noise.py` (portage Python de la référence de B6).

## 1. Atmosphère : ce que B6 valide, et ce qu'il ne valide pas

### 1.1 Modèle

Transfert radiatif scalaire (sans polarisation), Soleil ponctuel, sans réfraction, atmosphère sphérique à couches,
trois canaux RVB traités comme trois longueurs d'onde. Rayleigh et Mie (Cornette-Shanks, g = 0,8) à profils
exponentiels, ozone absorbant en tente (centre 25 km, demi-largeur 15 km), sol lambertien. Coefficients de
[HIL20] relus dans `Application/SkyAtmosphereCommon.cpp` le 2026-11-04 : Rayleigh 0,005802 / 0,013558 / 0,033100 km⁻¹
(échelle 8 km), Mie diffusion 0,003996 et extinction 0,004440 km⁻¹ (échelle 1,2 km), ozone 0,000650 / 0,001881 /
0,000085 km⁻¹, couches d'ozone `{25 km ; h/15 − 2/3}` puis `{−h/15 + 8/3}` : identiques à `atmosphere::EARTH`. Écarts
de Pandora au dépôt, voulus : rayons 6371 / 6471 km (dépôt 6360 / 6460 km) et albédo du sol 0,294 (dépôt 0).

Ces coefficients sont une paramétrisation de rendu (intégrée par Hillaire sur le spectre), **pas** une atmosphère
standard mesurée : B6 valide la **résolution** de l'équation de transfert, pas le réalisme des coefficients.

### 1.2 Verdict sur la référence Monte-Carlo (`crates/render/src/atmosphere/reference.rs`)

**Confirmée comme vérité terrain de la diffusion multiple**, pour l'équation définie ci-dessus, sous les trois réserves
de la fin de ce paragraphe. Vérifications du 2026-11-04 :

| Point | Constat |
|---|---|
| Mêmes données | La référence lit `AtmosphereDef` (mêmes coefficients, profils, g, albédo du sol) : voulu, B6 compare deux solveurs de la même équation. Fonctions de phase : mêmes formules normalisées (`reference.rs:44-51`, `common.part.wgsl:46-54`) |
| Ordres de diffusion | Tous : la marche ne s'arrête qu'à l'échappement, à l'absorption (probabilité 1 − albédo de diffusion) ou à l'absorption au sol (1 − albédo). Pas de roulette russe biaisée, pas de troncature d'ordre. Couplage sol–atmosphère inclus (rebonds au sol suivis) |
| Estimateur | Suivi de Woodcock (majorant 1,05 × extinction maximale sur 0-100 km, valide car l'extinction est maximale au sol) avec estimation vers le Soleil à chaque collision réelle : poids `σ_s P T☉ / σ_t`, puis survie `σ_s/σ_t`. Échantillonneurs Rayleigh (rejet) et Cornette-Shanks (proposition Henyey-Greenstein, acceptation `(1+c²)/2`) exacts. Sans biais |
| Indépendance du code | Aucun code partagé avec les shaders : CPU f64, Monte-Carlo, contre GPU f32, tables (transmittance, diffusion multiple isotrope de Hillaire) et marche à 24-48 pas. Mode commun restant : les données d'entrée et les formules de phase (voulu) |
| Seul biais numérique | Transmittance solaire par 48 points milieu (`reference.rs:70-84`) : **≤ 0,35 %** (bleu, Soleil à z = 75-88°, point à 0,5 km), mesuré contre 20 000 points |
| Bruit à 60 000 chemins | Erreur-type relative de Y : 0,23 à 0,80 % pour les 11 premiers cas ; **3,5 % pour le limbe à 55 km** (R 7,7 %, V 4,4 %, B 3,7 %) : 0,2 à 1 % seulement des chemins y subissent une collision réelle |

Réserves :

1. **Limbe haut sous-échantillonné.** À 60 000 chemins, l'écart mesuré au limbe de 55 km (−4,6 % en Y) est à 1,3 σ du
   bruit de la référence : il ne mesure rien. Il faut ≥ 10⁶ chemins pour ce cas, 2 × 10⁶ recommandés (σ_Y ≈ 0,6 %, σ_R ≈ 1,3 %), ou un
   estimateur à majorant local. `TOL-44` impose la contrainte de bruit.
2. **Libellés des cas** (`b6_atmosphere.rs`) : le champ vertical de 90° borne le site à 45° ; `row_for_elevation_deg(60)`
   donne une ligne négative, saturée à 0 par `as u32` : le cas « site 60° » évalue **44,9°**. Les hauteurs tangentes
   réelles du limbe (ligne arrondie, 0,35°/px ≈ 14 km de hauteur tangente) sont **8,9 / 24,5 / 55,0 km**, pas 10 / 30 /
   60. La comparaison reste juste (la direction de la référence est recalculée depuis la ligne) ; seuls les libellés
   et la couverture en site sont faux.
3. **Point contre point.** La référence est évaluée dans la direction du centre du pixel : valable tant que le tampon
   HDR de B6 n'est ni multi-échantillonné ni filtré temporellement.

Comparaison à Bruneton (spec l. 68, catalogue B6) : Bruneton et Neyret discrétisent la même équation par ordres
successifs dans des tables 4D ; ils ont leurs propres erreurs de table et ne sont pas une vérité terrain. La
référence Monte-Carlo est plus stricte. Recommandation : remplacer « contre Bruneton » par « contre une référence
Monte-Carlo tous ordres » dans ces deux documents (à faire par leurs propriétaires).

### 1.3 Ce que mesure B6 (2026-11-04, reproduit)

Écarts rendu − référence, tous **négatifs** : −1,6 à −4,6 % en Y, jusqu'à −12,4 % dans le bleu (Soleil à z = 88°,
site 5°). Cause : l'approximation de diffusion multiple de [HIL20] (ordres ≥ 2 isotropes, série géométrique) sous-estime
la lumière diffusée plusieurs fois, d'autant plus que le trajet est optiquement épais (bleu, Soleil bas). C'est une
erreur de modèle, pas un bruit.

### 1.4 Sol vu à travers l'atmosphère : terme manquant

Le rendu calcule le sol comme `ρ/π · E☉ · μ☉ · T☉(sol) · T_vue + diffusion le long du rayon`
(`atmosphere.part.wgsl:146-156`, `planet/sphere.wgsl` : cosinus d'incidence seul). L'éclairement du sol **par le ciel**
n'y est pas. Décomposition par la référence (albédo 0,294, caméra à 400 km, `tools/physics-lab` du 2026-11-04,
erreur-type 0,5 à 1,6 %) :

| Soleil z | Visée au sol | Direct | Diffusion du trajet (ρ = 0) | Couplage sol–ciel | Couplage RVB |
|---|---|---|---|---|---|
| 30° | 0° | 0,75 | 0,13 | **0,13** | 0,07 / 0,13 / 0,24 |
| 30° | 60° | 0,61 | 0,25 | 0,13 | 0,08 / 0,14 / 0,22 |
| 60° | 0° | 0,68 | 0,16 | **0,16** | 0,09 / 0,16 / 0,28 |
| 60° | 60° | 0,45 | 0,42 | 0,13 | 0,09 / 0,13 / 0,18 |
| 80° | 0° | 0,45 | 0,31 | **0,24** | 0,16 / 0,25 / 0,34 |
| 80° | 60° | 0,11 | 0,76 | 0,13 | 0,14 / 0,13 / 0,13 |

(fractions de la luminance totale Y). La table de diffusion multiple de [HIL20] tient compte de l'albédo du sol dans la
lumière du trajet, donc une partie du couplage est déjà rendue ; l'éclairement du sol par le ciel ne l'est pas. Déficit
attendu du rendu actuel : **de l'ordre de 10 à 25 % en Y, jusqu'à ~ 35 % dans le bleu** (estimation, à mesurer par
`TOL-45`). Options : voir `TOL-45`.

## 2. Anneaux de Saturne

### 2.1 Données mesurées

[SF10] Table 5 (HST WFPC2, F555W ≈ V, ajustement log-linéaire des courbes de phase, I/F à α = 6°), relue dans le PDF
arXiv:1007.0349 le 2026-11-04. `B_eff` : élévation effective de l'anneau vue du Soleil et de la Terre (μ ≈ μ₀).

| `B_eff` | C (78-83 Mm) | B (100-107 Mm) | A (127-129 Mm) |
|---|---|---|---|
| 26,1° | 0,0412 | 0,4696 | 0,2924 |
| 23,6° | 0,0437 | 0,4650 | 0,2970 |
| 20,1° | 0,0480 | 0,4580 | 0,3072 |
| 15,4° | 0,0580 | 0,4477 | 0,3182 |
| 10,2° | 0,0765 | 0,4294 | 0,3342 |
| 4,5° | **0,1088** | **0,3665** | **0,3387** |

Pic d'opposition : I/F(0,5°) / I/F(6°) = 1,25-1,4 à 26,1°, 1,5-1,75 à 4,5° ([SF10] § III.1). Effet d'inclinaison de
l'anneau B : + 30 % de 4,5° à 26° pour α = 6° ; l'anneau A moyen a un effet négatif (sillages) ([SF10] résumé, § V.1).
Pas de mesure de la division de Cassini dans [SF10].

Élévation du Soleil sur les anneaux à T0 = 2026-01-01 TDB : **|B′| = 3,58°** (face sud), calculée le 2026-11-04 avec le
pôle IAU de Saturne (α₀ = 40,589°, δ₀ = 83,537°, déjà dans `crates/app/src/orientation.rs:47`) et les positions de
`measurements/r2/framing.txt`.

### 2.2 Loi recommandée : couche classique à diffusion simple

[CFM18] éq. 3.5 et 3.6 (d'après Chandrasekhar 1960), μ₀ et μ cosinus de l'incidence et de l'émergence comptés depuis la
normale aux anneaux, τ profondeur optique normale, ϖP(α) produit albédo de diffusion simple × fonction de phase :

- face éclairée : `I/F = ϖP(α) μ₀ / (4 (μ₀ + μ)) · [1 − exp(−τ (1/μ₀ + 1/μ))]`
- face non éclairée : `I/F = ϖP(α) μ₀ / (4 (μ₀ − μ)) · [exp(−τ/μ₀) − exp(−τ/μ)]` (limite μ → μ₀ :
  `ϖP τ exp(−τ/μ₀) / (4 μ₀)`)
- luminance : `L = (I/F) · E☉ / π` ; opacité vue de la caméra (fond masqué) : `1 − exp(−τ/μ)`.

Paramètres, ajustés sur la Table 5 de [SF10] (F555W, α = 6°, six élévations). **Révision du 2026-11-04 (seconde
passe)** : les valeurs sont les moyennes **par aire** (moyenne simple en u, non pondérée par l'alpha) sur la région de la
Table 5, **avec la bande de texture réelle** (`saturn_ring_alpha_4k.webp`) : l'I/F n'est pas linéaire en τ et τ(r) varie
dans une zone (effet de Jensen). Ajustement et contrôle : `tools/physics-lab/r2_rings_texture_fit.py`.

| Anneau (région) | ϖP(6°) | τ | ⟨Y_tex⟩ | ⟨α_tex⟩ | Résidu, 6 élévations 4,5°-26,1° | Origine |
|---|---|---|---|---|---|---|
| C (78-83 Mm) | **0,972** | **0,082** | 0,0233 | 0,2702 | −1,9 à +2,0 % | Ajustement à deux paramètres ; [SF10] § 4 compare cette région à des simulations de τ_dyn = 0,1 (cohérent) |
| B (100-107 Mm) | **2,93** | **2** | 0,1757 | 0,9238 | 0 % à 4,5°, −22,0 % à 26,1° (effet d'inclinaison non classique) | ϖP : `8 I/F(4,5°)`. τ = 2 : valeur des simulations auxquelles [SF10] § 4 (p. 17 de la prépublication) compare cette région ; sans effet sur I/F (τ de 1 à 5 : écart ≤ 0,8 %) |
| A (127-129 Mm) | **2,676** | **0,438** | 0,0927 | 0,6904 | −1,2 à +1,2 % | Ajustement à deux paramètres ; [SF10] § 4 : « nominal τ ~ 0.5 » pour cette région (vérifié, relu le 2026-11-04) |
| Division de Cassini | prendre C | prendre C | 0,0369 (zone) | 0,3553 (zone) | — | **NON VÉRIFIÉ** : pas de mesure dans [SF10] ; regroupée avec C dans [CFM18] |

Recoupement secondaire (NSSDC, *Planetary Rings Fact Sheet*, consulté le 2026-11-04) : τ de C 0,05-0,35, B 0,4-2,5,
division de Cassini 0-0,1, A 0,4-1,0 (valeurs Voyager) : les τ retenus sont dans ces plages.

Les valeurs de la première passe (C 0,96 / 0,090, A 2,71 / 0,5) supposaient une bande uniforme. Avec la normalisation
par la luminance **pondérée par l'alpha** (`rings/mod.rs`, 2026-11-04), la bande réelle rend, sur les régions de la
Table 5 : C −24 à −30 %, B −15 à + 8 %, A −0,3 à + 3,4 % (mesure de `r2_rings_texture_fit.py`). C est donc trop
sombre de ~0,45 EV.

Domaine : α ≤ 6°, élévations 4-26°. Hors domaine, **NON VÉRIFIÉ** : (1) à grand angle de phase la face éclairée est
surestimée (particules rétrodiffusantes) ; aucune loi de phase sourcée n'est retenue ici (candidat à relire : Dones,
Cuzzi & Showalter 1993, Icarus 105:184, doi:10.1006/icar.1993.1118, loi de phase des particules de l'anneau A tirée
de Voyager) ; (2) la face non éclairée utilise ϖP(6°) alors qu'elle est vue en diffusion avant. Erreur connue : ≤ 22 %
(anneau B, effet d'inclinaison) et + 20 à + 80 % d'effets non classiques possibles hors des géométries d'étalonnage
([CFM18], texte qui suit l'éq. 3.6). Ignoré : ombre de la planète, ombre des anneaux, lumière de Saturne sur les
anneaux, sillages, pic d'opposition sous 6°.

Détail radial de la texture : ϖP(r) = ϖP × Y_tex(r) / ⟨Y_tex⟩ et τ(r) = τ × α_tex(r) / ⟨α_tex⟩, les moyennes étant
**simples** (non pondérées) et prises sur la même région que l'ajustement. Seuils : `TOL-46` (bande réelle contre la
Table 5) et `TOL-47` (rendu contre la formule).

### 2.3 Verdict sur `SATURN_RING_ALBEDO_GAIN = 4,3`

- **Source fausse.** Le A1 de Hedman et al. 2013 (Icarus 223:105, arXiv:1210.4727, relu le 2026-11-04) est le
  paramètre d'albédo du modèle de régolithe de Shkuratov ; l'article prévient qu'il « ne doit pas être confondu avec
  l'albédo de Bond ou de diffusion simple ». Il ne donne pas les I/F de 0,6-0,8 cités dans `rings/mod.rs:52-58`.
- **Loi fausse.** Le shader (`rings.wgsl:88-92`) rend `I/F = A_tex × 4,3 × μ₀ × α_tex` (lambertien). À μ₀ = sin 3,58°
  = 0,062, vu de la Terre : I/F rendu 0,044 (B), 0,017 (A), 0,0019 (C) contre 0,37, 0,34, 0,11 mesurés : **8, 20 et
  60 fois trop sombre**. Un anneau épais ne s'assombrit pas comme μ₀ ; un anneau mince s'éclaircit quand il s'incline.
  Aucun gain constant ne corrige cela. La texture a aussi de faux contrastes : B : A : C = 1 : 0,57 : 0,20 contre ϖP
  1 : 0,92 : 0,33 ; son alpha n'est pas une opacité physique (`−ln(1 − α)` = 0,32 dans C contre τ = 0,09).
- **CA-62 (d).** Un facteur appliqué à la réflectance avant l'éclairement, déduit de la réflectance mesurée du
  matériau, est une propriété de matériau, pas un gain d'objet : le principe est conforme. La valeur 4,3 et la loi μ₀
  ne le sont pas. ϖP et τ par anneau (ci-dessus) sont des propriétés de matériau conformes à CA-62 (d).

`TRANSMITTED = 0,15` (`rings.wgsl:62`) n'a pas de source : remplacé par la loi de la face non éclairée.

## 3. Point zéro photométrique

`ZERO_MAGNITUDE_ILLUMINANCE_LUX = 2,54 × 10⁻⁶ lx` (`photometry.rs:31`) : **vérifié** dans [CR14] § 2, texte de
arXiv:1405.4209 relu le 2026-11-04 : « Taking Z_V = 2.54 × 10⁻⁶ lx (Cox 1999) gives conversion formulae
m_V = −2.5 log J − 13.99 » (Cox = *Allen's Astrophysical Quantities*, 4ᵉ éd. : source primaire **non relue**). Contrôle :
−2,5 log₁₀(2,54 × 10⁻⁶) = 13,99. Soleil à 1 au (V = −26,762, [W18]) : 1,285 × 10⁵ lx. Domaine : bande V photopique,
assimilée à Johnson V ([CR14] : sensibilités « effectivement équivalentes ») ; l'écart dépend de la couleur de la
source, non chiffré (**NON VÉRIFIÉ**). La constante ne fixe que le niveau absolu (exposition), aucun rapport de flux.

## 4. Étoiles créées et sources multiples (E2.1, ADR-0031)

Luminance V d'une étoile créée rapportée au Soleil : `ρ_V(T)`, corrections bolométriques mesurées de Pecaut & Mamajek 2013 (D160), prolongées hors de
2 800 à 44 900 K par une forme de corps noir marquée « extrapolé ». Éclairement `E☉(d) ρ_V (R/R☉ᴺ)²`. Le Soleil garde le rapport 1. Formule, nœuds et valeurs :
[creation-astres.md § 7](creation-astres.md#7-photométrie-dune-étoile-créée), `TOL-88`.
Albédo saisi = albédo de Bond, utilisé comme réflectance lambertienne ([creation-astres.md § 2.2](creation-astres.md#22-classe-albédo-rotation-inclinaison-par-défaut)).
L'assombrissement centre-bord reste celui du Soleil pour toutes les étoiles : non physique pour une étoile froide ou chaude, écart non chiffré.
