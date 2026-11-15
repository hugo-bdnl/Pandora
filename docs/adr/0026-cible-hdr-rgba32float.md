# ADR-0026 : Cible HDR en `Rgba32Float` pour tenir le Soleil et les étoiles de G ≤ 10 dans la même image

- Statut : Accepté (orchestrateur, 2026-11-15 ; `FLOAT32_BLENDABLE` à vérifier sur la cible NVIDIA avant Q3)
- Décideurs : owner (Hugo), solution-architect ; consultés : render-dev (R2, R3), astrophysicist (photométrie)

## Contexte
D38 et CA-62 imposent une seule chaîne photométrique : on stocke `luminance × P`, avec `P = HDR_PRE_EXPOSURE = 1,5e-5`
fixe. Le stockage se fait dans un `Rgba16Float` (`render/src/device.rs`). Ce format va de 6,1e-5 à 65 504 (30 diaphragmes
en normaux) ; les sous-normaux descendent jusqu'à 6e-8, mais avec peu de bits.

R2 a choisi P pour que le centre du disque solaire (2,35e9 cd/m², stocké à 3,5e4) ne déborde pas. Calcul pour une étoile
de V = 10 au centre de l'image (1080p, champ 60°) :
- angle solide d'un pixel : 1,14e-6 sr ;
- poids central de la gaussienne : 0,283 ;
- valeur stockée : 2,54e-10 lx × P / 1,14e-6 × 0,283 ≈ **9e-10**, qui **s'arrondit à 0**.

Une étoile plus faible que V ≈ 6 vaut donc 0 dans le tampon. De V ≈ 3,7 à 6, l'erreur de quantification dépasse 10 %.
La compensation ± EV n'y change rien : elle s'applique après le stockage. Cela touche plus de 98 % du catalogue
(`catalogue-etoiles.md` § 3 : 6 764 étoiles de G ≤ 6 sur 482 106).

Le commentaire de `HDR_PRE_EXPOSURE` prévoyait pour R3 une pré-exposition qui suit l'exposition de la frame précédente.

Écart à couvrir :
- capture CA-60 (4), Soleil ponctuel à 10¹³ m : environ 39 diaphragmes entre le pic du Soleil et le seuil de visibilité d'une étoile de V = 10 à l'exposition plancher ;
- Soleil résolu à 1 au : environ 45 diaphragmes.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Cible HDR `Rgba32Float`, P inchangé** | Plage de f32 (environ 2²⁵⁴) : le Soleil et les étoiles de V = 10 coexistent sans politique d'exposition ; la chaîne D38 reste intacte ; un changement de format, sans boucle de rétroaction | Exige `Features::FLOAT32_BLENDABLE` (mélange additif des étoiles et de l'atmosphère) et `FLOAT32_FILTERABLE` (échantillonnage linéaire du premier niveau de bloom), ou une lecture `textureLoad` à la place. Vérifié sur la RX 6700 (pilote 26.10.1, `vulkaninfo --show-formats` du 2026-11-14 : `COLOR_ATTACHMENT_BLEND_BIT` et `SAMPLED_IMAGE_FILTER_LINEAR_BIT` pour `R32G32B32A32_SFLOAT`). GTX 1660 et RTX 3050 : **NON VÉRIFIÉ**. +16,6 Mo de VRAM. Bande passante doublée sur les passes qui lisent ou écrivent la cible : **NON MESURÉ**, estimé à moins de 0,3 ms sur la RX 6700 | wgpu-types 30.0.1 `features.rs` (FLOAT32_BLENDABLE : Vulkan, WebGPU) ; `vulkaninfo` |
| B. `Rgba16Float` et P adaptatif (Lagarde et de Rousiers 2014, « Moving Frostbite to PBR », § pré-exposition) | Aucune exigence matérielle nouvelle ; VRAM inchangée | 30 diaphragmes ne couvrent ni le 4 (39) ni le Soleil à 1 au (45) : il faut sacrifier un bout (les étoiles faibles disparaissent quand le Soleil est dans le champ, alors que l'appareil réel les montrerait) ; boucle de rétroaction (retard d'une frame, dépassement après un saut d'EV, déjà noté au rapport R2) ; P à passer à toutes les passes | Rapport R2 (`docs/STATUS.md`, R2 commité) |
| C. Statu quo | Rien à faire | G ≤ 10 inutile : seules les étoiles de V < 6 environ existent dans l'image ; CA-63 n'est tenu que par les 20 étoiles brillantes | Calcul ci-dessus |

## Décision
**Option A.**
1. La cible HDR passe en `Rgba32Float`. `FLOAT32_BLENDABLE` entre dans `REQUIRED_FEATURES` (absente : même erreur de démarrage que `TEXTURE_COMPRESSION_BC`). Pour le bloom, on ajoute `FLOAT32_FILTERABLE` ou on remplace la première réduction par `textureLoad` (choix de render-dev, mesuré).
2. `HDR_PRE_EXPOSURE` garde sa valeur. La chaîne de bloom reste en `Rgba16Float` : une étoile faible y vaut 0, ce qui est sans effet visible.
3. Les relectures HDR des tests (`ca62_photometry.rs`, `support/`) lisent du f32.

## Conséquences
- Plus facile :
  - les étoiles faibles existent dans le tampon ;
  - CA-62 (b) mesure de vrais flux à toutes les distances ;
  - l'item « pré-exposition adaptative » de `docs/SUIVIS.md` est retiré (et « dépassement transitoire après saut d'EV » n'a plus de cause liée à P).
- Plus difficile : exigence matérielle nouvelle ; le coût GPU est à consigner dans `budget-performance.md`.
- Risques :
  - fonctionnalité absente sur une cible NVIDIA. À vérifier (gpuinfo.org ou machine réelle) avant Q3. Si elle manque : option B, par un nouvel ADR ;
  - images CA-60 1 à 3 légèrement changées par l'arrondi : rejouer `ca60_image_diff` et re-référencer seulement après revue (règle de `docs/SUIVIS.md`).

## Notes de livraison (2026-11-15, lot R3, commit `31c20b7`)

- Livré : `HDR_FORMAT = Rgba32Float` (`render/src/device.rs`) ; `FLOAT32_BLENDABLE` dans `REQUIRED_FEATURES` (absente :
  `RenderError::NoCompatibleAdapter` avec une raison qui la nomme, avant toute fenêtre) ; **pas** de
  `FLOAT32_FILTERABLE` : la première réduction du bloom lit par `textureLoad` (`shaders/tonemap/bloom.wgsl`).
  `HDR_PRE_EXPOSURE` inchangé.
- **Vérification NVIDIA : NON FAITE. Elle reste obligatoire avant Q3.** `FLOAT32_BLENDABLE` n'est vérifié que sur la
  RX 6700 (machine de mesure). Sur une GTX 1660 ou une RTX 3050, le produit refuserait de démarrer si la fonctionnalité
  manquait. À vérifier sur gpuinfo.org (`VK_FORMAT_R32G32B32A32_SFLOAT`, `COLOR_ATTACHMENT_BLEND_BIT`) ou sur une machine
  réelle ; si elle manque : option B, par un nouvel ADR.
- Coût : le surcoût de la cible f32 n'a pas été mesuré seul (`budget-performance.md` § 2.5, NON MESURÉ). VRAM en 1080p :
  1 250 Mo au pic, pour 4 Go.
