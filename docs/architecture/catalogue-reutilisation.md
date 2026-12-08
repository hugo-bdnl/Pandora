# Catalogue des briques réutilisables pour le moteur natif

_Version : 2026-10-16. Auteur : solution-architect. Statut : **document d'entrée** pour l'ADR de plateforme native
et le choix final du langage (D23, D28). Ne modifie ni le prototype ni la spec 002._

Toutes les versions, dates et licences ont été relevées le **2026-10-16** sur les sources officielles : API crates.io
(`/api/v1/crates/<nom>`), API GitHub (`/repos/<dépôt>`, `/releases/latest`, fichier `LICENSE` lu en clair quand
GitHub affiche `NOASSERTION`), pages des projets. Les faits repris de l'étude de plateforme portent sa date
(2026-10-15). Ce qui n'a pas pu être vérifié est marqué **NON VÉRIFIÉ**. Rien n'a été installé.

## 0. Cadre de lecture

### 0.1 Hiérarchie de décision (D30b, owner, 2026-10-16)

1. **Aucune perte de qualité** sur les objectifs, au sens large : fidélité physique, précision numérique, rendu,
   fluidité, réactivité.
2. **Puis** consommation CPU / GPU minimale. Un résultat gourmand mais sans dégradation est accepté.

Une brique qui gagne en performance au prix d'une dégradation (approximation physique non signalée, perte de
précision, artefact visuel, latence, image dégradée par une mise à l'échelle) **n'est pas recommandable**. D'où la
colonne « Qualité » de chaque table :

| Code | Sens |
|---|---|
| **Q0** | Aucun effet sur la qualité (transformation exacte, outillage, ou amélioration) |
| **Q+** | Améliore la qualité par rapport à l'existant |
| **Qc** | Dégradation possible, **bornée et mesurable** : acceptable seulement si le seuil indiqué est tenu et vérifié par un test ; sinon désactivé |
| **Q−** | Dégradation inhérente : non recommandable comme défaut (option explicite au mieux) |

### 0.2 Règles de déterminisme rappelées (spec 002 § 2.4)

D1 pas de contraction FMA implicite ni *fast-math*, FMA explicite interdit dans `sim` et `procgen` ; D2 cible
x86-64 de base, pas d'AVX sur tout le binaire ; D3 transcendantes uniquement via `det_math` ; D4 pas de réduction
flottante d'ordre variable ; D5 aucune dépendance à l'horloge, à l'ordonnancement, aux tables de hachage ; D6
FTZ / DAZ à 0 ; D7 hachage d'état. Ces règles s'appliquent à `sim` et `procgen` ; le rendu pur n'y est pas soumis,
sauf s'il alimente la simulation (hauteurs de terrain utilisées pour les collisions, par exemple).

### 0.3 Contraintes de licence (D10, D02)

0 €, code `MIT OR Apache-2.0` (D132), assets libres consignés dans `assets/LICENSES.md`. Pas de GPL dans le binaire ; REBOUND exclu
comme dépendance (oracle hors ligne seulement). Copyleft faible (MPL-2.0 au fichier, LGPL) : signalé.

### 0.4 Légende maturité

Version et date de la dernière publication ; `push` = dernier commit sur le dépôt. « Actif » = commit dans les
30 derniers jours au 2026-10-16.

## 1. Éphémérides, repères et temps

