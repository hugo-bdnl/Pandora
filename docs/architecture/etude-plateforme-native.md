# Étude de plateforme native : Rust ou C++

_Version : 2026-10-15. Auteur : solution-architect. Statut : **étude, à décider par l'owner** (D23). Ce document
précède l'ADR de plateforme native (non écrit) qui remplacera ADR-0001, 0002, 0006 et 0007._

Toutes les versions et fonctionnalités de bibliothèques ci-dessous ont été vérifiées le **2026-10-15** (API crates.io,
API GitHub, docs.rs, pages officielles) ; la source suit chaque affirmation. Ce qui n'a pas pu être vérifié est
marqué **NON VÉRIFIÉ**. Les capacités GPU de la machine de référence ont été lues sur le PC de l'owner avec
`vulkaninfo` (lecture seule, aucun logiciel installé).

## 0. Cadre et entrées

- Objectifs U-01 à U-11 et contraintes C-01 à C-05 : [brief-v2-univers.md](../00-cadrage/brief-v2-univers.md).
- Décisions fermées : D22 (pivot natif), D23 (moteur maison ; candidats Rust et C++), D24 (ordre : système solaire
  + événements → création planètes / étoiles → galaxie procédurale → surfaces → vie), D25, D10 (0 €, assets libres,
  code privé, levé par D128), D18 (machine de référence) : [decisions-owner.md](../00-cadrage/decisions-owner.md).
- Exigences numériques : float64, SI, TDB, ICRF barycentrique, IAS15 + 1PN, déterminisme, snapshots avec état
  complet de l'intégrateur : [docs/physics/README.md](../physics/README.md),
  [modele-dynamique.md](../physics/modele-dynamique.md).