| Brique | Rôle | Rust | C++ | Licence (vérifiée) | Qualité | Déterminisme | Coût d'intégration, risques |
|---|---|---|---|---|---|---|---|
| **Noyaux DE440 / DE441 (NAIF)** | Positions planétaires de référence (Park et al. 2021) | lecture par ANISE | lecture par CSPICE | Données NASA/JPL, usage libre selon les règles NAIF **NON VÉRIFIÉ pour les noyaux spécifiquement** | Q+ : la source même des éphémérides, sans intermédiaire Horizons | Lecture de fichier : déterministe | `de440.bsp` 114 Mo, `de440s.bsp` 31 Mo, `de441_part-1/2.bsp` 1,5 Go chacun, datés 2020-12-21 ([index NAIF](https://naif.jpl.nasa.gov/pub/naif/generic_kernels/spk/planets/)). Intervalles de dates couverts : **NON VÉRIFIÉ** ici (à citer depuis Park et al. 2021 avant usage) |
| **ANISE** | Lecture SPK / BPC / PCK / FK, transformations de repères, sans état global | 0.10.6 (2026-08-12), actif, 282 ★ | « C++ (Coming Soon) » selon le README | **MPL-2.0** | Q0 : validé contre SPICE sur >100 000 requêtes DE440 selon le projet (étude 2026-10-15) | Rust pur ; requêtes parallèles « `many` » ; reste à vérifier l'usage de transcendantes `std` (D3) : **NON VÉRIFIÉ** | Faible en Rust. CK et DSK non pris en charge (README) : sans effet pour nous. MPL-2.0 : seules nos modifications de ses fichiers seraient à publier en cas de distribution |
| **hifitime** | Échelles de temps (UTC → TDB, ENF-11) | 4.3.1 (2026-08-07), actif | — | **MPL-2.0** | Q0 | Arithmétique entière de durées **NON VÉRIFIÉ** | Faible |
| **CSPICE (NAIF)** | Boîte à outils SPICE de référence | via `rust-spice` 1.0.1 (2026-09-14, Apache-2.0, couvre 100 % de N0067, CSPICE à installer à part) ; `cspice-sys` 1.0.4 (2023-12, **LGPL-3.0**, à éviter) | **N0067, publié le 2022-01-03** ([naif toolkit](https://naif.jpl.nasa.gov/naif/toolkit.html)), Windows 64 bits MSVC fourni | Règles NAIF : gratuit, inclusion dans un outil autorisée, redistribution du toolkit brut interdite sans accord (étude) | Q0 : référence | État global, non thread-safe (README ANISE) : appels à sérialiser sur un fil | Moyen. Risque : pas de nouvelle version depuis 2022 (stable plutôt qu'abandonné) |
| **JPL Horizons / SBDB** | Petits corps, lunes absentes des DE | outil de build (HTTP) | idem | Service public JPL | Q0 | Hors ligne, au build (ADR-0004) | Déjà en place |

**Conséquence** : le moteur natif peut évaluer les noyaux SPK directement au lieu du pré-calcul Horizons
d'ADR-0004 pour les planètes (gain : toute date, sans requête). Horizons reste nécessaire pour les petits corps.

## 2. Mathématiques déterministes et SIMD (cœur physique)

### 2.1 Fonctions transcendantes (règle D3)

| Brique | Rôle | Rust | C++ | Licence | Qualité | Déterminisme | Coût, risques |
|---|---|---|---|---|---|---|---|
| **libm (port de musl)** | Transcendantes portables, logicielles | crate `libm` 0.2.16 (2026-01-24), maintenu par rust-lang | port musl à intégrer (choix de la spec 002 pour P-C) | MIT | Q0 (précision de musl, non correctement arrondie) | Identique sur toute machine x86-64 (logiciel pur, pas de dispatch CPU) | Déjà imposé au prototype |
| **CORE-MATH** | Fonctions **correctement arrondies** (≤ 0,5 ulp) en binary64 : trigonométriques, exp / log, `pow`, `cbrt`, `hypot`… | crate `core-math` 1.4.0 (2026-09-27, MIT, 4 026 téléchargements récents) ; port ou liaison : **NON VÉRIFIÉ** | sources C de référence (Inria) | MIT ([core-math](https://core-math.gitlabpages.inria.fr/)) | **Q+** : résultat unique mathématiquement défini, plus précis que musl | **Meilleur possible** : un résultat correctement arrondi est le même sur toute plateforme IEEE, quelle que soit l'implémentation. Rend l'option B de Q4 (rejeu inter-machines) atteignable sans dépendre d'une libm particulière | Faible. Coût en cycles vs glibc : graphique sur la page, chiffres non extraits → **NON VÉRIFIÉ** ; à mesurer (§ 7). Sept fonctions déjà intégrées à glibc 2.43 (page du projet) |

### 2.2 SIMD sur CPU (noyau de forces IAS15, masses-tests ADR-0009)

Fait sur lequel repose la colonne déterminisme : addition, multiplication, division et racine carrée IEEE 754 sont
correctement arrondies par voie ; un calcul vectorisé qui applique **la même suite d'opérations à chaque corps**,
sans FMA et avec une somme dans un ordre fixe, donne donc les mêmes bits en SSE2 (2 × f64) et en AVX2 (4 × f64).
Raisonnement à confirmer par un test de bit-identité au banc (§ 7). Le dispatch à l'exécution vers AVX2 est
compatible avec D2 (qui interdit l'AVX sur tout le binaire, pas le dispatch par fonction), à condition qu'aucune
FMA ne soit émise.

| Brique | Langage | Version, activité | Licence | Qualité | Déterminisme | Coût, risques |
|---|---|---|---|---|---|---|
| **Google Highway** | C++ | 1.4.0 (2026-04-23), actif, 5 932 ★ ; dispatch dynamique documenté (README) | **Apache-2.0 OU BSD-3-Clause** (LICENSE lu) | Q0 | Bon si `MulAdd` n'est jamais appelé (FMA explicite) et réductions écrites voie par voie | Moyen. Le crate Rust `highway` (1.3.0) est **HighwayHash**, sans rapport : pas d'équivalent Rust |
| **xsimd** | C++ | tag 14.3.0 (date de publication **NON VÉRIFIÉE**), actif | BSD-3-Clause | Q0 | Idem | Faible |
| **EVE** | C++ 20 | dernière release taguée 2023-02-15, dépôt actif | BSL-1.0 | Q0 | Idem | Pas de release depuis 2023 : épinglage sur commit |
| **`std::simd` C++26** | C++ | dans C++26 (`<simd>`, `__cpp_lib_simd` 202411L, [cppreference](https://en.cppreference.com/w/cpp/numeric/simd)) ; prise en charge par MSVC **NON VÉRIFIÉ** | ISO | Q0 | Idem | Inutilisable tant que MSVC ne le fournit pas |
| **`std::simd` Rust** | Rust | **nightly seulement** (`portable_simd`, issue #86656, [doc std](https://doc.rust-lang.org/std/simd/index.html)) | MIT/Apache | Q0 | Idem | Écarté : pas de nightly en production |
| **wide** | Rust | 1.7.1 (2026-09-14), 21,5 M téléchargements récents | Zlib OU Apache-2.0 OU MIT | Q0 | Largeur fixe choisie à la compilation : simple à garder déterministe | Faible ; pas de dispatch dynamique (SSE2 par défaut sous D2) |
| **pulp** | Rust | 0.22.3 (2026-06-20), 14,9 M | MIT | Q0 | Dispatch dynamique ; FMA à proscrire explicitement | Faible à moyen |
| **fearless_simd** | Rust | 1.1.0 (2026-10-06), linebender | Apache-2.0 OU MIT | Q0 | Idem | Jeune (1.x récent) |

Gain attendu : facteur 2 (SSE2) à 4 (AVX2) sur le noyau de paires en théorie ; **aucune mesure publiée sur notre
noyau** → à mesurer (§ 7). Présence d'AVX2 sur le Ryzen 5 5500 : **NON VÉRIFIÉ** ici (lecture CPUID au banc).

### 2.3 Maths vectorielles

Déjà retenues par le prototype : glam 0.34.1 (2026-10-06, MIT/Apache) et nalgebra 0.35.0 (Apache-2.0) en Rust ;
GLM 1.0.3 en C++ (étude). Q0. Point d'attention D3 : leurs fonctions trigonométriques appellent la libm de la
plateforme ; à router vers `det_math` dans `sim`.

## 3. Physique à grande échelle

### 3.1 N-corps au-delà de la sommation directe (Barnes-Hut, FMM)

Rappel : la sommation directe d'IAS15 est exacte à l'arrondi près. Barnes-Hut et FMM **remplacent des forces
exactes par une approximation contrôlée** (angle d'ouverture, ordre du développement) : **Qc** par nature. Selon
D30b, ils ne sont admissibles que là où l'erreur est bornée sous la tolérance du niveau de fidélité (ENF-22) et
affichée (EF-44) : galaxie procédurale (E3), nuages de débris, jamais le système solaire de référence.

| Brique | Rôle | Langage, version, activité | Licence | Qualité | Déterminisme | Coût, risques |
|---|---|---|---|---|---|---|
| **kifmm** | FMM noyau-indépendant | Rust ; GitHub v3.0.0 (2025-07-02), crates.io 2.0.0 (2024-10-30), 22 ★, dernier push 2026-04 | BSD-3-Clause | Qc (ordre réglable) | Dépend de BLAS / FFT et de réductions parallèles : **NON VÉRIFIÉ** | Très faible maturité ; orienté calcul scientifique (MPI) |
| **FMM3D (Flatiron)** | FMM Laplace / Helmholtz 3D | Fortran + interfaces C ; v2.1.0 (2026-01-19), actif | Apache-2.0 (LICENSE lu) | Qc (précision demandée en paramètre) | OpenMP : ordre des sommes **NON VÉRIFIÉ** | Exige un compilateur Fortran sous Windows (non présent sur le PC de l'owner) |
| **exafmm-t** | FMM C++ | tag v0.1.1, dernier push 2021-09 | BSD-3-Clause | Qc | **NON VÉRIFIÉ** | Inactif depuis 2021 : écarté |
| **Bonsai** | Barnes-Hut sur GPU | C++, dernier push 2024-05, pas de release | Apache-2.0 (README) | Qc | GPU : voir § 3.3 | Dépendance à CUDA **NON VÉRIFIÉ** (si oui, incompatible avec la RX 6700) ; inactif |
| `barnes_hut` (crate) | Barnes-Hut simple | Rust 1.0.8 (2025-05), 72 téléchargements récents | MIT | Qc | **NON VÉRIFIÉ** | Trop confidentiel pour dépendre dessus |

**Conclusion** : aucune bibliothèque mature, déterministe et compatible Windows / AMD. Composant maison justifié
(raison écrite exigée par le cadre) : un arbre de Barnes-Hut d'environ quelques centaines de lignes, construit dans
un ordre fixe (D4, D5), dont l'erreur est testée contre la sommation directe ; à n'écrire qu'en E3.

### 3.2 Collisions, fragmentation, corps rigides

| Brique | Rôle | Langage, version, activité | Licence | Qualité | Déterminisme | Coût, risques |
|---|---|---|---|---|---|---|
| **Rapier (`rapier3d-f64`)** | Corps rigides, collisions (surfaces, débris à l'échelle locale, E4-E5) | Rust 0.36.1 (2026-10-10), actif ; variante f64 | Apache-2.0 | Q0 dans son domaine (f64 disponible) | **Déterministe inter-plateformes** avec la fonctionnalité `enhanced-determinism` (incompatible avec `simd8`), y compris en solveur parallèle, résultats indépendants du nombre de fils ; transcendantes via nalgebra imposées ([doc Rapier](https://rapier.rs/docs/user_guides/rust/determinism)) | Faible en Rust ; aucun usage pour l'orbital (pas un intégrateur N-corps) |
| **Jolt Physics** | Corps rigides | C++ v5.6.0 (2026-07-11), actif, 11 736 ★ ; liaisons Rust `rolt` / `joltc-sys` 0.3.1 **figées sur Jolt 5.0.0 (2024-05)** | MIT | Q0 avec `JPH_DOUBLE_PRECISION` (positions en double ; « float » limité à ~5 km de l'origine selon la doc) | Déterministe à binaire égal ; option CMake `CROSS_PLATFORM_DETERMINISTIC` : « environ 8 % plus lent », déterministe quel que soit le compilateur, l'OS, l'architecture ([doc Jolt](https://jrouwe.github.io/JoltPhysics/index.html)) | Faible en C++ ; en Rust, liaisons en retard de 6 versions |
| **SPH-EXA** | Hydrodynamique SPH + gravité (impacts géants hors ligne) | C++ 20, MPI / OpenMP / CUDA / HIP ; v0.96.2 (2026-03-23), actif, 111 ★ | MIT | Q+ comme **oracle hors ligne** des lois d'échelle (D04) ; Qc en temps réel à basse résolution | MPI / GPU : non déterministe a priori **NON VÉRIFIÉ** | Élevé ; HIP sous Windows sur RX 6700 **NON VÉRIFIÉ**. Pertinent en outil de validation, pas dans le moteur |
| **SWIFT** | Gravité + SPH cosmologique | C ; v2026.04 (2026-04-25), actif | **LGPL-3.0** | idem | idem | Copyleft faible + application complète : outil hors ligne seulement |
| **DualSPHysics** | SPH ingénierie (GPU) | C++ ; tag v5.4.0, dernier push 2025-04 | **LGPL-2.1** | Domaine non astrophysique (équations d'état d'impact hypervéloce **NON VÉRIFIÉ**) | — | Écarté |
| **SPlisHSPlasH** | Fluides SPH | C++ 2.18.1 (2026-09-01), actif | MIT | Domaine fluides incompressibles, pas impacts | — | Écarté pour les impacts ; possible pour l'eau en E4 |
| **salva** | Fluides SPH (dimforge) | Rust `salva3d` 0.10.0 (2026-08-08), 2 946 téléchargements récents | Apache-2.0 | idem | **NON VÉRIFIÉ** | Faible maturité |

**Conclusion** : en temps réel, les impacts restent sur le modèle de D04 (fusion + lois d'échelle publiées, débris
« estimés ») ; une simulation SPH grossière en temps réel serait **Qc / Q−** (résultat non convergé présenté comme
une simulation). SPH-EXA est le candidat d'**oracle hors ligne** pour calibrer et valider (MIT, actif).

### 3.3 Calcul GPU et déterminisme

| Fait | Source (consultée 2026-10-16) |
|---|---|
| Vulkan : si une opération SPIR-V n'est pas décorée `NoContraction`, les drapeaux `AllowContract`, `AllowReassoc`, `AllowRecip`, `AllowTransform` sont **supposés** : le pilote peut fusionner et réassocier | [Spécification Vulkan, précision des instructions SPIR-V](https://registry.khronos.org/vulkan/specs/latest/html/vkspec.html) |
| `NoContraction` interdit la fusion (pas de FMA) et la réassociation pour l'instruction décorée ; en GLSL, le qualificatif `precise` produit cette décoration (correspondance GLSL **NON VÉRIFIÉ** dans la spécification GLSL) | [SPIR-V unified](https://registry.khronos.org/SPIR-V/specs/unified1/SPIRV.html) |
| WGSL : « An implementation may reassociate operations. An implementation may fuse operations if the transformed expression is at least as accurate » — **aucun moyen de l'interdire en WGSL** | [WGSL § 15.7.5](https://www.w3.org/TR/WGSL/) |
| f64 sur GPU via wgpu : « 16 à 64 fois plus lent » (doc `SHADER_F64`) | étude 2026-10-15 |

**Conséquence** : la physique de référence reste sur CPU (déjà décidé, étude § 4.3). Le GPU peut porter des calculs
**visuels ou « estimés »** (particules de débris affichées, champs d'étoiles animés). En Rust + wgpu, un shader de
calcul qui doit être reproductible passe par du SPIR-V avec `NoContraction` (passage direct `PASSTHROUGH_SHADERS`
ou trappe `as_hal`), pas par WGSL. Même avec `NoContraction`, la reproductibilité entre deux pilotes n'est pas
garantie (transcendantes à précision en ulp seulement) : **NON VÉRIFIÉ** au-delà de ce que dit la spécification.

## 4. Rendu

### 4.1 Atmosphère, nuages, ciel

| Brique | Rôle | Rust | C++ | Licence | Qualité | Coût, risques |
|---|---|---|---|---|---|---|
| **Hillaire 2020** (`sebh/UnrealEngineSkyAtmosphere`) | Atmosphère physique, petites LUT, vue du sol à l'espace | Portage WGSL à écrire ; **Bevy** l'implémente depuis 0.16 (« a number of optimizations » tirées d'EGSR 2020, [annonce](https://bevy.org/news/bevy-0-16/)) : code donneur MIT/Apache (bevy 0.20.0, 2026-10-08) | Démo D3D11 de référence | MIT ; dernier push **2022-09** (code de référence figé) | Q0 si validé : l'approximation de diffusion multiple est une contribution du papier ([CGF 39(4), doi:10.1111/cgf.14050](https://diglib.eg.org/handle/10.1111/cgf14050)) → valider contre Bruneton (§ 7). Bevy signale que l'atmosphère n'affecte pas encore l'éclairage direct ni l'environnement | Faible. Temps GPU du papier : **NON VÉRIFIÉ** (PDF non lisible ici) |
| **Bruneton 2017** (`precomputed_atmospheric_scattering`) | Diffusion précalculée (LUT 4D) | à porter | C++ / GLSL de référence | BSD-3-Clause ; dernier push 2025-10 | Q0, référence de validation (utilisée par OpenSpace) | Moyen ; LUT plus lourdes, changement de paramètres plus coûteux |
| **Nuages volumétriques** | Couches nuageuses (Terre, planètes créées E4) | aucune bibliothèque | aucune bibliothèque maintenue trouvée | — | Marche de rayons + reprojection temporelle : **Qc** (traînées à vérifier) | Composant maison inévitable. Générateur de bruit pavable `sebh/TileableVolumeNoise` : MIT, inactif depuis 2020 (référence) |

### 4.2 Planètes procédurales : bruit, maillage, LOD

| Brique | Rôle | Rust | C++ | Licence | Qualité | Déterminisme (si alimente `procgen`) | Coût, risques |
|---|---|---|---|---|---|---|---|
| **FastNoise2** | Bruit SIMD par graphe de nœuds (Perlin, Simplex, cellulaire, fBm, *domain warp*) ; intermédiaires gardés en registres SIMD (README) | `fastnoise2` 0.4.0 (2026-01-21, MIT, **552** téléchargements récents) : faible | v1.1.1 (2026-02-24), actif, 1 436 ★ ; éditeur de nœuds | MIT | Q0 (même fonction, plus vite) | Dispatch SIMD à l'exécution (FastSIMD) ; usage de FMA : **NON VÉRIFIÉ** (recherche de code GitHub sans résultat, non concluant) → bit-identité SSE2 / AVX2 à tester avant tout usage dans `procgen` | Faible en C++, moyen en Rust (liaison jeune). Gain chiffré : **NON VÉRIFIÉ** (pas de banc dans le README) |
| **FastNoiseLite** | Bruit scalaire, mono-fichier | `fastnoise-lite` 1.1.1 (2024-03) | v1.1.1 (2024-03) | MIT | Q0 | Scalaire : déterministe si `det_math` | Faible ; plus lent que FastNoise2 |
| **noise-rs** | Bruit Rust pur | 0.9.0 (2024-03) | — | Apache-2.0 / MIT | Q0 | idem | Peu actif |
| **meshoptimizer** | Réordonnancement (cache de sommets, *overdraw*, *fetch*), quantification, simplification, meshlets ; `clusterlod.h` pour LOD continu par grappes | `meshopt` 0.6.2 (2025-10-09) : **en retard** sur la bibliothèque C | **v1.3 (2026-09-25)**, actif, 8 565 ★, port vcpkg | MIT | Réordonnancement : **Q0** (rendu identique, remappage par équivalence binaire selon le README) ; simplification : **Qc** (erreur géométrique bornée, seuil à fixer ≤ 1 px à l'écran) | Hors `procgen` en général ; à garder ordonné si appliqué à du terrain généré | Faible. Le README n'avance pas de gain chiffré général (« may or may not be beneficial », à mesurer pour l'*overdraw*) |
| **Terrain quadtree / clipmaps** | LOD de surface planétaire (E4) | aucune bibliothèque | aucune bibliothèque | — | Qc : transitions de LOD (*popping*) à masquer (géomorphing), erreur écran ≤ 1 px | Les hauteurs utilisées par la physique doivent venir de `procgen` déterministe, pas du maillage de rendu | Composant maison. Références de code : `nvpro-samples/vk_lod_clusters` (Apache-2.0, actif) ; `zeux/niagara` (MIT, rendu piloté GPU, actif) ; GlobeBrowsing d'OpenSpace (étude) |

### 4.3 Étoiles et galaxies (points massifs)

Aucune bibliothèque réutilisable trouvée : c'est un rendu de points en instanciation ou en *compute* (accumulation
additive HDR), adapté à notre repère multi-échelles. Composant maison justifié par l'absence d'offre et par le
couplage au repère (ENF-21). Qualité : **Q0** si chaque étoile est rendue à sa magnitude réelle avec PSF constante
(EF-43 : ≤ 1 pixel) ; regrouper des étoiles lointaines en texture ou en nuage est **Qc** (à borner en magnitude
intégrée). Références : rendu piloté GPU de `niagara` ; module `galaxy` d'OpenSpace (MIT, étude).

### 4.4 Anti-aliasing et mise à l'échelle

Sous D30b, seule l'utilisation **à résolution native** (mode « NativeAA », facteur 1,0) peut entrer, et seulement si
elle ne dégrade rien de mesurable par rapport à l'anti-aliasing de référence. Les modes à résolution réduite sont
**Q−**.

| Brique | Rôle | Rust | C++ | Licence | Qualité | Coût, risques |
|---|---|---|---|---|---|---|
| **FSR 3.1 (FidelityFX SDK 1.1.4, 2025-05-08)** | Anti-aliasing temporel / mise à l'échelle ; mode **NativeAA 1,0×** documenté ; **backend Vulkan 1.x + GLSL 4.50** | `fsr` 0.1.11 (2024-04), `fidelityfx` 0.0.0-dev : pas de liaison utilisable ; FFI + `as_hal` | natif | **MIT** (LICENSE.txt du tag v1.1.4) | NativeAA : **Qc** (anti-aliasing temporel : risque de traînées / *ghosting*, à mesurer contre la référence) ; autres modes : Q− | Moyen ; vecteurs de mouvement de tous les objets requis. Le SDK actuel (2.3.0) n'a plus de Vulkan : rester sur 1.1.4 |
| **FSR 4 (SDK 2.3.0, 2026-06-24)** | Mise à l'échelle par apprentissage | — | DX12 seulement : HLSL `CS_6_6`, « Vulkan is currently not supported in SDK » (README) | Licence du SDK 2.x : **redistribution binaire seulement, pas de rétro-ingénierie** (docs/license.md) | idem | **Inutilisable** : pas de Vulkan, et RDNA 2 (RX 6700) annoncé pour « early 2027 » seulement ([GamingOnLinux, 2026-05-14](https://www.gamingonlinux.com/2026/05/amd-announce-fsr-upscaling-4-1-officially-coming-to-rdna-3-and-rdna-2/)) |
| **Intel XeSS 3 (SDK 3.0.2, 2026-07-24)** | Mise à l'échelle ; en-tête `xess_vk.h` (Vulkan) ; mode `XESS_QUALITY_SETTING_AA` (natif) | aucune liaison | natif | **Intel Simplified Software License** : binaire seulement, sans modification ni rétro-ingénierie, avis de copyright à reproduire | idem FSR 3.1 | XeSS-SR « on all GPUs with SM 6.4 (DP4a) » (README) ; exigence équivalente en Vulkan sur RDNA 2 : **NON VÉRIFIÉ** |
| **MSAA / SMAA (non temporels)** | Anti-aliasing sans historique | wgpu (MSAA) | Vulkan (MSAA) ; SMAA : bibliothèque et licence **NON VÉRIFIÉ** | — | Q0 temporellement (pas de traînées) ; aliasing des shaders non traité | Faible |

### 4.5 Ray tracing matériel

RX 6700 : `VK_KHR_ray_tracing_pipeline`, `VK_KHR_ray_query`, `VK_KHR_acceleration_structure` présents (étude,
`vulkaninfo`). wgpu 30 : ray query et pipelines **expérimentaux** (étude). Usage visé : ombres et éclipses exactes
(EF-04b, E1.2), occultations. Qualité : **Q+** (ombres exactes) si pas de débruitage temporel ; un débruitage
temporel est **Qc**. Coût sur RDNA 2 : **NON VÉRIFIÉ** → à mesurer avant de remplacer des ombres analytiques
(éclipse = géométrie de sphères, calculable exactement sans RT).

### 4.6 Textures : compression et conteneur

Fait : BC7 stocke un bloc 4 × 4 sur 16 octets, soit 8 bits par pixel contre 32 en RGBA8 (facteur 4 en VRAM)
(spécification des formats BC : **NON VÉRIFIÉ** en ligne aujourd'hui, valeur de format standard).

| Brique | Rôle | Rust | C++ | Licence | Qualité | Coût, risques |
|---|---|---|---|---|---|---|
| **KTX2 (KTX-Software)** | Conteneur standard Khronos (mips, supercompression zstd, Basis) | `ktx2` 0.5.0 (2026-04-19, Apache-2.0) : **lecteur seulement** | v4.4.2 (2025-10-04), actif | Apache-2.0 pour l'essentiel, nombreuses licences tierces (REUSE) | Q0 (conteneur) | Faible |
| **Basis Universal** | Supercompression transcodable (ETC1S, UASTC, XUBC7…) | `basis-universal` 0.3.1 (**2023-11**, figé) ; `basisu` 0.1.0 (2026-07) jeune | v2_50 (2026-08-03), actif | Apache-2.0 | ETC1S : Q− (« low/medium quality », README) ; UASTC / XUBC7 : Qc | Utile surtout si le budget disque (Q-C) l'exige ; pour un PC seul, BC direct suffit |
| **bc7enc_rdo** | Encodeur BC1-7 de haute qualité, RDO optionnel | via FFI | C++, dernier push 2026-07 | MIT **ou** domaine public (Unlicense) ; `bc7e.ispc` Apache-2.0 | BC7 sans RDO : Qc (perte faible, à mesurer) ; RDO : dégradation supplémentaire | Outil hors ligne |
| **ISPC Texture Compressor (Intel)** | Encodeur BC rapide | `intel_tex_2` 0.5.0 (2025-07, MIT/Apache) | **archivé** (2024-09) | MIT | idem | Dépôt archivé : préférer bc7enc_rdo |
| **Compressonator (AMD)** | Encodeurs et outils | — | V4.5.52 (2024-01-31), dernier push 2024-06 | MIT pour le cœur (license.txt) + licences tierces | idem | Peu actif |

Règle proposée (D30b) : textures de couleur en BC7, normales en BC5, HDR en BC6H, **validées par une métrique de
différence perceptuelle** (§ 7) ; toute donnée **quantitative** (relief utilisé par la physique, données
scientifiques) reste sans perte (brut + zstd).

### 4.7 Chargement et streaming d'assets

| Brique | Rust | C++ | Licence | Qualité | Commentaire |
|---|---|---|---|---|---|
| zstd | `zstd` 0.14.2 (liaison C, BSD-3) ; `ruzstd` 0.9.1 (Rust pur, décodeur, MIT) | v1.5.7 (2025-02-19) | BSD **ou** GPLv2 au choix (on prend BSD) | Q0 (sans perte) | Supercompression KTX2, archives de tuiles |
| lz4 | `lz4_flex` 0.14.0 (MIT, Rust pur) | lz4 **NON VÉRIFIÉ** | — | Q0 | Décompression plus rapide, taux moindre |
| Fichiers projetés en mémoire | `memmap2` 0.9.11 | Win32 | MIT/Apache | Q0 | Noyaux SPK, catalogues |
| glTF | `gltf` 1.4.1 (**2024-05**, peu actif) | `fastgltf` v0.9.1 (2026-09-27, MIT, actif) ; `cgltf` v1.15 (MIT) | — | Q0 | Avantage C++ |
| DirectStorage (Microsoft) | via crate `windows` | dépôt = échantillons + implémentation de référence GDeflate (MIT) ; le runtime est un paquet binaire (licence **NON VÉRIFIÉ**) | — | Q0 | Centré sur D3D12 ; décompression GPU pour Vulkan **NON VÉRIFIÉ** → écarté pour l'instant |
| Ressources *sparse* (texturation virtuelle) | absentes de wgpu 30 (étude) → Vulkan brut | Vulkan natif | — | Q0 | Étape 4 ; pas de bibliothèque, composant maison |

## 5. Données réelles

| Donnée | Contenu | Licence (vérifiée) | Effet |
|---|---|---|---|
| **Gaia DR3** (ESA) | 1 811 709 771 sources ; 1 467 744 818 avec astrométrie complète (parallaxe) ; publié le 2022-06-13 ([ESA DR3](https://www.cosmos.esa.int/web/gaia/dr3)) | **CC BY-NC 3.0 IGO** ([licence Gaia](https://www.cosmos.esa.int/web/gaia-users/license)) | **Non commercial** : compatible avec un projet personnel à code privé (D10 ; contrainte levée par D128 : dépôt public, données redistribuées sous attribution pour un usage non commercial) ; bloquerait toute diffusion commerciale. Volume : sous-échantillonnage par magnitude à prévoir (budget disque Q-C) |
| **HYG** | ~10⁵ étoiles (déjà au prototype) | **CC BY-SA 4.0** (étude) | Partage à l'identique sur le fichier de données dérivé |
| **LOLA (Lune)** | GDR (grilles) et SLDEM2015 sur le PDS ([PDS LOLA](https://pds-geosciences.wustl.edu/missions/lro/lola.htm)) ; résolutions **NON VÉRIFIÉES** | Données NASA : « generally are not subject to copyright in the United States » ([NASA](https://www.nasa.gov/nasa-brand-center/images-and-media/)) | Relief réel de la Lune (E4) |
| **MOLA (Mars)** | MEGDR sur le PDS : produits et résolutions **NON VÉRIFIÉS** | idem | Relief de Mars |
| **SRTM / mosaïques USGS** | Relief terrestre ; mosaïques et MNT planétaires USGS Astrogeology | USGS : « considered to be in the U.S. Public Domain », crédit demandé ([USGS](https://www.usgs.gov/information-policies-and-instructions/copyrights-and-credits)) | Images non produites par l'USGS : licence propre |
| **Textures NASA (SVS, Blue Marble…)** | Imagerie | NASA, mêmes conditions ; tiers éventuels ; NASA interdit l'usage de son imagerie « for AI-generated images » | Vérifier chaque fichier (skill `celestial-data-sources`) |
| **Solar System Scope** | Textures du prototype | CC BY 4.0 (D14) | Écran de crédits |

## 6. Architecture logicielle : ECS, tâches, profilage, UI

### 6.1 ECS (modèle d'objets extensible, ENF-25)

| Brique | Langage, version | Licence | Qualité | Déterminisme | Commentaire |
|---|---|---|---|---|---|
| **bevy_ecs** (autonome) | Rust 0.20.0 (2026-10-08), majeure cassante par trimestre | MIT/Apache | Q0 | Ordonnanceur parallèle : ordre des systèmes non ordonnés explicitement **NON VÉRIFIÉ** → à figer pour `sim` | Puissant ; couplage au rythme de Bevy |
| **hecs** | Rust 0.11.2 (2026-10-04) | MIT/Apache | Q0 | Pas d'ordonnanceur : ordre maîtrisé par nous | Minimal, stable |
| **flecs** | C 99 / C++ v4.1.6 (2026-06-29), actif ; liaison Rust `flecs_ecs` 0.2.2 (2025-11, 3 225 téléchargements récents) | MIT (LICENSE lu) | Q0 | Ordonnanceur multithread **NON VÉRIFIÉ** | Mature en C/C++, jeune en Rust |
| **EnTT** | C++ 17 tag v4.0.0 (date **NON VÉRIFIÉE**), actif, 13 196 ★ | MIT | Q0 | Pas d'ordonnanceur intégré | Référence C++ |

Recommandation : **pas d'ECS dans `sim`** (tableaux SoA indexés, ordre fixe, déjà la forme du prototype) ; un ECS
seulement pour la scène et les catégories d'objets (ENF-25), choix reporté à l'ADR.

### 6.2 Tâches et parallélisme

| Brique | Langage, version | Licence | Déterminisme | Commentaire |
|---|---|---|---|---|
| **rayon** | Rust 1.12.0 (2026-04-14) | MIT/Apache | `sum` / `reduce` : ordre « not specified », flottants « not fully deterministic » ([docs.rs](https://docs.rs/rayon/latest/rayon/iter/trait.ParallelIterator.html)) → conforme à D4 seulement en partitionnant par corps cible (ce que fait le prototype) | Déjà retenu |
| **oneTBB** | C++ v2023.1.0 (2026-07-13), actif | Apache-2.0 | `parallel_deterministic_reduce` : mêmes découpes quel que soit le nombre de fils, résultat reproductible mais pouvant différer du séquentiel ([spec oneAPI](https://uxlfoundation.github.io/oneAPI-spec/spec/elements/oneTBB/source/algorithms/functions/parallel_deterministic_reduce_func.html)) | Déjà retenu (P-C) ; avantage réel sur rayon pour les réductions |
| **enkiTS** | C/C++ v1.12 (2026-07-04) | Zlib | Ordonnancement non déterministe (à partitionner nous-mêmes) | Léger, orienté jeu |
| **Taskflow** | C++ 17 v4.1.0 (2026-06-20) | MIT (LICENSE lu) | Graphe de tâches ; ordre des sommes à notre charge | Utile pour le graphe de frame |

Qualité : Q0 pour toutes (aucune approximation) ; latence : réduite si le fil physique reste découplé du rendu.

### 6.3 Profilage et débogage (Q0, conditions d'une consommation minimale mesurée)

| Brique | Version | Licence | Rust | C++ |
|---|---|---|---|---|
| **Tracy** (CPU, GPU Vulkan, mémoire, verrous) | v0.14.1 (2026-08-22), actif | BSD-3-Clause (LICENSE lu) | `tracy-client` 0.19.0 (2026-08-25) | natif |
| **RenderDoc** | v1.46 (2026-08-31) | MIT | indépendant du langage | idem |
| **Radeon GPU Profiler** | v2.7.1 (2026-10-06) | **NON VÉRIFIÉ** (pas de licence lue par l'API GitHub) | indépendant | idem |
| puffin (profileur Rust intégré) | 0.20.0 (2026-03-18) | MIT/Apache | natif | — |

Coût en exécution de Tracy par zone : **NON VÉRIFIÉ** ; instrumentation désactivable à la compilation dans les deux
langages, donc aucun coût en build de mesure finale.

### 6.4 Interface

| Brique | Version | Licence | Qualité / latence | Commentaire |
|---|---|---|---|---|
| **Dear ImGui** | v1.93.0 (étude, 2026-10-14) | MIT | Q0, mode immédiat | C++ natif ; Rust via `dear-imgui-rs` 0.20.0 (2026-10-12) |
| **egui** | **0.37.0 (2026-10-15)** (le prototype est en 0.36) | MIT/Apache | Q0 | Rust natif |
| egui_commonmark | 0.25.0 (exige egui ^0.36) | MIT/Apache | U2 (2026-11-14, Q5 A) | Crédits EF-34 en Markdown ; `default-features = false`, `pulldown_cmark` ; `cargo deny` ok |
| egui_kittest | =0.36.2 (dev) | MIT/Apache | U2 (2026-11-14) | Tests d'interface sans fenêtre ni GPU (e1, e3, e8, e10) ; `default-features = false` |
| **RmlUi** | 6.3 (2026-08-22), actif | MIT | Q0 | Interface « produit » HTML/CSS en C++ (menus, création de planètes) ; liaison Rust **NON VÉRIFIÉ** |
| **Slint** | 1.18.1 (2026-09-21) | **Triple licence** : GPL-3.0, *Royalty-free 2.0* (propriétaire autorisé sur bureau, gratuit, hors embarqué), commerciale | Q0 | Rust natif + API C++ ; licence *royalty-free* à consigner (conditions d'attribution **NON VÉRIFIÉ** dans le détail) |

## 7. Synthèse

### 7.1 Top 10 par gain / effort, classé selon D30b

Ordre : d'abord les briques **Q0 / Q+** (aucune perte), puis par gain / effort ; les briques **Qc** viennent
après, avec leur condition.

| Rang | Brique | Qualité | Gain | Effort | Pourquoi ce rang |
|---|---|---|---|---|---|
| 1 | **ANISE** (Rust) / **CSPICE** (C++) + noyaux **DE440** | Q+ | Éphémérides exactes à toute date sans pré-calcul Horizons ; base de validation (TOL) | Faible | Source primaire, gain de fidélité et de simplicité, coût quasi nul |
| 2 | **Tracy + RenderDoc + RGP** | Q0 | Condition de toute optimisation mesurée (CPU, GPU par passe, mémoire) | Faible (déjà installés, D29) | Sans mesure, « consommation minimale » est invérifiable |
| 3 | **CORE-MATH** (ou `libm` à défaut) dans `det_math` | Q+ | Transcendantes correctement arrondies : déterminisme inter-machines et précision maximale | Faible | Résout D3 par le haut ; coût en cycles à mesurer (§ 7.3) |
| 4 | **SIMD portable sur le noyau de forces** : Highway (C++) ; `wide` ou `pulp` (Rust) | Q0 | ×2 à ×4 théorique sur le débit physique (NON VÉRIFIÉ) | Moyen | Plus gros levier CPU pour 300 massifs + 10⁴ masses-tests ; Q0 sous D1 + D4 |
| 5 | **rayon / oneTBB** partitionnés par corps cible | Q0 | Parallélisme 6 cœurs déterministe (P-3 du prototype) | Faible (déjà au prototype) | Prouvé au prototype |
| 6 | **meshoptimizer** (réordonnancement, meshlets) | Q0 (réordonnancement) ; Qc (simplification ≤ 1 px) | Moins de travail de sommets, base du rendu piloté GPU et du LOD par grappes | Faible en C++, moyen en Rust | Standard de l'industrie, très actif |
| 7 | **Hillaire 2020** (+ **Bruneton** comme référence de validation) ; code donneur Bevy en Rust | Q0 après validation contre Bruneton | Atmosphère de la surface à l'espace en petites LUT | Moyen | Déjà au prototype ; qualité à prouver par comparaison |
| 8 | **Dear ImGui / egui** | Q0 | UI de développement et de mesure sans coût notable | Faible | Déjà au prototype |
| 9 | **KTX2 + BC7 / BC5 / BC6H + zstd** (KTX-Software, bc7enc_rdo) | Qc (seuil perceptuel à fixer) ; Q0 pour zstd seul | ×4 de VRAM sur les textures (8 vs 32 bpp), bande passante GPU | Faible à moyen | Gain majeur pour ENF-04 ; rangé après les Q0 à cause de la perte, bornée et mesurable |
| 10 | **FastNoise2** | Q0 en rendu ; déterminisme à prouver pour `procgen` | Bruit SIMD fusionné pour les planètes procédurales (E2-E4) | Faible en C++, moyen en Rust | Seule bibliothèque de bruit SIMD mature ; bit-identité inter-SIMD à tester |

Hors top 10 mais à retenir : **Rapier f64** / **Jolt** pour les corps rigides (E4-E5, déterministes inter-plateformes
documentés) ; **SPH-EXA** en oracle d'impacts hors ligne ; **fastgltf** (C++) ; **FSR 3.1 NativeAA / XeSS AA** en
option seulement si le banc montre zéro dégradation mesurable ; ray tracing matériel pour les ombres après mesure.
Écartés : FSR 4 (pas de Vulkan, RDNA 2 en 2027), ETC1S (Q−), modes de mise à l'échelle sous 1,0× (Q−), SPH en temps
réel (Qc / Q−), `std::simd` (nightly / MSVC non vérifié), exafmm-t, DualSPHysics, `cspice-sys` (LGPL).

### 7.2 Écart d'écosystème Rust / C++ (pour la note C5)

| Domaine | Rust | C++ | Avantage |
|---|---|---|---|
| Éphémérides, temps | ANISE natif, thread-safe ; hifitime | CSPICE (référence, état global) | **Rust** (léger) |
| Maths déterministes | `libm` maintenu par rust-lang ; `core-math` | port musl à intégrer ; CORE-MATH en C | Égal |
| SIMD | `wide`, `pulp`, `fearless_simd` (pas de `std::simd` stable) | Highway, xsimd, EVE | **C++** (Highway plus complet, dispatch éprouvé) |
| Corps rigides déterministes | Rapier f64 natif, déterminisme inter-plateformes | Jolt natif (liaisons Rust figées sur 5.0) | Égal (chaque langage a son moteur natif) |
| Parallélisme | rayon (pas de réduction déterministe) | oneTBB (`parallel_deterministic_reduce`), enkiTS, Taskflow | **C++** (léger) |
| Bruit procédural | liaison FastNoise2 jeune (552 téléchargements récents) | FastNoise2 natif | **C++** |
| Maillage | `meshopt` en retard sur la C 1.3 | meshoptimizer natif | **C++** |
| Textures | `ktx2` lecteur seul ; `basis-universal` figé 2023 | KTX-Software, basis_universal, bc7enc_rdo natifs | **C++** |
| Mise à l'échelle | aucune liaison maintenue | FSR 3.1 (Vulkan), XeSS (Vulkan) natifs | **C++** |
| glTF | `gltf` 1.4.1 (2024) | fastgltf, cgltf actifs | **C++** |
| Code donneur moteur | Bevy 0.20 (atmosphère Hillaire, rendu wgpu), big_space | OpenSpace (OpenGL, modules atmosphère / globe / galaxie) | **Rust** pour le rendu moderne (wgpu) ; C++ pour l'astro-visualisation |
| Profilage, UI | tracy-client, egui, liaison Dear ImGui | Tracy, Dear ImGui, RmlUi natifs | Égal à léger C++ |

**Lecture** : l'écart est réel mais **concentré sur les briques de rendu et d'assets** (bruit, maillage, textures,
mise à l'échelle, glTF), nécessaires surtout aux étapes 2 à 4 ; il est franchissable en Rust par FFI vers les
bibliothèques C / C++ (crates `cc` / `cmake` + `bindgen`), au prix d'un crate d'enveloppe `unsafe` par bibliothèque
et d'une compilation C++ dans `cargo`. Côté simulation (éphémérides, maths déterministes, corps rigides), l'écart
est nul ou favorable à Rust. **Note C5 proposée : inchangée, Rust 4 / C++ 5** (soit 2 points sur 100 en faveur de
C++, déjà comptés dans l'étude) ; elle ne passerait à 3 pour Rust que si l'on refusait toute FFI (question O3).

### 7.3 À mesurer dans un banc avant adoption (pas sur la foi des sources)

| # | Mesure | Pourquoi | Critère |
|---|---|---|---|
| B1 | Noyau de forces IAS15 en SIMD (SSE2, AVX2 par dispatch) vs scalaire | Gain non publié ; bit-identité SSE2 / AVX2 déduite, non prouvée | Hachage D7 identique ; gain consigné |
| B2 | CORE-MATH vs `libm` vs CRT : cycles et écart en ulp | Coût en cycles NON VÉRIFIÉ | Surcoût sur un pas IAS15 complet consigné |
| B3 | FastNoise2 : sortie bit-identique entre niveaux SIMD et entre deux lancements | Usage de FMA NON VÉRIFIÉ | Bit-identité (ENF-23) sinon exclu de `procgen` |
| B4 | BC7 / BC5 / BC6H vs non compressé sur les textures planétaires (métrique perceptuelle, ex. FLIP, outil et licence **NON VÉRIFIÉ**) | D30b : perte à borner | Seuil à proposer à l'owner |
| B5 | FSR 3.1 NativeAA et XeSS AA vs MSAA / référence suréchantillonnée, en mouvement | Traînées temporelles possibles | Zéro dégradation mesurable sinon rejet |
| B6 | Hillaire vs référence Monte-Carlo indépendante (remplace Bruneton, 2026-11-04 ; TOL-43 à 45) : écart de luminance ciel / limbe, temps GPU | Approximation de diffusion multiple | Écart sous un seuil à fixer ; coût consigné |
| B7 | Barnes-Hut maison : erreur de force vs θ contre la sommation directe | Approximation (Qc) | Erreur sous la tolérance du niveau ENF-22 |
| B8 | Ray query (ombres) sur RX 6700 vs ombres analytiques | Coût RDNA 2 NON VÉRIFIÉ | ENF-01 tenue |
| B9 | ANISE vs CSPICE : débit et écart sur 10⁵ requêtes DE440 | Chiffres du projet, pas les nôtres | Écart ≤ 1 mm ; débit consigné |
| B10 | Surcoût CPU wgpu vs Vulkan brut (déjà R-5 du prototype) | Couche d'abstraction | Consigné (prototype) |
| B11 | rayon vs oneTBB sur le noyau `per-target` | Équivalence supposée | Débit et bit-identité 1 / 6 fils |

## 8. Licences à surveiller (résumé)

| Brique / donnée | Licence | Conséquence |
|---|---|---|
| Gaia DR3 | CC BY-NC 3.0 IGO | Non commercial ; crédit |
| HYG | CC BY-SA 4.0 | Partage à l'identique des données dérivées |
| ANISE, hifitime | MPL-2.0 | Copyleft au fichier (nos modifications de leurs fichiers seulement) |
| `cspice-sys`, SWIFT, DualSPHysics | LGPL-3.0 / LGPL-2.1 | Écartés du binaire |
| REBOUND, GRSS | GPL-3.0 | Oracle hors ligne seulement (D02) |
| CSPICE | Règles NAIF | Pas de redistribution du toolkit brut sans accord |
| XeSS ; FSR 4 / SDK FidelityFX 2.x | Binaire seulement, sans modification | Composants fermés ; options, jamais au cœur |
| Slint | GPL-3.0 / Royalty-free 2.0 / commerciale | Royalty-free acceptable pour un bureau propriétaire, à consigner |
| zstd | BSD ou GPLv2 | Choisir BSD explicitement |
| KTX-Software, Compressonator | Multi-licences (REUSE) | Nomenclature `reuse spdx` à consigner |
| Imagerie NASA | Généralement hors copyright aux États-Unis | Pas d'aval implicite ; images de tiers à vérifier |

## 9. Décisions à soumettre à l'owner

| # | Question | Options | Recommandation |
|---|---|---|---|
| O1 | Catalogue d'étoiles réel au-delà de HYG | (A) Gaia DR3 sous CC BY-NC 3.0 IGO, sous-échantillonné, crédit ; (B) HYG seul ; (C) Gaia seulement pour calibrer la génération procédurale | **A** : projet personnel à code privé (D10, levé par D128 ; données NC redistribuées sous attribution), NC compatible ; à réexaminer seulement si une diffusion commerciale apparaît |
| O2 | Composants binaires fermés (XeSS, FSR 4) | (A) refusés ; (B) admis comme options désactivables hors du cœur, après banc B5 | **B** ; aujourd'hui seul FSR 3.1 (MIT) ou XeSS AA seraient candidats, et seulement en mode natif sans dégradation mesurée (D30b) |
| O3 | Bibliothèques C / C++ dans un moteur Rust (si Rust est retenu) | (A) admises par FFI dans des crates d'enveloppe isolés ; (B) Rust pur uniquement | **A** : ferme l'écart du § 7.2 (FastNoise2, meshoptimizer, KTX-Software, FSR 3.1) ; l'`unsafe` reste confiné aux enveloppes |
| O4 | Compression des textures sous D30b | (A) BC7 / BC5 / BC6H avec seuil perceptuel mesuré (B4), données quantitatives sans perte ; (B) aucune compression avec perte | **A** : facteur 4 en VRAM pour une perte bornée et vérifiée ; (B) reste possible texture par texture si le seuil n'est pas tenu |