- ADR dont le fond reste valable quel que soit le langage : ADR-0003 (au niveau d'un système stellaire),
  ADR-0004, ADR-0005, ADR-0008/0009 (masses-tests à pas découplés ; « Worker » devient « thread »).
- **Écart signalé à un ADR accepté** : la recommandation § 4.3 remplace le *log depth buffer* d'ADR-0003 par un
  reverse-Z à plan lointain infini, et ajoute une couche de coordonnées hiérarchiques au-dessus du repère ICRF. Le
  futur ADR devra donc **remplacer partiellement ADR-0003** (le volet simulation SI / float64 / TDB / ICRF reste).
- Les modèles physiques ne changent pas avec le langage ; seul leur portage change.
- Décisions et exigences du recadrage v2 (commit `3086741`) prises en compte :
  - **D26** : 60 fps en qualité par défaut sur la machine de référence à **toutes les étapes** ; réglage « ultra »
    jusqu'à 30 fps minimum. Effet sur l'étude : le surcoût CPU de la couche graphique (C7, R-5) et le rendu piloté
    GPU (indirect, mesh shaders) comptent dès l'étape 1, puisque les étapes 3 à 5 ajoutent galaxie, surfaces et vie
    au même budget de frame.
  - **D27** : création hors des lois connues autorisée, extrapolée et marquée « hors domaine ». Sans effet sur le
    choix du langage ; impose un drapeau de domaine de validité dans le modèle de données (avec la provenance,
    ENF-24).
  - [exigences.md](../00-cadrage/exigences.md) : ENF-01 (fps médian ≥ 60, p99 ≤ 25 ms), ENF-03 (première frame
    ≤ 5 s), ENF-04 (VRAM ≤ 4 Go et RAM ≤ 4 Go en E1), ENF-21 (coordonnées multi-échelles, volume de 10²⁷ m,
    précision locale millimétrique), ENF-22 (niveaux de fidélité), ENF-23 (procédural déterministe), ENF-24
    (provenance), ENF-25 (modèle d'objets extensible), ENF-26 (scène de charge 300 massifs + 10⁴ masses-tests).
    Les critères du prototype (§ 5.3) reprennent ces seuils.
  - **EF-08 (politique de snapshots)** : l'ancienne politique (≈ 97 Mo, budget web d'ADR-0007 / budget-performance)
    est caduque ; elle sera **redéfinie dans l'ADR de plateforme native**, dans le budget mémoire d'ENF-04.

### Machine de référence (mesurée le 2026-10-15 sur le PC de l'owner)

| Élément | Valeur | Méthode |
|---|---|---|
| CPU | AMD Ryzen 5 5500, 6 cœurs physiques | `Get-CimInstance Win32_Processor` |
| RAM | 15,9 Go utilisables | `Win32_ComputerSystem` |
| GPU | AMD Radeon RX 6700, pilote propriétaire AMD 26.8.1, Vulkan `apiVersion` 1.4.315, conformité 1.4.0.0 | `vulkaninfo --summary` |
| Extensions utiles présentes | `VK_EXT_mesh_shader` (meshShader, taskShader = true), `VK_KHR_ray_tracing_pipeline`, `VK_KHR_ray_query`, `VK_KHR_acceleration_structure`, `VK_EXT_descriptor_indexing` (runtimeDescriptorArray, descriptorBindingPartiallyBound = true), `VK_EXT_descriptor_buffer`, `VK_KHR_dynamic_rendering` | `vulkaninfo` |
| Fonctionnalités utiles | shaderFloat64 = true, shaderInt64 = true, sparseBinding = true, sparseResidencyImage2D = true, timestampComputeAndGraphics = true | `vulkaninfo` |
| Déjà installé | Rust stable 1.99.0 (msvc, clippy, rustfmt, rust-analyzer, cargo-deny) ; Visual Studio Build Tools 2026 (MSVC 14.50.35717, CMake 4.1.2-msvc8 et Ninja intégrés, ASan, Windows 11 SDK 26100) ; Visual Studio Community 2026 sans charge C++ ; Git 2.45.1, Git LFS 3.5.1, Python, Node | `rustup show`, `vswhere`, versions des exécutables |

Conséquence : le matériel expose tout ce dont un moteur type SpaceEngine a besoin (mesh shaders, bindless, ray
tracing matériel, ressources sparse pour la texturation virtuelle). Le choix logiciel décide seul de l'accès.

## 1. Critères pondérés

Note de 1 (mauvais) à 5 (excellent). Score = Σ (note × poids) / 5, sur 100.

| # | Critère | Poids | Ce qui est évalué |
|---|---|---|---|
| C1 | Adéquation au développement par agents IA | **20** | Erreurs détectées à la compilation (mémoire, concurrence, types), qualité et format machine des diagnostics, une seule commande pour build / test / lint, temps de build incrémental, reproductibilité des dépendances |
| C2 | Rendu GPU moderne | 15 | Accès à compute, mesh shaders, bindless, ray tracing, ressources sparse (texturation virtuelle des surfaces, étape 4), outils de débogage GPU |
| C3 | Double précision et multi-échelle | 10 | float64 CPU, types vectoriels f64, types unitaires, aide à des coordonnées hiérarchiques (surface → univers) |
| C4 | Parallélisme et déterminisme de la physique | 15 | Absence de courses de données garantie ou détectable, sémantique flottante maîtrisée (contractions FMA, fonctions transcendantes), bibliothèques de parallélisme |
| C5 | Écosystème | 10 | Maths, UI immédiate, fenêtrage, chargement d'assets (images, KTX2, glTF), éphémérides SPICE, temps TDB |
| C6 | Tests et CI | 10 | Harnais intégré, tests de propriétés, instantanés, bancs, sanitizers, CI sur Windows |
| C7 | Performance brute | 5 | Débit CPU de la physique, surcoût CPU de la couche graphique |
| C8 | Licences (0 €, code privé, levé par D128) | 5 | Licences permissives ou à copyleft limité au fichier ; outils gratuits pour un particulier |
| C9 | Pérennité | 10 | Stabilité des API, rythme des ruptures, maintenance active, normalisation |

C1 pèse le plus : tout le code sera écrit par des agents travaillant en texte, sans IDE ni débogueur interactif ;
chaque classe d'erreur rejetée par le compilateur est une classe d'erreur qu'aucun agent n'a à diagnostiquer à
l'exécution. C8 pèse peu parce que toutes les variantes passent (§ 2.6) : c'est un filtre, pas un discriminant.

## 2. Comparaison

### 2.1 Variantes

| Code | Variante | Couche graphique |
|---|---|---|
| **R-W** | Rust + wgpu | wgpu 30.0.1 (Vulkan sous Windows), avec trappe d'accès au Vulkan brut par `wgpu-hal` |
| R-A | Rust + ash | ash (liaisons Vulkan brutes) + gpu-allocator |
| **C-V** | C++ + Vulkan direct | Vulkan-Hpp (RAII) + Vulkan Memory Allocator + vk-bootstrap |
| C-L | C++ + couche d'abstraction | Diligent Engine (bgfx écarté, voir § 2.2) |

### 2.2 État des bibliothèques graphiques (vérifié 2026-10-15)

| Bibliothèque | Version, date | Licence | Faits pertinents | Sources |
|---|---|---|---|---|
| wgpu | 30.0.1 (2026-08-22) ; majeures 27 (2025-10-01), 28 (2025-12-17), 29 (2026-03-18), 30 (2026-07-01) | MIT OR Apache-2.0 | Mesh shaders complets sur Vulkan depuis v28, complétés DX12/Metal en v30 ; ray query **expérimental** (« may have major bugs », `EXPERIMENTAL_RAY_QUERY`) ; pipelines de ray tracing expérimentaux (`EXPERIMENTAL_RAY_TRACING_PIPELINE`) ; bindless par `binding_array` (`TEXTURE_BINDING_ARRAY`, `BUFFER_BINDING_ARRAY`, `PARTIALLY_BOUND_BINDING_ARRAY`) ; `SHADER_F64` Vulkan seulement, avec l'avertissement « 16 à 64 fois plus lent » ; `PIPELINE_CACHE`, `TIMESTAMP_QUERY`, `SUBGROUP`. **Aucune fonctionnalité sparse / tiled** dans `Features` 30.0.1 ni issue ouverte trouvée. Trappe : `Device::as_hal`, `create_texture_from_hal`, `create_buffer_from_hal`, `vulkan::Buffer::raw_handle` (v30). Une majeure avec ruptures d'API environ tous les 3 mois | [crates.io/crates/wgpu](https://crates.io/crates/wgpu) ; [CHANGELOG v30.0.1](https://github.com/gfx-rs/wgpu/blob/v30.0.1/CHANGELOG.md) ; [docs.rs wgpu-types 30.0.1 Features](https://docs.rs/wgpu-types/30.0.1/wgpu_types/struct.Features.html) ; [docs.rs wgpu 30.0.1 Device](https://docs.rs/wgpu/30.0.1/wgpu/struct.Device.html) ; [issue mesh shaders #7197](https://github.com/gfx-rs/wgpu/issues/7197) |
| ash | Dernière publication **0.38.0+1.3.281 (2024-04-01)** ; branche `master` active (en-têtes Vulkan 1.4.352 depuis 2026-05-20, dernier commit 2026-07-27), non publiée | MIT OR Apache-2.0 | Liaisons fines générées depuis `vk.xml` : tout Vulkan, tout en `unsafe`. Utiliser Vulkan 1.4 impose une dépendance git sur `master` | [crates.io/crates/ash](https://crates.io/crates/ash) ; [Changelog ash master](https://github.com/ash-rs/ash/blob/master/Changelog.md) ; [commits](https://github.com/ash-rs/ash/commits/master) |
| gpu-allocator | 0.28.0 (2025-09-26) | MIT OR Apache-2.0 | Allocateur mémoire Vulkan / DX12 en Rust | [crates.io/crates/gpu-allocator](https://crates.io/crates/gpu-allocator) |
| Vulkan SDK (LunarG) | 1.4.363.0 (Windows) | Composants open source (Apache-2.0 pour la plupart) **NON VÉRIFIÉ composant par composant** | Couches de validation, `vulkaninfo`, glslang, Slang, GFXReconstruct ; SDK 1.4.341.0 (2026-02) a ajouté le profil *Roadmap 2026* et `VK_EXT_descriptor_heap` | [vulkan.lunarg.com/sdk/latest.json](https://vulkan.lunarg.com/sdk/latest.json) ; [annonce 1.4.341.0](https://www.lunarg.com/lunarg-releases-vulkan-sdk-1-4-341-0/) |
| Vulkan-Hpp | tag v1.4.365 | Apache-2.0 | Liaisons C++ officielles Khronos, poignées RAII (`vk::raii`), module C++20 optionnel | [github.com/KhronosGroup/Vulkan-Hpp](https://github.com/KhronosGroup/Vulkan-Hpp) |
| Vulkan Memory Allocator | v3.4.0 (2026-06-04) | MIT | Allocateur de référence (AMD GPUOpen) | [releases VMA](https://github.com/GPUOpen-LibrariesAndSDKs/VulkanMemoryAllocator/releases) |
| vk-bootstrap | tag v1.4.365 | MIT | Initialisation instance / device / swapchain | [github.com/charles-lunarg/vk-bootstrap](https://github.com/charles-lunarg/vk-bootstrap) |
| Diligent Engine | Dernière release **v2.5.6 (2024-09-02)** ; dépôt actif (push 2026-10-05) | Apache-2.0 | Annoncés par le projet : mesh shaders (2.4f), ray tracing (2.4g), bindless (2.4b), ray query et compute asynchrone (2.5), ressources sparse (2.5.1) | [releases Diligent](https://github.com/DiligentGraphics/DiligentEngine/releases) ; [Khronos, v2.5](https://www.khronos.org/news/permalink/diligent-engine-v2.5-ray-queries-async-compute-wave-operations-and-more-60bd604038f475.20053797) ; [gamedev.net, 2.5.1 sparse](https://comic.gamedev.net/forums/topic/710973-diligent-engine-251-sparse-resource-variable-rate-shading-emscripten-platform) |
| bgfx | Pas de release taguée (diffusion continue) ; dépôt actif | BSD-2-Clause | Les drapeaux `BGFX_CAPS_*` de `defines.h` n'ont **ni mesh shader, ni ray tracing, ni bindless** (compute, indirect, VRS présents) : écarté pour U-01 / U-08 | [defines.h](https://github.com/bkaradzic/bgfx/blob/master/include/bgfx/defines.h) |
| Slang (langage de shaders) | v2026.19 (2026-09-29) | Apache-2.0 WITH LLVM-exception | Compile vers SPIR-V ; utilisable en C++ et, hors ligne, en Rust (SPIR-V passé à ash ou à wgpu via `PASSTHROUGH_SHADERS`) | [releases Slang](https://github.com/shader-slang/slang/releases) ; [LICENSE](https://github.com/shader-slang/slang/blob/master/LICENSE) |

### 2.3 Écosystème hors graphique (vérifié 2026-10-15)

| Besoin | Rust | C++ |
|---|---|---|
| Maths f64 | glam 0.34.1 (`DVec3`, `DMat4`), MIT/Apache ; nalgebra 0.35.0, Apache-2.0 | GLM 1.0.3 (2025-12-31, `dvec3`), MIT ou *Happy Bunny* |
| UI immédiate | egui 0.36.2 (2026-09-08) + egui-wgpu / egui-winit 0.36.2, MIT/Apache ; egui-ash-renderer 0.13.0 (MIT) pour R-A ; liaisons Dear ImGui `dear-imgui-rs` 0.20.0 | Dear ImGui v1.93.0 (2026-10-14), MIT, backends Vulkan / GLFW / SDL3 / Win32 inclus |
| Fenêtrage | winit 0.30.13 (Apache-2.0) ; sdl3 0.20.0 ; glfw 0.63.0 | SDL 3.4.18 (Zlib), GLFW 3.5.1 (Zlib) |
| Images, textures GPU | image 0.25.10 ; ktx2 0.5.0 (Apache-2.0) ; basis-universal 0.3.1 (**dernière publication 2023-11**) | KTX-Software v4.4.2 ; basis_universal v2_50 (2026-08-03) |
| glTF | gltf 1.4.1 (2024-05) | **NON VÉRIFIÉ** (cgltf, tinygltf non consultés) |
| SPICE / éphémérides | ANISE 0.10.6 (MPL-2.0, Rust pur ; lit SPK/BPC, validé contre SPICE sur >100 000 requêtes DE440 selon le projet ; CK, SCLK, DSK non pris en charge) ; hifitime 4.3.1 (temps TDB, MPL-2.0) ; cspice-sys 1.0.4 (LGPL-3.0, liaison à CSPICE) | CSPICE (NAIF) : gratuit, usage commercial autorisé, inclusion dans un outil autorisé, redistribution du toolkit brut interdite sans accord |
| Parallélisme | rayon 1.12.0 (MIT/Apache) ; `std::thread::scope` | `std::thread`, `std::jthread` ; oneTBB **NON VÉRIFIÉ** |
| Profilage | tracy-client 0.19.0 → Tracy v0.14.1 | Tracy v0.14.1 |
| Tests | `cargo test` intégré ; cargo-nextest 0.9.148 ; proptest 1.12.0 ; insta 1.49.0 ; criterion 0.8.2 ; Miri (nightly) pour le code `unsafe` | CTest (CMake) ; Catch2 v3.16.1 (BSL-1.0) ; GoogleTest v1.18.0 (BSD-3) ; ASan MSVC |
| Dépendances | Cargo + `Cargo.lock` (natif) ; cargo-deny (licences) déjà installé | vcpkg (MIT, manifeste + *baseline*) ou CMake FetchContent ; CMake 4.4.4 |

Sources : API crates.io (`/api/v1/crates/<nom>`, champs version, licence, date) pour chaque crate ; API GitHub
(`/repos/<dépôt>/releases/latest`) pour chaque projet C++ ; [ANISE](https://github.com/nyx-space/anise) ;
[règles NAIF](https://naif.jpl.nasa.gov/naif/rules.html) ; [GLM copying.txt](https://github.com/g-truc/glm/blob/master/copying.txt).

### 2.4 Faits sur les langages (déterminisme, sûreté, outillage)

| Sujet | Rust | C++ (MSVC 14.50 sous Windows) | Sources |
|---|---|---|---|
| Arithmétique de base | IEEE 754-2008 « avec des réserves sur les NaN » ; aucune contraction FMA implicite (la sémantique stricte l'exclut, RFC 3514) ; `mul_add` explicite | `/fp:precise` ne génère plus de contraction par défaut depuis VS 2022 17.0 ; GCC contracte par défaut (`-ffp-contract=fast`) ; défaut de Clang **NON VÉRIFIÉ** (sources divergentes) → drapeaux à figer | [RFC 3514](https://rust-lang.github.io/rfcs/3514-float-semantics.html) ; [MS C++ blog, /fp:contract](https://devblogs.microsoft.com/cppblog/the-fpcontract-flag-and-changes-to-fp-modes-in-vs2022/) ; [fil GCC 2023](https://gcc.gnu.org/pipermail/gcc/2023-September/242467.html) |
| Fonctions transcendantes | `sin`, `exp`, `powf`, `cbrt`… : « précision non déterministe […] varie selon la plateforme, la version de Rust » ; `sqrt` et `mul_add` correctement arrondis et garantis stables ; crate `libm` 0.2.16 (Rust pur, MIT) pour des résultats identiques partout | Dépend de la CRT ; aucune garantie normative ; bibliothèque mathématique maison ou portable nécessaire pour un rejeu inter-machines | [std f64](https://doc.rust-lang.org/std/primitive.f64.html) ; [crates.io/crates/libm](https://crates.io/crates/libm) |
| Courses de données | Interdites à la compilation hors `unsafe` (`Send` / `Sync`) | Détectables seulement à l'exécution ; MSVC ne propose qu'ASan (depuis 16.9) ; `/fsanitize=thread` et `undefined` absents (listés comme « futurs ») | [Rust Book ch. 16](https://doc.rust-lang.org/book/ch16-00-concurrency.html) ; [MS Learn, AddressSanitizer](https://learn.microsoft.com/en-us/cpp/sanitizers/asan) |
| Chaîne sous Windows | rustup (msvc) exige les MSVC Build Tools + Windows SDK, déjà présents | MSVC Build Tools 2026 ; MSVC publie tous les 6 mois (mai / novembre), 14.51 par défaut depuis VS 18.6 | [rustup, Windows MSVC](https://rust-lang.github.io/rustup/installation/windows-msvc.html) ; [MS C++ blog, cadence MSVC](https://devblogs.microsoft.com/cppblog/new-release-cadence-and-support-lifecycle-for-msvc-build-tools) |
| Licence des outils | Rust : MIT/Apache | VS Community / Build Tools : gratuits pour un développeur individuel, y compris pour des applications commerciales | [Visual Studio Community](https://visualstudio.microsoft.com/vs/community/) ; [Q&A Build Tools](https://learn.microsoft.com/en-us/answers/a/757679) |
| IAS15 existant | Aucune implémentation Rust pure trouvée ; `librebound-sys` = liaison à REBOUND (GPL-3.0) | REBOUND (C, GPL-3.0), GRSS (C++, GPL-3.0) | [recherche docs.rs](https://docs.rs/librebound-sys) ; API GitHub `hannorein/rebound`, `rahil-makadia/grss` |

Conséquence commune : IAS15 est **porté en salle blanche** depuis notre TypeScript (777 lignes pour `ias15.ts`,
~7 500 lignes pour tout `sim-core` avec tests, branche `feat/perf-prototype`) dans les deux langages ; REBOUND reste
un oracle hors ligne (ADR-0002, inchangé sur ce point).

**Développement par agents** : aucune étude contrôlée comparant la génération de code Rust et C++ par des LLM
avec retour du compilateur n'a été trouvée (recherche du 2026-10-15). Les seules mesures publiées portent sur la
traduction C → Rust, où le retour compilateur + tests améliore les modèles faibles de 17 %
([SACTOR, arXiv:2503.12511](https://arxiv.org/pdf/2503.12511)). Le jugement de C1 repose donc sur les mécanismes
ci-dessus (erreurs rejetées à la compilation, outillage unifié) et **doit être confirmé par les métriques du
prototype** (§ 5.4). Contre-argument non chiffré : le corpus public de code Vulkan et moteur 3D est
majoritairement en C++ (tutoriel officiel Khronos en C++, [docs.vulkan.org/tutorial](https://docs.vulkan.org/tutorial/latest/03_Drawing_a_triangle/00_Setup/00_Base_code.html)) ;
l'effet sur la qualité du code produit par les agents est **NON VÉRIFIÉ**.

### 2.5 Grille de notation

| Critère (poids) | R-W Rust + wgpu | R-A Rust + ash | C-V C++ + Vulkan | C-L C++ + Diligent |
|---|---|---|---|---|
| C1 Agents (20) | **5** : sûreté mémoire et concurrence à la compilation, API graphique sûre validée par wgpu, `cargo` unique | 3 : cœur sûr, mais tout le rendu en `unsafe` ; erreurs Vulkan vues à l'exécution (couches de validation) | 2 : UB et courses non détectés à la compilation ; CMake + vcpkg ; diagnostics de templates verbeux | 2 : idem C++, API plus courte |
| C2 GPU (15) | 3 : mesh shaders, bindless OK ; ray tracing expérimental ; pas de sparse ; trappe `as_hal` | **5** : tout Vulkan 1.4 | **5** : tout Vulkan 1.4, exemples officiels | 3 : fonctionnalités annoncées mais release taguée de 2024 |
| C3 Précision (10) | 4 | 4 | 4 | 4 |
| C4 Parallélisme / déterminisme (15) | **5** : pas de course, pas de FMA implicite, `libm` portable | **5** | 3 : course détectable par TSan seulement hors MSVC ; drapeaux FP à figer | 3 |
| C5 Écosystème (10) | 4 : egui, glam, winit, ANISE ; Dear ImGui via liaison | 4 | **5** : Dear ImGui, CSPICE, OpenSpace, KTX-Software natifs | **5** |
| C6 Tests / CI (10) | **5** : harnais intégré, proptest, insta, criterion | **5** (+ Miri utile pour l'`unsafe`) | 3 : Catch2 / GTest + CTest à câbler, ASan seul | 3 |
| C7 Performance (5) | 4 : surcoût CPU de validation wgpu **NON VÉRIFIÉ** (à mesurer) | 5 | 5 | 5 |
| C8 Licences (5) | 5 | 5 | 5 | 5 |
| C9 Pérennité (10) | 3 : une majeure wgpu cassante par trimestre | 3 : ash sans publication depuis 2024-04 | **5** : Vulkan Khronos + C++ ISO | 3 : release taguée ancienne |
| **Score / 100** | **85** | **84** | 76 | 66 |

**Sensibilité.** Si l'owner ramène C1 à 10 et monte C2 à 25 : R-A 88, C-V 82, R-W 81. Rust reste en tête dans
tous les cas ; seul le choix wgpu ou ash bascule. C++ ne passe devant que si l'on suppose en plus que les agents
ne sont pas plus efficaces en Rust, ce que le prototype mesure.

### 2.6 Licences (C8)

Toutes les dépendances envisagées sont MIT, Apache-2.0, BSD, Zlib ou BSL-1.0, compatibles avec un code privé (contrainte levée par D128 ; elles le restent avec le code public sous `MIT OR Apache-2.0`, D132).
Points d'attention : ANISE et hifitime sont **MPL-2.0** (copyleft au niveau du fichier : seules nos modifications
de leurs fichiers seraient à publier, en cas de distribution) ; `cspice-sys` est LGPL-3.0 (à éviter, préférer ANISE
ou CSPICE lié directement) ; REBOUND et GRSS sont GPL-3.0 (oracle seulement) ; catalogue d'étoiles HYG :
**CC BY-SA 4.0** ([LICENSE](https://github.com/astronexus/HYG-Database/blob/main/LICENSE)), à consigner dans
`assets/LICENSES.md` avant usage (le fichier de données dérivé reste CC BY-SA ; effet sur le code : aucun,
interprétation **NON VÉRIFIÉE** juridiquement).

## 3. Ce qu'on retient d'OpenSpace et de big_space (sans les adopter)

**OpenSpace** (C++, MIT, v0.22.0 du 2026-06-12, ~17,7 Mo de C++ et 0,8 Mo de GLSL selon l'API GitHub) :

- *Dynamic scene graph* (Axelsson et al. 2017, [CGF 36(3)](https://diglib.eg.org/handle/10.1111/cgf13202)) : le
  repère de référence suit l'objet d'intérêt de la caméra, qui devient l'origine ; analyse de la propagation des
  erreurs de précision dans le pipeline ; pas de plans proche / lointain classiques. À reprendre : origine attachée
  au corps visé (cohérent avec ADR-0003 « ancrage + décalage »).
- *GlobeBrowsing* ([TVCG 2017, doi:10.1109/TVCG.2017.2743958](https://doi.org/10.1109/TVCG.2017.2743958)) : LOD
  par tuiles sur ellipsoïde avec flux de tuiles ; référence pour l'étape 4 (surfaces).
- Atmosphère : module `atmosphere` dérivé du *Precomputed Atmospheric Scattering* de Bruneton (commentaires de
  `atmospheredeferredcaster.cpp`) ; le code de Bruneton est BSD-3
  ([dépôt](https://github.com/ebruneton/precomputed_atmospheric_scattering)), réutilisable avec attribution.
  Alternative documentée : Hillaire, *UnrealEngineSkyAtmosphere* (MIT,
  [dépôt](https://github.com/sebh/UnrealEngineSkyAtmosphere)).
- Architecture en modules (`modules/` : atmosphere, globebrowsing, galaxy, gaia, exoplanets…) et SPICE comme
  dépendance de premier rang (`ext/CMakeLists.txt`).
- À ne **pas** reprendre : OpenGL (choix historique), taille et orientation « visualisation de données ». OpenSpace
  positionne les corps par éphémérides et non par intégration N-corps : **NON VÉRIFIÉ** dans le code, sans effet sur
  la décision.

**big_space** (Rust, MIT/Apache, 0.13.0 du 2026-10-08, plugin Bevy 0.19) : coordonnées absolues = cellule de grille
entière imbriquable (i8 à i128) + `Transform` f32 local ; « précision suffisante pour des maillages de la taille d'un
proton à l'échelle de l'univers observable », pas de dérive, hachage spatial des cellules
([README](https://github.com/aevyrie/big_space)). À reprendre : l'idée cellule entière + décalage, et le hachage
spatial pour la galaxie (étape 3). À ne pas adopter : couplage à Bevy (moteur exclu par D23) ; big_space 0.13 suit
Bevy 0.19 alors que Bevy 0.20 est sorti le même jour, ce qui illustre le coût d'un couplage à un moteur tiers.

## 4. Recommandation

### 4.1 En bref

**Rust, avec wgpu comme couche graphique et une trappe Vulkan brute (`wgpu-hal`, ash) pour ce que wgpu n'expose
pas**, sous réserve du prototype de départage (§ 5). Raisons, par ordre de poids :

1. **Agents (C1, C4, C6)** : le compilateur Rust rejette les erreurs mémoire et les courses de données que les
   agents produiraient en C++ et qu'aucun outil MSVC ne détecte (pas de TSan / UBSan). La physique multithread
   (ADR-0009, k threads de masses-tests) est précisément le code où ces erreurs coûtent le plus. `cargo`
   unifie build, tests, bancs, lint et licences sans configuration.
2. **Déterminisme** : pas de contraction FMA implicite, `sqrt` garanti, `libm` en Rust pur pour les
   transcendantes : le rejeu bit à bit (EF-31, ENF-08) devient atteignable même entre machines x86-64, ce qu'aucune
   variante C++ n'offre sans bibliothèque mathématique maison.
3. **GPU (C2)** : wgpu couvre mesh shaders, bindless et compute dès maintenant ; les manques (ray tracing stable,
   ressources sparse pour la texturation virtuelle des surfaces) ne sont nécessaires qu'aux étapes 3-4 et restent
   accessibles par `as_hal` sans changer de langage. Le module de rendu est isolé du cœur, donc un passage complet
   de wgpu à ash ne toucherait qu'un crate.

### 4.2 Ce qui pourrait inverser la recommandation (suivi par le prototype)

| Risque | Signal mesurable | Repli |
|---|---|---|
| Les agents s'enlisent sur le *borrow checker* (graphe de scène, ECS) | Itérations compilation → correction par tâche, § 5.4 | Conception orientée données (indices, arènes) ; sinon C-V |
| Ruptures d'API wgpu trimestrielles | Coût de migration v29 → v30 lu dans le CHANGELOG ; épinglage de version | Mettre à jour une fois par étape, pas en continu ; ou R-A |
| Surcoût CPU de wgpu sur de nombreux appels de dessin | Banc 10⁴ objets, § 5.3 R-5 | Rendu piloté GPU (indirect), sinon R-A |
| Fonction GPU indispensable absente de wgpu | Recensement à chaque étape | `as_hal` ; R-A pour le module concerné |
| Temps de build Rust pénalisant pour les agents | Build incrémental, § 5.4 | Découpage en crates, éditeur de liens rapide |

### 4.3 Architecture indépendante du langage (à figer dans l'ADR)

- **Cœur de simulation sans GPU** (`sim-core`) : SI, float64, TDB, ICRF barycentrique par système (ADR-0003),
  IAS15 + 1PN, événements (ADR-0005), masses-tests à pas découplés (ADR-0009) ; testable en ligne de commande.
- **Coordonnées hiérarchiques** : position universelle = cellule entière `i64³` de côté 2⁴⁰ m (≈ 1,1 × 10¹² m)
  + décalage float64 local (|x| ≤ 2³⁹ m, ulp ≈ 1,2 × 10⁻⁴ m). Portée : 2⁶³ × 2⁴⁰ m ≈ 10³¹ m, au-delà de
  l'univers observable (~4,4 × 10²⁶ m de rayon) et du volume de 10²⁷ m exigé par ENF-21. Ordre de grandeur : un float64 absolu seul a une ulp de 2¹⁷ m
  ≈ 131 km à 10²¹ m (échelle galactique), d'où la cellule. Un système stellaire simulé vit dans une cellule
  d'ancrage ; sa dynamique interne reste en ICRF float64 (ADR-0003 inchangé à ce niveau).
- **Rendu relatif caméra** : soustraction en entier + float64 sur CPU, envoi en float32 ; **reverse-Z, plan
  lointain infini, profondeur D32 flottante** au lieu du log depth (le log depth désactive l'early-Z, ADR-0003) :
  la précision relative devient quasi constante avec la distance
  ([Reed, *Depth Precision Visualized*](https://developer.nvidia.com/content/depth-precision-visualized)). Bevy,
  sur wgpu, utilise déjà `perspective_infinite_reverse`
  ([projection.rs](https://github.com/bevyengine/bevy/blob/main/crates/bevy_camera/src/projection.rs)).
- **Physique sur CPU** : float64 GPU déconseillé par wgpu lui-même (16 à 64 × plus lent, doc `SHADER_F64`).
- **Règles de déterminisme** : pas de contraction FMA implicite, pas de `fast-math`, transcendantes via un module
  unique (`libm`), aucune réduction flottante parallèle d'ordre variable (paralléliser par corps, sommer dans un
  ordre fixe), snapshots avec état complet de l'intégrateur.

## 5. Prototype de départage

### 5.1 Format

Deux prototypes **au périmètre identique, en parallèle, limités dans le temps** : **P-R** (Rust + wgpu) et
**P-C** (C++ 20 + Vulkan 1.3/1.4 via Vulkan-Hpp RAII, VMA, vk-bootstrap, GLFW ou SDL3, Dear ImGui, Catch2,
CMake + vcpkg). Même spécification, mêmes données, même protocole de mesure. Code jetable : seul le résultat compte.

Arborescence et propriétaires (aucun fichier partagé en écriture) :

| Dossier | Propriétaire | Contenu |
|---|---|---|
| `proto/rust/` | agent de dev Rust (rendu + physique, deux agents si parallélisés : `sim` et `render` en crates séparés) | Variante P-R |
| `proto/cpp/` | agent de dev C++ (même découpage `sim/`, `render/`) | Variante P-C |
| `proto/shared/` | orchestrateur (lecture seule pour les agents de dev) | Textures, catalogue d'étoiles, état initial JSON, références TS |
| `docs/specs/` (spec du prototype) | orchestrateur / product-owner | Critères § 5.3 |
| Protocole et résultats de mesure | qa-engineer | Rapport de campagne |

### 5.2 Périmètre minimal (identique pour les deux)

1. Fenêtre 1920 × 1080, Vulkan, couches de validation actives en debug, panneau d'UI immédiate (fps, temps GPU par
   passe, position caméra, échelle).
2. Terre texturée (textures Solar System Scope, CC BY 4.0, D14) avec **atmosphère** à diffusion précalculée
   (Bruneton BSD-3 ou Hillaire MIT, au choix de l'agent, licence consignée), Lune, Soleil comme source de lumière ;
   HDR + tonemapping.
3. **Champ d'étoiles** : catalogue HYG (~10⁵ étoiles, CC BY-SA 4.0) en sprites, positions 3D réelles,
   magnitude → luminosité (EF-43) ; une « galaxie » factice de 10⁶ points procéduraux, chacun fonction pure de
   (graine, identifiant de cellule, version du générateur) (ENF-23).
4. **Caméra** : coordonnées hiérarchiques du § 4.3 ; trajectoire scriptée de 2 m au-dessus de la surface terrestre
   jusqu'à 10²⁶ m et retour, en 60 s, plus navigation libre ; scène synthétique ENF-21 (objets placés à 0, 10²¹ et
   10²⁶ m de l'origine).
5. **IAS15 porté** depuis `feat/perf-prototype` (`ias15.ts`, coefficients, sommation compensée, polynôme de pas,
   Newton + 1PN) avec ses tests (Kepler, conservation, 1PN) ; état initial `r1` (14 corps, Horizons) et banc
   `bench` (300 corps) ; physique dans un thread dédié, rendu échantillonné sans couper les pas.
6. **Une trappe** dans P-R : lecture des fonctionnalités Vulkan brutes et un *dispatch* compute en Vulkan brut via
   `as_hal` (preuve que la trappe fonctionne).

Hors périmètre : événements, masses-tests, UI riche, i18n, ombres, surfaces procédurales, niveaux de fidélité
(ENF-22), provenance (ENF-24). La scène de charge complète d'ENF-26 (300 massifs + 10⁴ masses-tests) exige le
portage d'ADR-0009 : elle est mesurée en E1.1, pas au prototype ; le prototype n'en mesure que la partie massive
(`bench`, P-2 et P-3), qui plafonnait déjà le débit en TypeScript.

### 5.3 Critères go / no-go (PC de l'owner, 1080p, build release)

Critères **éliminatoires** : une variante qui en rate un est écartée (sauf si les deux échouent : analyse et retour
à l'owner).

| # | Critère | Seuil | Mesure |
|---|---|---|---|
| P-1 | Fidélité du portage IAS15 | Tests TOL-10 à TOL-19 de [tolerances.md](../physics/tolerances.md) passent ; écart à la référence TypeScript sur `r1`, 100 ans, ≤ 1 m par corps (bien sous TOL-20 : 1 km à 100 ans). Bit-identité avec TS : consignée, non exigée | Script de comparaison sur l'état final JSON |
| P-2 | Débit mono-thread | `r1` massif ≥ 1,5 × la référence TS **re-mesurée le même jour sur le même PC** (référence du 2026-10-12 : 14,9 an/s) ; `bench` ≥ 1,5 × TS (référence : 0,445 an/s) | Chronométrage de 10 ans simulés, 5 répétitions, médiane |
| P-3 | Parallélisme déterministe | `bench` avec forces parallélisées sur 6 threads : accélération ≥ 3 × ; état final **bit-identique** entre 1 et 6 threads | Hachage SHA-256 de l'état final |
| P-4 | Déterminisme | Deux exécutions : états bit-identiques ; debug et release : consigné | Hachage de l'état |
| R-1 | Temps de frame (ENF-01, D26) | Trajectoire caméra complète, qualité par défaut, capture 60 s : fps médian ≥ 60 et p99 ≤ 25 ms (seuils ENF-01) ; **marge pour les étapes 3 à 5 (D26)** : médiane GPU ≤ 6 ms, consignée, éliminatoire seulement si les deux variantes la ratent d'un facteur > 1,5 | Requêtes de timestamp GPU + horloge CPU, 3 passes |
| R-2 | Précision multi-échelle (ENF-21) | Deux objets distants de 10 km placés à 0, 10²¹ et 10²⁶ m de l'origine : distance relative exacte à ≤ 1 mm ; caméra fixe à 1 m d'un objet de 1 m placé à 10²⁶ m : tremblement ≤ 0,5 px sur 60 s ; aucun Z-fighting entre deux surfaces séparées de 1 m vues à 10 m ; aller-retour de la trajectoire caméra : retour à ≤ 1 mm du départ | Projection CPU du repère, capture d'écran, test de profondeur dédié |
| R-3 | Ressources (ENF-03, ENF-04) | VRAM ≤ 4 Go et RAM du processus ≤ 4 Go (pic sur 60 s) ; première frame interactive ≤ 5 s (médiane de 5 essais, SSD) | Compteur Windows *GPU Process Memory*, mémoire du processus, horodatage |
| P-5 | Procédural déterministe (ENF-23) | Galaxie factice : 10⁴ objets générés dans deux ordres de visite → paramètres bit-identiques ; deux lancements → bit-identiques | Hachage des paramètres |
| R-4 | Validation | Zéro erreur des couches de validation Vulkan sur toute la trajectoire | Journal |
| R-5 | Surcoût CPU graphique | 10⁴ objets dessinés individuellement : temps CPU de soumission consigné (comparatif, non éliminatoire ; poids accru par D26) | Tracy |

### 5.4 Critères de départage (comparatifs, si les deux variantes passent)

| Métrique agent | Mesure |
|---|---|
| Itérations « build en échec → corrigé » par lot | Journaux d'agents |
| Défauts trouvés après « terminé » (tests, revue, plantages) | Revue de code + rapport QA |
| Plantages ou corruptions mémoire à l'exécution | Journal ; ASan pour P-C, Miri sur l'`unsafe` de P-R |
| Temps de build propre et incrémental (modification d'un fichier de l'intégrateur) | Chronométrage ; cible ≤ 15 s incrémental |
| Temps de la suite de tests | Chronométrage |
| Jetons consommés par lot (D12) | Panneau de consommation |
| Lignes de code et nombre de dépendances | `tokei` ou équivalent, `cargo tree` / manifeste vcpkg |

Règle : la grille du § 2.5 est recalculée avec les notes C1, C6 et C7 révisées d'après ces mesures. Écart
< 5 points : la recommandation (Rust) s'applique. Résultat présenté à l'owner avec les chiffres.

### 5.5 Durée estimée

Estimation **NON VÉRIFIÉE** (pas de précédent de projet natif ici), en jours-agent par variante :

| Lot | Contenu | Jours-agent |
|---|---|---|
| L0 | Squelette, build, CI locale, tests vides | 0,5 |
| L1 | Fenêtre, initialisation GPU, UI de mesure | 1 |
| L2 | Coordonnées hiérarchiques + caméra + reverse-Z | 1,5 |
| L3 | Planète texturée + atmosphère + HDR | 2,5 |
| L4 | Champ d'étoiles + galaxie factice | 1 |
| L5 | Portage IAS15 + 1PN + tests + bancs | 2 |
| L6 | Campagne de mesure (qa-engineer) | 1 |
| | **Total par variante** | **≈ 9,5** |

Les deux variantes en parallèle : **≈ 2 semaines calendaires**, plus 1 à 2 jours d'analyse. Temps de l'owner :
≈ 1 h d'installation, ≈ 1 h de campagne de mesure sur son PC, ≈ 30 min de revue visuelle.

### 5.6 Outillage à installer sur le PC de l'owner (Windows 11)

Déjà présents (aucune action) : Rust stable 1.99.0 msvc avec clippy, rustfmt, rust-analyzer, cargo-deny ; Visual
Studio Build Tools 2026 avec MSVC 14.50, CMake 4.1.2 et Ninja intégrés, ASan, Windows 11 SDK 26100 ; Git 2.45.1 et
Git LFS ; Python.

| # | Outil | Version vérifiée (2026-10-15) | Pour | Commande ou source |
|---|---|---|---|---|
| 1 | Vulkan SDK (LunarG) | 1.4.363.0 | Les deux (couches de validation, Slang, glslang) | [vulkan.lunarg.com/sdk/home](https://vulkan.lunarg.com/sdk/home) ou `winget install KhronosGroup.VulkanSDK` (identifiant winget **NON VÉRIFIÉ**) |
| 2 | RenderDoc | v1.46 | Les deux (capture et débogage GPU) | [renderdoc.org](https://renderdoc.org/) |
| 3 | Tracy (profileur, interface) | v0.14.1 | Les deux | [github.com/wolfpld/tracy/releases](https://github.com/wolfpld/tracy/releases) |
| 4 | Mise à jour Rust | stable courant | P-R | `rustup update stable` |
| 5 | cargo-nextest | 0.9.148 | P-R | `cargo install cargo-nextest --locked` |
| 6 | Miri (optionnel) | nightly | P-R, code `unsafe` | `rustup toolchain install nightly --component miri` |
| 7 | Composant vcpkg de Visual Studio | intégré à VS 2026 | P-C | Visual Studio Installer → Build Tools 2026 → Modifier → `Microsoft.VisualStudio.Component.Vcpkg` |
| 8 | Composant Clang de Visual Studio (clang-tidy, clang-format) | intégré à VS 2026 | P-C | `Microsoft.VisualStudio.Component.VC.Llvm.Clang` |
| 9 | Radeon GPU Profiler (optionnel) | **NON VÉRIFIÉ** | Analyse fine GPU AMD | [gpuopen.com](https://gpuopen.com/rgp/) |

Les bibliothèques (wgpu, egui, Dear ImGui, VMA…) sont récupérées par `cargo` et `vcpkg` au build : rien à
installer à la main.

## 6. Décisions à soumettre à l'owner

| # | Question | Options | Recommandation |
|---|---|---|---|
| Q1 | Format du prototype | (A) deux variantes en parallèle P-R / P-C ; (B) Rust seul, décision sur l'étude ; (C) trois variantes avec Rust + ash | **A** : seule façon de mesurer le critère agents (C1), le plus lourd ; coût ≈ 2 × 9,5 jours-agent |
| Q2 | Pondération | (A) celle du § 1 (agents 20 %) ; (B) GPU prioritaire (agents 10 %, GPU 25 %) | **A** ; la sensibilité (§ 2.5) montre que Rust reste devant dans les deux cas |
| Q3 | Couche graphique Rust | (A) wgpu + trappe `as_hal` ; (B) ash dès le départ | **A** : moins de code `unsafe` pour les agents ; ash seulement si le prototype ou l'étape 4 l'exige |
| Q4 | Portée du déterminisme | (A) même binaire, même machine (comme avant) ; (B) même binaire, toute machine x86-64 | **A** comme exigence, avec les règles du § 4.3 qui rendent B atteignable plus tard sans réécriture |
