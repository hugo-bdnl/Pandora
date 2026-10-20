# Spec 002 — Prototype de départage natif : Rust + wgpu contre C++ 20 + Vulkan

_Version : 2026-10-15. Statut : **prête pour découpage** par l'orchestrateur. Auteur : solution-architect._
_Sources : décisions owner D18, D22 à D29 ([decisions-owner.md](../00-cadrage/decisions-owner.md)) ;
[etude-plateforme-native.md](../architecture/etude-plateforme-native.md) § 4 et § 5 ; [exigences.md](../00-cadrage/exigences.md)
(ENF-01, 03, 04, 05, 20, 21, 23, EF-43) ; [tolerances.md](../physics/tolerances.md) et [validation.md](../physics/validation.md) ;
code de référence TypeScript de la branche `feat/perf-prototype` (commit `ab5f12b`). Format repris de la spec 001 (caduque)._

Décisions de l'orchestrateur appliquées : pondération A (critère agents = 20 %) ; couche Rust = wgpu + accès Vulkan direct
(trappe `as_hal`) ; déterminisme **exigé** à binaire et machine identiques, avec des règles qui laissent possible le
déterminisme sur toute machine x86-64 (§ 2.4).

**Écarts signalés à des ADR acceptés** (prototype jetable, aucun ADR modifié ici) : le prototype utilise un reverse-Z à plan
lointain infini et non le *log depth buffer* d'ADR-0003 ; il est natif alors qu'ADR-0001, 0002, 0006 et 0007 décrivent le
web (rendus caducs de fait par D22). L'ADR de plateforme native, écrit après ce prototype, remplacera ces ADR.

## 1. Objectif et règles d'équité

Produire **les mesures** qui départagent Rust + wgpu (variante **rs**) et C++ 20 + Vulkan-Hpp / VMA (variante **cpp**),
puis appliquer la grille du § 9. Le code est **jetable** : seul le résultat compte ; il reste sur sa branche et n'est pas
fusionné dans `main` (seuls ce document, le rapport de validation et les résultats résumés le sont).

Règles d'équité (sans elles, le critère « agents » n'a pas de sens) :

1. Même périmètre, mêmes critères, mêmes données, même ordre de lots, même définition d'agent (même modèle) pour les deux
   variantes. Les lots homologues sont lancés **dans le même message** de l'orchestrateur, avec un brief identique à la
   section « langage » près.
2. Un agent d'une variante **ne lit jamais** le dossier de l'autre variante (`proto/rs/` ou `proto/cpp/`). Les deux lisent
   librement la référence TypeScript, `docs/` et `proto/shared/`.
3. L'orchestrateur ne corrige jamais lui-même du code sous `proto/rs/` ou `proto/cpp/` : toute correction passe par l'agent
   propriétaire et est comptée (§ 6).
4. Par lot : 1 appel initial + au plus 2 appels de correction. Au-delà, le lot est marqué « dépassement » ; l'orchestrateur
   peut continuer, mais le dépassement est consigné. Durée totale bornée à **3 semaines calendaires** à partir du lancement
   de L0 ; à l'échéance, les CA non tenus d'une variante sont FAIL.
5. Le lot GT (trappe Vulkan, Rust seulement) est exclu du calcul comparatif des métriques agents.

## 2. Périmètre identique

### 2.1 Fonctionnel

| # | Élément | Détail |
|---|---|---|
| F1 | Fenêtre et GPU | Fenêtre Windows, zone client 1920 × 1080, Vulkan 1.3+ sur la RX 6700 ; modes de présentation `immediate` (mesures) et `fifo` ; couches de validation actives en debug ; requêtes de timestamp GPU par passe |
| F2 | UI de mesure | Panneau d'UI immédiate : fps, temps CPU de frame, temps GPU par passe, temps TDB simulé, distance caméra (m, notation scientifique), compteur de bornages d'horloge |
| F3 | Coordonnées hiérarchiques | Position universelle = cellule `i64³` de côté **2⁴⁰ m** + décalage `f64³` normalisé (`|décalage| ≤ 2³⁹ m` par axe) ; le barycentre du système solaire est à l'origine de l'univers (cellule 0, décalage 0) ; rendu relatif caméra (soustraction cellule entière + f64 sur CPU, envoi en f32) |
| F4 | Profondeur | Reverse-Z, plan lointain infini, D32 flottant, plan proche ≤ 0,05 m |
| F5 | Corps | Terre texturée (jour, nuit, normale, spéculaire), Lune texturée, Soleil émissif (texture) et source de lumière directionnelle ; 11 autres corps de `r1` en sphères à albédo uni, à leur rayon réel ; orientations IAU de `orientation.ts` (sources citées dans ce fichier) |
| F6 | Atmosphère | Diffusion atmosphérique de la Terre par la méthode de **Hillaire 2020** (LUT de transmittance, de diffusion multiple, *sky-view*, perspective aérienne), visible du sol et de l'espace ; paramètres terrestres pris dans la publication ou son code de référence (MIT), source citée dans le code ; HDR RGBA16F + tonemapping ACES (approximation de Narkowicz 2015) ; pas de bloom, pas de MSAA |
| F7 | Champ d'étoiles | Catalogue HYG (sous-ensemble préparé au lot S2), ~10⁵ étoiles en sprites, positions 3D réelles (parsec → m) placées dans le repère universel, flux ∝ 10^(−0,4 m), couleur depuis B−V ; le Soleil du catalogue est exclu |
| F8 | Galaxie factice | 10⁶ points procéduraux (1 000 régions × 1 000 objets) produits par le générateur du § 2.3 ; **factice, non physique** (aucune donnée réelle, aucune source requise) |
| F9 | Physique | Portage d'IAS15 (Gauss-Radau, sommation compensée y compris sur `t`, critère de pas PRS23, ε = 10⁻⁹), Newton + 1PN solaire avec réaction, depuis `src/sim-core/integrators/ias15.ts`, `ias15-coefficients.ts`, `compensated-sum.ts`, `forces/force-kernel.ts`, `constants/constants.ts` ; deux noyaux de force : `pairwise` (paires i < j, ordre du TS) et `per-target` (somme par corps cible sur j croissant, parallélisable) ; `snapshot` / `restore` de l'état complet de l'intégrateur |
| F10 | Fil physique | La physique tourne sur un fil distinct du rendu ; elle avance « en avance » de l'horloge de présentation et publie les polynômes des pas acceptés ; le rendu évalue la sortie dense au temps présenté **sans jamais couper un pas** (`stepTo` n'est jamais appelé par l'horloge) ; bornage d'horloge compté |
| F11 | Scénarios de l'application | `path`, `free`, `jitter`, `zfight`, `drawcalls`, `shots`, `stars` (§ 4.3) |
| F12 | Trappe Vulkan (**rs seulement**) | Lecture de fonctionnalités Vulkan brutes (`VkPhysicalDeviceMeshShaderFeaturesEXT`, `VkPhysicalDeviceFeatures.sparseBinding`) et un *dispatch* compute enregistré en Vulkan brut (ash) sur le device de wgpu via `as_hal`, écrivant un tampon relu ensuite par wgpu |

Hors périmètre : masses-tests et ADR-0009, événements, collisions, snapshots applicatifs (EF-08), UI riche, i18n, ombres,
bloom, surfaces procédurales, niveaux de fidélité (ENF-22), provenance (ENF-24), lunes autres que la Lune, chargement
d'éphémérides par année.

### 2.2 Scènes et données (identiques, préparées une fois dans `proto/shared/`)

| Fichier | Contenu | Origine |
|---|---|---|
| `data/scenes/r1-massive.json` | 14 corps EF-02 à T0 = 2026-01-01 00:00 TDB, champs `formatVersion`, `name`, `epochTdbS`, `primaryIndex`, `bodies[] {id, name, gmM3PerS2, radiusM, positionM[3], velocityMPerS[3]}` | `public/data/perf/scene-r1.json` de `feat/perf-prototype`, champ `particles` retiré, rien d'autre modifié |
| `data/scenes/bench-massive.json` | 300 corps (14 + 286 synthétiques), même schéma | `scene-bench.json`, `particles` retiré |
| `data/fixtures/horizons/t0-2026-01-01.json`, `t0-plus-365.25d.json` | Vecteurs Horizons (jamais régénérés depuis un simulateur) | `tests/fixtures/horizons/` de la branche, copie binaire |
| `data/body-parameters.json` | Rayons et paramètres des corps | `tests/fixtures/body-parameters.json`, copie |
| `reference/ts/r1-100y.json` | États TS de `r1`, IAS15 ε = 10⁻⁹, 1PN activé, noyau du TS, échantillonnés chaque année julienne de 0 à 100 ans, + nombre de pas et itérations moyennes | Calculé au lot S1 depuis la branche |
| `reference/ts/bench-10y.json` | Idem `bench`, 10 ans | Lot S1 |
| `reference/ts/throughput-<AAAA-MM-JJ>.json` | Débit TS massif seul (`r1`, `bench`), 10 ans simulés, 5 répétitions, médiane | Lot S1, re-mesuré au lot Q3 |
| `assets/textures/*.png` | Terre (jour, nuit, normale, spéculaire), Lune, Soleil : conversion PNG 8 bits sans perte des WebP de `assets/textures/` (même résolution) | Lot S2 |
| `assets/catalog/hyg-subset.csv` | Colonnes `id, x_pc, y_pc, z_pc, mag, ci, proper` (repère équatorial du catalogue) ; magnitude limite consignée | Lot S2 ; licence **CC BY-SA 4.0** consignée dans `assets/LICENSES.md` avant ajout |
| `data/MANIFEST.json`, `assets/MANIFEST.json` | Pour chaque fichier : SHA-256, origine (chemin + commit ou URL), date, transformation appliquée | S1, S2 |

Tout fichier de `proto/shared/` est **en lecture seule** pour les agents de variantes.

### 2.3 Générateur procédural (algorithme imposé, pour comparer aussi les deux variantes entre elles)

Arithmétique entière non signée 64 bits modulo 2⁶⁴ (Rust `wrapping_*`, C++ `std::uint64_t`).

- `mix(z)` = finaliseur SplitMix64 : `z ^= z >> 30; z *= 0xBF58476D1CE4E5B9; z ^= z >> 27; z *= 0x94D049BB133111EB; z ^= z >> 31`.
- Clé d'objet : `k = mix(mix(mix(mix(seed) ^ region) ^ index) ^ version)`.
- Uniforme n° j : `u_j = (mix(k + (j + 1) × 0x9E3779B97F4A7C15) >> 11) × 2⁻⁵³` (f64 dans [0 ; 1)).
- Centre de région : `c_r = ((2u_0 − 1) × 5 × 10²⁰, (2u_1 − 1) × 5 × 10²⁰, (2u_2 − 1) × 2,5 × 10¹⁹)` m, avec la clé `mix(mix(mix(seed) ^ region) ^ version)` ; (précision orchestrateur 2026-10-16 : `5 × 10²⁰` et `2,5 × 10¹⁹` sont des constantes f64 uniques, une seule multiplication ; mélange `shuffle` = Fisher-Yates descendant, `j = next() % (i+1)`, flux SplitMix64 `état += γ` puis `mix(état)`, état initial = graine) ;
  objet : `c_r + (2u_0 − 1, 2u_1 − 1, 2u_2 − 1) × 10¹⁸` m par axe, puis conversion en (cellule, décalage) :
  `cellule = floor(x / 2⁴⁰)`, `décalage = x − cellule × 2⁴⁰` (exact). Luminosité relative `u_3`, couleur `u_4`.
- API : `generate(seed: u64, region: u64, index: u64, version: u32) -> GalaxyObject { cell: [i64; 3], offset_m: [f64; 3], luminosity_rel: f64, color_u: f64 }` (même signature en C++).
- Hachage des paramètres : SHA-256 des octets little-endian de (`cell` ×3 i64, `offset_m` ×3, `luminosity_rel`, `color_u`) de
  chaque objet, dans l'ordre canonique (région croissante, puis index croissant), **quel que soit l'ordre de visite**.
- Ordres de visite : `forward`, `reverse`, `shuffle:<graine>` (Fisher-Yates piloté par un flux SplitMix64 de cette graine).

Aucune fonction transcendante : le générateur n'utilise que `+ − × /`, `floor` et des entiers.

### 2.4 Règles de déterminisme (les deux variantes)

| # | Règle | Contrôle |
|---|---|---|
| D1 | Aucune contraction FMA implicite, aucun mode *fast-math* ; FMA explicite interdit dans `sim` et `procgen` | rs : pas de `-C target-cpu` ni de `target-feature` dans `.cargo/config.toml` ; cpp : `/fp:precise`, ni `/fp:fast` ni `/fp:contract` (lu dans `compile_commands.json`) ; test « garde FMA » : valeurs lues à l'exécution pour lesquelles `fl(a×b)+c ≠ fma(a,b,c)`, résultat attendu = non fusionné |
| D2 | Cible x86-64 de base (SSE2), pas d'`/arch:AVX*` ni `target-cpu=native` sur tout le binaire | Inspection des drapeaux (qa) |
| D3 | Fonctions transcendantes (`pow`, `exp`, `log`, `sin`, `cos`, `cbrt`…) **uniquement** via un module `det_math` : rs = crate `libm` ; cpp = implémentation portable intégrée au dépôt (port de la libm de musl, MIT, ou équivalent à licence consignée). `sqrt` IEEE autorisé. Raison côté C++ : la CRT MSVC x64 choisit à l'exécution une implémentation FMA3 des transcendantes selon le processeur, et Microsoft prévient que les résultats peuvent différer entre machines avec et sans FMA3 ([MS Learn, `_set_FMA3_enable`](https://learn.microsoft.com/th-th/cpp/c-runtime-library/reference/get-fma3-enable-set-fma3-enable?view=msvc-170)) | rs : `clippy.toml` `disallowed-methods` (`f64::powf`, `powi`, `exp`, `ln`, `sin`, `cos`, `cbrt`, `mul_add`…) ; cpp : script qa de recherche sur `sim/` et `procgen/` |
| D4 | Pas de réduction flottante d'ordre variable : le parallélisme partitionne les **corps cibles** ; chaque somme suit l'ordre des indices | Test CA-14 (1, 2, 3, 6 fils bit-identiques) |
| D5 | Aucune dépendance à l'horloge, à l'ordonnancement des fils, à l'ordre d'itération d'une table de hachage, à une adresse mémoire ou à de la mémoire non initialisée | Revue + CA-15 |
| D6 | Drapeaux FTZ / DAZ du MXCSR à 0 sur le fil physique (vérifié au démarrage du fil, échec explicite sinon) | Test |
| D7 | Hachage d'état : SHA-256 des octets little-endian de `t_TDB_s`, puis pour chaque corps dans l'ordre de la scène `x, y, z, vx, vy, vz, GM` (f64) | Contrat § 4.2 |

## 3. Arborescence, propriétaires, build

### 3.1 Arborescence et propriétaire unique

Branche de travail proposée : `feat/proto-departage`, créée depuis `main` après fusion de `docs/pivot-univers`.
« render-dev principal » = l'instance qui exécute L0, G1, G2, G5 (et GT) d'une variante ; « render-dev G4 » peut être une
seconde instance (§ 5.2).

| Chemin | Propriétaire | Remarque |
|---|---|---|
| `.gitignore` (racine) | orchestrateur | Ajouts avant L0 : `proto/rs/target/`, `proto/cpp/build/`, `proto/cpp/vcpkg_installed/`, `proto/results/**/raw/` |
| `assets/LICENSES.md` | render-dev (lot S2) | Entrées HYG et PNG dérivés |
| `proto/shared/data/`, `proto/shared/reference/` | qa-engineer (S1) | Lecture seule après S1 |
| `proto/shared/assets/` | render-dev (S2) | Lecture seule après S2 |
| `proto/tools/` (journaliseur, harnais, scripts TS de référence, tests du harnais) | qa-engineer (S0, S1, Q1) | |
| `proto/results/agent-log/<variante>-<lot>.jsonl` | écrit par `logged.py`, lancé **par l'agent du lot** | Un fichier par lot : un seul écrivain |
| `proto/results/agent-metrics.csv` | orchestrateur | § 6 |
| `proto/results/acceptance-<variante>/`, `proto/results/campaign-<date>/` | qa-engineer (Q2, Q3) | |
| `docs/specs/002-prototype-departage-natif.validation.md` | qa-engineer (Q2 à Q4) | Rapport de validation |
| **Variante rs** `proto/rs/` | | |
| `Cargo.toml` (workspace), `Cargo.lock`, `rust-toolchain.toml` (1.99.0), `.cargo/config.toml`, `clippy.toml`, `deny.toml`, `rustfmt.toml`, `README.md` | render-dev principal rs (L0), **gelés** ensuite | Modification = demande à l'orchestrateur, exécutée par le propriétaire, hors parallèle |
| `crates/sim/`, `crates/procgen/`, `crates/sim-cli/` | physics-dev rs | Physique, générateur, CLI `pandora-sim` |
| `crates/coords/`, `crates/app/`, `crates/render/` sauf les sous-dossiers ci-dessous | render-dev principal rs | Coordonnées hiérarchiques, caméra, fenêtre, graphe de frame, UI, scénarios |
| `crates/render/src/{planet,atmosphere,tonemap}/`, `crates/render/shaders/{planet,atmosphere,tonemap}/` | render-dev principal rs (G3) | |
| `crates/render/src/{stars,galaxy}/`, `crates/render/shaders/{stars,galaxy}/` | render-dev G4 rs | |
| `crates/app/src/scenario/stars.rs` (rs) ; `app/src/scenario/stars.*` (cpp, créé par G4) | render-dev G4 x | Amendement orchestrateur 2026-10-15 : scénario `stars` réattribué à G4 |
| `crates/render/src/hal_trap.rs` | render-dev principal rs (GT) | Seul fichier autorisé à contenir `unsafe` |
| **Variante cpp** `proto/cpp/` | | |
| `CMakeLists.txt`, `CMakePresets.json`, `vcpkg.json`, `vcpkg-configuration.json`, `cmake/`, `.clang-format`, `.clang-tidy`, `x.cmd`, `README.md` | render-dev principal cpp (L0), **gelés** ensuite | Idem rs |
| `sim/`, `procgen/`, `sim-cli/` (dont `sim/det_math/` et son code tiers) | physics-dev cpp | |
| `coords/`, `app/`, `render/` sauf les sous-dossiers ci-dessous | render-dev principal cpp | |
| `render/src/{planet,atmosphere,tonemap}/`, `render/shaders/{planet,atmosphere,tonemap}/` | render-dev principal cpp (G3) | |
| `render/src/{stars,galaxy}/`, `render/shaders/{stars,galaxy}/` | render-dev G4 cpp | |

Pour qu'aucun fichier ne soit partagé entre lots parallèles, **L0 crée tous les modules et sous-dossiers** avec leurs API
vides (§ 4) : rs déclare tous les `mod` dans `lib.rs` et les dépendances complètes de chaque crate dans son `Cargo.toml`
(`--locked` partout, donc `Cargo.lock` n'est plus modifié) ; cpp utilise `file(GLOB_RECURSE … CONFIGURE_DEPENDS)` par
module et déclare tous les ports dans `vcpkg.json`. G1 crée le graphe de frame avec un emplacement par passe
(`atmosphere_lut`, `planets`, `atmosphere`, `stars`, `galaxy`, `tonemap`, `ui`) appelant une fonction de chaque
sous-dossier : G3 et G4 ne remplissent que leurs sous-dossiers. Les agents ne committent pas ; l'orchestrateur commit
après chaque lot accepté (`feat(proto-rs): …`, `feat(proto-cpp): …`).

### 3.2 Pile imposée par variante

| Besoin | rs | cpp |
|---|---|---|
| Langage, chaîne | Rust 1.99.0 (msvc) | C++ 20, MSVC 14.50 (`cl`), CMake + Ninja de VS Build Tools 2026 ; clang-cl pour clang-tidy seulement |
| Graphique | wgpu 30.0.x ; ash à la version dont dépend wgpu-hal (lue dans `Cargo.lock`) pour GT | Vulkan-Hpp RAII (SDK 1.4.363.0), VMA 3.4, vk-bootstrap |
| Shaders | WGSL ; tous validés par naga dans un test (`cargo nextest`) | GLSL 4.60 compilé en SPIR-V par `glslc` du SDK à la compilation (étape CMake) |
| Fenêtre, UI | winit 0.30, egui 0.36 (+ egui-wgpu, egui-winit) | GLFW 3.5, Dear ImGui (backends GLFW + Vulkan) |
| Maths | glam 0.34 (`DVec3`) | GLM 1.0 (`dvec3`) |
| Parallélisme | rayon 1.12 (`ThreadPoolBuilder::num_threads`) | oneTBB (`task_arena` de k fils) via vcpkg |
| Tests | `cargo nextest` | Catch2 v3 + CTest |
| Divers | serde_json, sha2, clap, image (PNG), libm | nlohmann-json, SHA-256 (port vcpkg ou code tiers à licence consignée), stb_image |
| Dépendances | Cargo + `Cargo.lock` ; `cargo deny` | vcpkg de VS (manifeste + *baseline*), triplet `x64-windows` |
| Sûreté | `#![forbid(unsafe_code)]` dans tous les crates sauf `render` ; `unsafe` limité à `hal_trap.rs` | Preset `asan` (`/fsanitize=address`) pour les tests et l'application |

Versions exactes figées au lot L0 et consignées dans le `README.md` de chaque variante.

### 3.3 Commandes (lancées depuis la racine de la variante)

| Action | rs (`proto/rs/`) | cpp (`proto/cpp/`, `x.cmd` charge `vcvars64.bat`) |
|---|---|---|
| **Commande unique de test** | `cargo nextest run --workspace --locked` | `x.cmd workflow dev` (= `cmake --workflow --preset dev` : configure + build + ctest) |
| Lint | `cargo clippy --workspace --all-targets --locked -- -D warnings` puis `cargo fmt --check` | Build `dev` en `/W4 /WX /permissive-` ; `clang-format --dry-run --Werror` |
| Release | `cargo build --workspace --release --locked` | `x.cmd workflow release` |
| Sanitizer | — | `x.cmd workflow asan` |

Répertoires de build séparés par agent pour éviter les verrous : `logged.py` fixe `CARGO_TARGET_DIR=proto/rs/target/<agent>`
et `PANDORA_AGENT=<agent>` ; les presets CMake utilisent `binaryDir = ${sourceDir}/build/$env{PANDORA_AGENT}-${presetName}`.
La suite de tests complète d'une variante doit durer ≤ 5 min (profils d'optimisation des tests fixés en L0).

**Journalisation obligatoire** : toute compilation, vérification, lint ou exécution de tests est lancée par
`python proto/tools/logged.py --variant rs|cpp --lot <lot> --agent <agent> --kind build|check|test|lint|run -- <commande>`
(Python 3.12.10 présent, bibliothèque standard seulement). Ligne JSONL écrite : début (ISO 8601), durée (s), code de sortie,
type, commande, nombre d'erreurs et d'avertissements (motifs `error[E…]` / `error:` de rustc, `error C…` / `error LNK…` / `fatal
error` de MSVC, échecs de tests), première ligne d'erreur (≤ 300 caractères).

## 4. Contrats communs (pour coder harnais et variantes en parallèle)

### 4.1 API internes (figées en L0, mêmes noms dans les deux langages)

| Module | API minimale | Propriétaire |
|---|---|---|
| `sim` | `Ias15::new(config{eps, pn, kernel, threads})`, `reset(initial)`, `step()`, `step_to(t)`, `state()`, `snapshot()`, `restore()`, `dense_output_into(t, pos, vel)` ; `load_scene(path)` ; `state_hash(state)` | physics-dev |
| `sim::runner` | `start(scene, config, warp_years_per_s) -> Handle` ; `Handle::sample_into(t_tdb_s, positions_out) -> Sample{clamped: bool}` ; `Handle::stats() -> {t_sim, steps, clamp_count, busy_ratio}` ; `stop()` | physics-dev |
| `procgen` | `generate(...)` (§ 2.3), `params_hash(objects)` | physics-dev |
| `coords` | `UniversePos{cell: [i64;3], offset_m: [f64;3]}`, `CELL_SIZE_M = 2⁴⁰`, `add(dvec3)`, `sub(a, b) -> dvec3`, `normalize()`, `to_camera_relative_f32(cam) -> vec3` | render-dev |
| `app` | Interface `BodySource { positions_at(t, out) }` : faux source (positions figées de `r1`) jusqu'à G5, puis adaptateur `sim::runner` | render-dev |

### 4.2 CLI `pandora-sim` (même syntaxe dans les deux variantes)

- `pandora-sim run --scene <fichier> --years <f64> [--eps 1e-9] [--pn on|off] [--kernel pairwise|per-target] [--threads <k>] [--sample-years <f64>] [--slices <n>] [--snapshot-at-years <f64>] --out <fichier>`
- `pandora-sim procgen --seed <u64> --regions <n> --per-region <m> --version <u32> --order forward|reverse|shuffle:<u64> --out <fichier>`
- Défauts de `run` (amendement orchestrateur 2026-10-16) : `--eps 1e-9`, `--pn on`, `--kernel pairwise`, `--threads 1` ; valeurs effectives recopiées dans la sortie ; une durée ou un pas d'échantillonnage nul après arrondi au temps TDB est refusé en code 2.
- Arguments invalides : refus explicite, code 2 ; erreur d'exécution : code 1 ; aucune valeur par défaut silencieuse hors celles listées.
- Sortie `run` (JSON, flottants en représentation aller-retour) : `schema: "pandora-state/1"`, `variant`, `build` (`debug`|`release`),
  `gitCommit`, `scene`, `eps`, `pn`, `kernel`, `threads`, `samples[] {tTdbS, stateSha256, bodies[] {id, positionM[3], velocityMPerS[3]}}`,
  `final` (même forme), `stepCount`, `meanIterations`, `integrationWallS` (intégration seule, chargement exclu), `yearsPerS`.
- Sortie `procgen` : `schema: "pandora-procgen/1"`, paramètres d'appel, `count`, `paramsSha256`, `generationWallS`.

### 4.3 Exécutable `pandora-proto` (application)

Options : `--scenario path|free|jitter|zfight|drawcalls|shots|stars`, `--scene r1`, `--duration-s 60`, `--warmup-s 10`,
`--present immediate|fifo`, `--validation on|off`, `--warp-years-per-s <f64>`, `--out-dir <dossier>`.

| Scénario | Contenu |
|---|---|
| `path` | Caméra ancrée à la Terre, direction fixe ICRF ; altitude `h(t) = 2 m × (5 × 10²⁵)^u(t)`, `u(t) = (1 − cos(2π t / 60 s)) / 2` : de 2 m au-dessus de la surface jusqu'à 10²⁶ m puis retour en 60 s ; regard vers le centre de la Terre ; physique `r1` à 1 an/s |
| `free` | Navigation souris / clavier (démonstration, non mesurée) |
| `jitter` | Cube de 1 m placé à 10²⁶ m de l'origine, caméra fixe à 2 m du centre du cube (amendé 2026-10-18 : à 1 m, sous 60° de champ, le masque touche le bord) ; physique `r1` à 1 an/s pendant 60 s ; lecture GPU du masque du cube à chaque frame, centroïde écrit dans `centroid.csv` |
| `zfight` | Deux quadrilatères parallèles distants de 1 m vus à 10 m sous 30°, l'avant rouge, l'arrière bleu, d'abord à l'origine puis à 10²⁶ m ; nombre de pixels bleus dans l'empreinte du rouge (bord de 2 px exclu) écrit par frame dans `zfight.csv` |
| `drawcalls` | 10⁴ cubes dessinés par 10⁴ appels de dessin individuels ; temps CPU de soumission par frame. Amendement orchestrateur 2026-10-20 (définition commune CA-28) : scène sans corps ni fil physique ; `cpu_submit_ms` mesuré du début de la préparation des instances (conversion relative caméra, écriture des uniformes / push constants) jusqu'au retour de la soumission à la file (`queue submit`), présentation exclue ; construction de l'UI exclue de la fenêtre dans les deux variantes |
| `shots` | Physique en pause à T0 ; 6 captures PNG : (1) sol, 2 m, point où le Soleil est à 20° au-dessus de l'horizon, regard vers l'azimut du Soleil, tangage +5° ; (2) 400 km, limbe ; (3) 10⁸ m, Terre + terminateur + Lune ; (4) 10¹³ m, Soleil + étoiles ; (5) 10²¹ m, galaxie ; (6) 10²⁶ m |
| `stars` | Depuis le centre de la Terre, champ 60°, visée successive des 20 étoiles les plus brillantes du sous-ensemble : position projetée (px) écrite dans `stars.csv` |

Sorties dans `--out-dir` : `frames.csv` (une ligne par frame : `frame, t_wall_s, cpu_frame_ms, cpu_submit_ms, gpu_total_ms,
gpu_<passe>_ms…, sim_t_tdb_s, sim_clamped, cam_altitude_m`), `run.json` (variante, commit, profil, adaptateur, pilote,
mode de présentation, résolution, compteur d'erreurs et d'avertissements de validation), fichiers propres au scénario.
Sur la sortie standard : `PANDORA_FIRST_FRAME` (première frame présentée avec tous les assets chargés et la physique
démarrée), puis `PANDORA_DONE`. Le harnais calcule toutes les statistiques à partir de `frames.csv` (le résumé de
l'application n'est pas une preuve).

### 4.4 Formats précisés (amendement orchestrateur 2026-10-16, après Q1)

- `run.json` de `pandora-proto` : mêmes noms que la sortie de `pandora-sim run` : `schema: "pandora-run/1"`, `variant`,
  `build` (`debug`|`release`), `gitCommit`, `adapter`, `driver`, `presentMode`, `resolution: [largeur, hauteur]`,
  `validation: {requested, layerActive, errors, warnings, firstMessages[]}` (`layerActive` : la couche `VK_LAYER_KHRONOS_validation` est réellement chargée ; si `requested` et non `layerActive`, CA-25 échoue), `warmupS`, `durationS`, `scenario` ; champs
  supplémentaires autorisés.
- `centroid.csv` : `frame,cx_px,cy_px` ; `zfight.csv` : `frame,phase,blue_px` avec `phase` ∈ {`origin`, `far`} ;
  `stars.csv` : `star_id,x_px,y_px` (+ `aim_x,aim_y,aim_z` facultatifs) ; captures : `shot-<1..6>.png` (suffixe libre
  après le numéro : `shot-1-sol.png`).
- `frames.csv` contient aussi les frames de chauffe ; `t_wall_s` relatif à la première frame ; le harnais retire `warmupS`.
- CA-15 volet `runner` : vérifié par les tests du lot P3 (sortie de la commande unique de test relevée en Q2), pas par la CLI.
- Procgen : le décalage produit par § 2.3 est dans [0 ; 2⁴⁰) ; la normalisation F3 (|décalage| ≤ 2³⁹) s'applique à la
  conversion en `UniversePos` côté rendu (G4), pas au hachage.

### 4.5 Scénarios de mesure rendus probants (amendement orchestrateur 2026-10-16, après revue G2)

- `jitter` : le cube et la caméra sont exprimés relativement à une référence qui change à chaque frame (position de la
  Terre fournie par `BodySource` + 10²⁶ m sur un axe fixe), et leur pose est recalculée à chaque frame par
  `UniversePos::add` / `sub` ; `centroid.csv` devient `frame,cx_px,cy_px,mask_px` ; masque vide = FAIL.
- `zfight` : `zfight.csv` devient `frame,phase,blue_px,red_px,footprint_px` ; couverture rouge `red_px/footprint_px`
  ≥ 0,99 exigée ; bascule `origin` → `far` à `warmup_s + duration_s / 2` ; « vus sous 30° » = incidence rasante,
  30° d'élévation au-dessus du plan des quadrilatères (60° de la normale).
- Tests CA-22 : inclure un couple d'objets à 10 km situés de part et d'autre d'une frontière de cellule, à 0, 10²¹ et
  10²⁶ m.
- `UniversePos` : décalage non fini ou dépassement de la plage i64 des cellules → erreur explicite (pas de comportement
  indéfini) ; `free` borne sa vitesse.

### 4.6 Précisions CA-14 et `--threads` (amendement orchestrateur 2026-10-16, après revue P3-rs)

- Accélération CA-14 = débit `--kernel per-target --threads 6` / débit `--kernel per-target --threads 1`, scène `bench`,
  release, médiane de 5 répétitions, machine au repos (Q3). Les mesures faites pendant le développement sont indicatives.
- `--threads` borné à [1, 256] ; hors bornes : code 2.
- D6 (FTZ/DAZ) est vérifié sur tout fil qui intègre, y compris le fil principal de `pandora-sim run`.

## 5. Lots, propriétaires, dépendances

### 5.1 Liste (suffixe `-rs` / `-cpp` pour les lots de variante)

| Lot | Agent | Contenu | Dépend de | Fait quand | Estimation (j-agent, **NON VÉRIFIÉ**) |
|---|---|---|---|---|---|
| S0 | qa-engineer | `proto/tools/logged.py` + ses tests (`python -m unittest discover proto/tools/tests`) | — | Test vert ; JSONL conforme au § 3.3 | 0,25 |
| S1 | qa-engineer | Données et références partagées (§ 2.2) ; scripts TS dans `proto/tools/ts-ref/`, exécutés dans un worktree hors dépôt (`git worktree add ../pandora-ts-ref feat/perf-prototype`) | S0 | MANIFEST avec SHA-256 ; `r1-100y.json`, `bench-10y.json`, `throughput-*.json` produits | 0,5 |
| S2 | render-dev (instance commune) | PNG dérivés, sous-ensemble HYG, `assets/LICENSES.md`, `assets/MANIFEST.json` | S0 | Licences consignées avant ajout ; MANIFEST | 0,5 |
| L0-x | render-dev principal x | Squelette complet (§ 3.1), dépendances figées, API vides (§ 4.1), commandes du § 3.3 vertes, test « garde FMA » | S0 | Commande unique de test et lint verts ; un test vide par module | 0,5 |
| P1-x | physics-dev x | `procgen` + CLI `procgen` + tests CA-16 | L0-x | CA-16 vert | 0,5 |
| P2-x | physics-dev x | IAS15 + forces `pairwise` + constantes + chargement de scène + CLI `run` + tests TOL-10 à TOL-19 et Horizons + 1 an (ex-CA-14 de la spec 001), snapshot / restore | P1-x, S1 | CA-10, CA-11 verts en local | 2 |
| P3-x | physics-dev x | Noyau `per-target` parallèle, `sim::runner` (fil physique, polynômes, bornage), tests CA-14, CA-15, D6 | P2-x | CA-14, CA-15 verts en local | 1 |
| G1-x | render-dev principal x | Fenêtre, device, swapchain, graphe de frame à emplacements, UI F2, timestamps, compteur de validation, CLI `pandora-proto`, `frames.csv`, `run.json`, marqueurs stdout | L0-x | Fenêtre vide mesurée, `frames.csv` valide | 1 |
| G2-x | render-dev principal x | `coords`, caméra, reverse-Z, scénarios `path`, `free`, `jitter`, `zfight` avec cubes / quads | G1-x | CA-22 vert ; CA-23, CA-24 mesurés | 1,5 |
| G3-x | render-dev principal x | Terre, Lune, Soleil, autres corps en sphères, atmosphère Hillaire, HDR + ACES | G2-x, S2 | Captures `shots` 1 à 3 | 2,5 |
| G4-x | render-dev G4 x (seconde instance) ou principal après G3 | Étoiles HYG, galaxie 10⁶ points (`procgen`), scénario `stars` | G2-x, P1-x, S2 | Captures `shots` 4 à 6 ; `stars.csv` | 1 |
| G5-x | render-dev principal x | Intégration : `BodySource` → `sim::runner`, scénarios `drawcalls` et `shots`, marqueur `PANDORA_FIRST_FRAME` final | G3-x, G4-x, P3-x | Scénario `path` complet en release | 1 |
| GT-rs | render-dev principal rs | Trappe `as_hal` (F12) | G5-rs | CA-29 vert | 0,5 |
| Q1 | qa-engineer | Harnais : comparaison d'états, P-runs, lancement de l'application, compteurs mémoire, temps de démarrage, analyse `frames.csv` / `centroid.csv` / `zfight.csv` / `stars.csv`, mesures de build, comptage de lignes, contrôles statiques D1 à D3, calcul des indices du § 9 ; testé sur des sorties factices conformes au § 4 | S1 | Tests du harnais verts | 1,5 |
| Q2-x | qa-engineer | Recette hors performance de la variante x (CA de type T, R, D) sur un clone propre, en debug et release | G5-x (et GT-rs), Q1 | Tableau CA de la variante dans le rapport | 0,5 |
| Q3 | qa-engineer | Campagne de performance sur le PC de l'owner (§ 7), les deux variantes alternées | Q2-rs, Q2-cpp | `campaign-<date>/` complet | 0,5 (+ temps machine) |
| Q4 | qa-engineer | Rapport final, métriques agents agrégées (depuis `agent-metrics.csv`), indices du § 9 | Q3 | Rapport complet | 0,5 |

Total par variante ≈ 11 j-agent (rs : + 0,5 pour GT) ; lots communs ≈ 4 j-agent. Après Q4 : le solution-architect applique
la grille du § 9 et rédige l'ADR de plateforme (statut « Proposé »).

### 5.2 Ordonnancement et parallélisme

```text
S0 ──┬─ S1 (qa) ─────────────┬─ Q1 (qa) ───────────────────────────────┐
     ├─ S2 (render commun) ──┼──────────────┐                          │
     ├─ L0-rs ─┬─ P1-rs ─ P2-rs ─ P3-rs ────┼──────────┐               │
     │         └─ G1-rs ─ G2-rs ─┬─ G3-rs ──┤          ├─ G5-rs ─ GT-rs ─ Q2-rs ─┐
     │                           └─ G4-rs ──┘ (P1-rs)  │                         ├─ Q3 ─ Q4
     └─ L0-cpp ─┬─ P1-cpp ─ P2-cpp ─ P3-cpp ───────────┤                         │
                └─ G1-cpp ─ G2-cpp ─┬─ G3-cpp ─┐       ├─ G5-cpp ─────── Q2-cpp ─┘
                                    └─ G4-cpp ─┘───────┘
```

- En parallèle à tout moment : les deux variantes ; dans une variante, la chaîne physique (P1→P2→P3) et la chaîne rendu
  (G1→G2→…) ; S1, S2, L0-rs et L0-cpp ensemble ; Q1 pendant les lots de variante.
- G3-x et G4-x en parallèle seulement avec deux instances render-dev (dossiers disjoints, § 3.1) ; sinon G4 après G3.
  Le choix est le même pour les deux variantes.
- Pic : 2 physics-dev + 2 à 4 render-dev + 1 qa-engineer. Les builds concurrents ralentissent les temps de build observés
  pendant le développement ; seuls les temps mesurés au lot Q3, machine au repos, comptent pour le départage.
- Après chaque lot : revue par `reviewer` (même consigne pour les deux variantes), puis commit par l'orchestrateur.

## 6. Critère « développement par agents » : protocole de mesure

### 6.1 Ce que l'orchestrateur relève pour chaque lot de variante

| Mesure | Source | Règle |
|---|---|---|
| Appels d'agent | Orchestrateur | 1 + nombre d'appels de correction |
| Builds totaux / en échec, erreurs de compilation cumulées | `proto/results/agent-log/<variante>-<lot>.jsonl` | Types `build`, `check`, `test`, `lint` ; un échec = code de sortie ≠ 0 |
| Itérations jusqu'au premier vert | Idem | Nombre d'invocations avant le premier succès de la commande unique de test du lot |
| Défauts après « terminé » | Rapport du `reviewer` + défauts trouvés plus tard (Q2, Q3, lot suivant) **attribués au lot fautif** | Par sévérité : bloquant / majeur / mineur |
| Plantages, paniques, rapports ASan | Journaux de Q2, Q3 | Comptés par lot fautif |
| Jetons, appels d'outils, durée | Pied de résultat de chaque appel d'agent (« N tool uses · X tokens · Y min ») ; panneau D12 s'il existe | Somme des appels du lot |
| Dépassement | Règle d'équité 4 | Oui / non |
| Interventions hors agent | Orchestrateur | Toute aide manuelle, décrite |

Mesures relevées par qa-engineer au lot Q3 (machine au repos, 5 répétitions, médiane) : build propre des crates / modules
du projet avec dépendances déjà compilées (rs : `cargo clean -p` de chaque crate du workspace ; cpp : suppression des
objets des cibles du projet), build complet dépendances comprises (une fois, informatif), build incrémental après ajout
d'une ligne de commentaire dans le fichier de l'intégrateur (`ias15.rs` / `ias15.cpp`), durée de la commande unique de
test, lignes de code non vides par langage (script qa identique pour les deux), nombre de dépendances (rs :
`cargo tree --workspace -e normal --prefix none` dédoublonné ; cpp : ports vcpkg installés), lignes en `unsafe` (rs).

### 6.2 Gabarit `proto/results/agent-metrics.csv` (une ligne par lot et par variante)

| Lot | Variante | Agent | Modèle | Appels | Builds | Builds en échec | Erreurs compil. | Itér. 1er vert | Défauts bloquants | Défauts majeurs | Défauts mineurs | Plantages / ASan | Jetons | Appels d'outils | Durée (min) | Dépassement | Interventions |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| L0 | rs | render-dev | | | | | | | | | | | | | | | |
| L0 | cpp | render-dev | | | | | | | | | | | | | | | |
| … | | | | | | | | | | | | | | | | | |
| **Total comparable** (L0, P1–P3, G1–G5) | rs | | | | | | | | | | | | | | | | |
| **Total comparable** | cpp | | | | | | | | | | | | | | | | |
| **Ratio cpp / rs** | | | | | | | | | | | | | | | | | |

## 7. Campagne de performance sur le PC de l'owner (lot Q3)

### 7.1 Conditions

- Machine de référence D18 (Ryzen 5 5500, RX 6700, pilote consigné, 16 Go) ; relevé de configuration en tête de rapport
  (CPU, GPU, pilote, RAM, Windows, résolution et fréquence de l'écran, mode d'alimentation).
- Builds **release** sans validation, commit consigné ; présentation `immediate` ; fenêtre 1920 × 1080 au premier plan.
- Aucune autre session d'agent active (l'orchestrateur suspend les autres lots) ; navigateurs, Discord, lanceurs de jeux et
  surcouches (Adrenalin, Xbox Game Bar) fermés ; mode d'alimentation « Meilleures performances » ; pas de mise à jour
  Windows en cours ; machine au repos 5 min avant.
- Ordre alterné rs / cpp / rs / cpp… pour chaque mesure ; 30 s de repos entre deux exécutions ; 10 s de chauffe exclues.
- La référence TS est re-mesurée **le même jour** (script de S1).

### 7.2 Déroulé (≈ 1 h 30 de machine indisponible, sans présence)

1. Builds : propre, complet, 5 incrémentaux, suite de tests (§ 6.1).
2. Débit TS de référence (`r1`, `bench`), 5 répétitions.
3. CA-13 et CA-14 : `pandora-sim run`, 5 répétitions par configuration.
4. CA-20, CA-21, CA-30 : 3 passes `path` par variante, VRAM et RAM échantillonnées toutes les 1 s.
5. CA-31 : 5 lancements par variante jusqu'à `PANDORA_FIRST_FRAME`.
6. CA-28 : 3 passes `drawcalls` par variante.

### 7.3 Temps de l'owner

| Moment | Durée | Action |
|---|---|---|
| Début de campagne | 15 min | Vérifier les conditions du § 7.1, lancer la session Claude Code, puis ne plus utiliser le PC |
| Campagne | ≈ 1 h 30 | Absence (PC indisponible) |
| Revue visuelle (CA-26) | 30 min | 6 captures × 2 variantes : élément présent / absent / défectueux |
| Décision | 15 min | Lecture du rapport et choix (§ 9) |

Pendant les ≈ 2 semaines de développement, le PC de l'owner compile en continu (charge CPU élevée) : à prévoir.

## 8. Critères d'acceptation

Type : **É** = éliminatoire (une variante qui échoue est écartée ; si les deux échouent au même CA, analyse et retour
owner) ; **I** = informatif ; **Dp** = départage (entre dans les indices du § 9). Colonne « Méthode » : lot qui
vérifie et source de la preuve ; « (D) » = démonstration validée par l'owner.

### 8.1 Build et qualité

| ID | Critère | Seuil | Méthode | Type |
|---|---|---|---|---|
| CA-01 | Commande unique de test (§ 3.3) sur un clone propre | Code de sortie 0 ; durée ≤ 5 min | qa, Q2, journal | É |
| CA-02 | Lint | 0 avertissement (rs : clippy `-D warnings`, fmt ; cpp : `/W4 /WX`, clang-format) | qa, Q2 | É |
| CA-03 | Sûreté mémoire | rs : `forbid(unsafe_code)` partout sauf `render`, `unsafe` seulement dans `hal_trap.rs` (recherche) ; cpp : 0 rapport ASan sur la suite de tests et sur 60 s de `path` en build `asan` ; les deux : 0 plantage ou panique sur toutes les exécutions de Q2 et Q3 | qa, Q2 / Q3 | É |
| CA-04 | Licences (D10) | Aucune dépendance GPL / LGPL / AGPL ; rs : `cargo deny check licenses` ; cpp : audit des fichiers `copyright` de `vcpkg_installed` et du code tiers ; assets consignés dans `assets/LICENSES.md` | qa, Q2 | É |
| CA-05 | Règles de déterminisme D1 à D3, D6 | Contrôles du § 2.4 tous passés | qa, Q2 (statique + tests) | É |

### 8.2 Physique et procédural

| ID | Critère | Seuil | Méthode | Type |
|---|---|---|---|---|
| CA-10 | Porte physique (validation.md) | Kepler e = 0 : `TOL-16` ; e = 0,9 (1000 P et t = 10,37 P) : `TOL-17` ; réversibilité : `TOL-18` ; 14 corps Newton 10 ans : `TOL-15` ; 100 ans : `TOL-10` à `TOL-13` ; 1PN 100 ans : `TOL-14` ; précession de Mercure : `TOL-19` (test **nouveau**, absent du TS, écrit d'après le protocole de validation.md ; états héliocentriques = différence des états barycentriques de la fixture T0) ; Horizons + 1 an : colonne « + 1 an » de `TOL-01` à `TOL-06` | Suite de tests de la variante ; chaque test affiche la valeur mesurée et le `TOL-xx` | É |
| CA-11 | Fidélité du portage contre le TS | `r1`, 1PN, `pairwise`, 1 fil, 100 ans : écart de position max par corps à `reference/ts/r1-100y.json` ≤ 1 m à + 1 an et ≤ 1 km à + 100 ans (`TOL-20`). **Alerte** (revue astrophysicist, non éliminatoire) si > 1 m à + 100 ans | Harnais, comparaison des `samples` | É |
| CA-12 | Coût de l'intégrateur | Pas par an et itérations moyennes de `r1` à ± 5 % du TS ; hors bornes → revue astrophysicist | Sortie `run` vs S1 | I |
| CA-13 | Débit mono-fil | `r1` et `bench`, `pairwise`, 1 fil, 10 ans : `yearsPerS` ≥ 1,5 × TS mesuré le même jour (références du 2026-10-12 : 14,9 et 0,445 an/s) | Q3, médiane de 5 | É ; ratio = Dp |
| CA-14 | Parallélisme déterministe | `bench`, `per-target`, 10 ans : `final.stateSha256` identique pour 1, 2, 3 et 6 fils ; accélération 6 fils / 1 fil ≥ 3 | Q3, médiane de 5 | É ; débit = Dp |
| CA-15 | Déterminisme (ENF-08) | Deux exécutions : hachages identiques à chaque année (`r1` 100 ans, `bench` 10 ans) ; `--slices 3600` contre 1 appel : identique ; restauration d'un snapshot à mi-parcours : état final identique ; runner piloté par l'horloge à 1 an/s pendant 10 s puis comparé à `run` jusqu'au même pas : identique ; debug contre release : consigné | Harnais, Q2 | É (debug / release : I) |
| CA-16 | Procédural (ENF-23) | 10⁴ objets (10 régions × 1 000) en `forward`, `reverse`, `shuffle:42` : `paramsSha256` identique ; deux lancements : identique ; `version` + 1 : hachage différent | Harnais, Q2 | É |
| CA-17 | Concordance entre variantes | `procgen` : hachages rs = cpp (attendu) ; `r1` 100 ans : hachages rs et cpp comparés | Harnais | I |

### 8.3 Rendu et coordonnées

| ID | Critère | Seuil | Méthode | Type |
|---|---|---|---|---|
| CA-20 | Fluidité (ENF-01, ENF-05, ENF-20, D26) | Scénario `path`, chaque passe : fps médian ≥ 60, p99 du temps de frame ≤ 25 ms ; physique `r1` à 1 an/s avec 0 bornage dans la fenêtre de 60 s | Q3, `frames.csv` | É |
| CA-21 | Marge GPU (D26, étapes 3 à 5) | Temps GPU médian ≤ 6 ms consigné ; alerte si > 9 ms | Q3, timestamps | Dp |
| CA-22 | Précision multi-échelle numérique (ENF-21) | Deux objets distants de 10 km placés à 0, 10²¹ et 10²⁶ m : `|d − 10 000 m| ≤ 1 mm` ; pose de caméra de `path` à t = 60 s contre t = 0 : ≤ 1 mm (pose calculée image par image, sans dérive) | Tests de `coords` + `run.json` | É |
| CA-23 | Tremblement (ENF-21) | Scénario `jitter` : écart max du centroïde à sa moyenne ≤ 0,5 px sur 60 s | Q2, `centroid.csv` | É |
| CA-24 | Z-fighting (ENF-21) | Scénario `zfight` : 0 pixel bleu dans l'empreinte rouge sur toutes les frames, à l'origine et à 10²⁶ m | Q2, `zfight.csv` + 2 captures relues | É |
| CA-25 | Validation Vulkan | Build debug, `--validation on`, scénarios `path`, `jitter`, `zfight`, `shots` : 0 message de sévérité erreur (couches de validation, et validation wgpu pour rs) ; avertissements consignés | Q2, `run.json` | É |
| CA-26 | Périmètre visuel complet | 6 captures `shots` : chaque élément de F5 à F8 présent et sans défaut manifeste (ciel bleu au sol, limbe, terminateur, lumières nocturnes, Lune, Soleil, étoiles, galaxie) | Owner (D) | É |
| CA-27 | Direction des étoiles (EF-43) | 20 étoiles brillantes : écart entre position projetée et direction catalogue ≤ 1 px à 1080p, champ 60° | Q2, `stars.csv` contre calcul du harnais | I |
| CA-28 | Surcoût CPU graphique | `drawcalls` : temps CPU de soumission médian consigné | Q3 | Dp |
| CA-29 | Trappe Vulkan (rs) | Fonctionnalités F12 lues et égales à `vulkaninfo` ; tampon écrit par le *dispatch* brut relu par wgpu avec les valeurs attendues | Test rs, Q2 | É pour la configuration wgpu (en cas d'échec : retour owner avec repli Rust + ash, § 9.1) |

### 8.4 Ressources

| ID | Critère | Seuil | Méthode | Type |
|---|---|---|---|---|
| CA-30 | Mémoire (ENF-04) | Pic sur `path` : VRAM ≤ 4 Go (compteur `\GPU Process Memory(pid_<PID>*)\Dedicated Usage`) et RAM ≤ 4 Go (`\Process(<nom>)\Private Bytes`), échantillon 1 s | Q3 | É ; valeurs = I |
| CA-31 | Démarrage (ENF-03) | Du lancement du processus à `PANDORA_FIRST_FRAME` : médiane de 5 ≤ 5 s | Q3, horodatage du harnais | É ; valeur = I |
| CA-32 | Empreinte | Taille du binaire et des DLL, lignes de code, dépendances, lignes `unsafe` | Q3 | I |

### 8.5 Processus

| ID | Critère | Seuil | Méthode | Type |
|---|---|---|---|---|
| CA-40 | Relevé agents complet | 100 % des lots comparables ont une ligne complète dans `agent-metrics.csv` et un journal `agent-log` non vide | Q4 | É pour la campagne (sans relevé, pas de départage par C1 : retour owner) |
| CA-41 | Temps de build et de test | Mesures du § 6.1 ; cible indicative ≤ 15 s pour l'incrémental | Q3 | Dp |

## 9. Grille de décision

### 9.1 Élimination

1. Une variante qui échoue à un CA **É** (après au plus 2 corrections, règle d'équité 4) est écartée ; l'autre est retenue si
   elle passe tout.
2. Les deux échouent : analyse par le solution-architect (défaut d'implémentation ou limite du langage / de la pile) et
   retour owner avec options.
3. Échec de CA-29 seul : Rust + wgpu n'est pas retenu tel quel ; retour owner avec trois options (C++, Rust + ash évalué
   sur étude, Rust + wgpu sans trappe et ses limites).

### 9.2 Départage si les deux variantes passent

La grille de l'étude (§ 2.5 : R-W 85, C-V 76) est recalculée en ne remplaçant que trois notes, d'après les mesures :

| Critère (poids) | Indice mesuré | Notes rs / cpp |
|---|---|---|
| C1 Agents (20) | `IA` = moyenne géométrique de (total cpp + 1) / (total rs + 1) sur : builds en échec, défauts bloquants + majeurs après « terminé » (plantages et rapports ASan inclus), jetons, appels d'agent ; lots comparables seulement | `IA ≥ 1,5` : 5 / 2 · `1,2 ≤ IA < 1,5` : 5 / 3 · `1/1,2 < IA < 1,2` : 4 / 4 · `1/1,5 < IA ≤ 1/1,2` : 3 / 5 · `IA ≤ 1/1,5` : 2 / 5 |
| C6 Tests et CI (10) | `IT` = moyenne géométrique de cpp / rs sur : build propre du projet, build incrémental, durée de la suite de tests | `IT ≥ 1/1,2` : 5 / 3 (étude) · `1/2 ≤ IT < 1/1,2` : 4 / 3 · `IT < 1/2` : 3 / 3 |
| C7 Performance (5) | `IP` = moyenne géométrique de rs / cpp sur : débit `r1` et `bench` mono-fil (CA-13), débit `bench` 6 fils (CA-14), inverse du temps GPU médian (CA-21), inverse du temps de soumission (CA-28) | `IP ≥ 1,1` : 5 / 4 · `0,9 < IP < 1,1` : 5 / 5 · `0,75 < IP ≤ 0,9` : 4 / 5 · `IP ≤ 0,75` : 3 / 5 |

Les autres notes (C2, C3, C4, C5, C8, C9) restent celles de l'étude. Score = Σ (note × poids) / 5.

### 9.3 Verdict

| Résultat | Verdict |
|---|---|
| Score rs ≥ score cpp + 5 | **Rust gagne** |
| Score cpp ≥ score rs + 5 | **C++ gagne** |
| Écart < 5 points | **Égalité** : la recommandation de l'étude s'applique (Rust : moins de code non sûr, déterminisme plus simple), présentée comme égalité à l'owner, avec les trois indices |

Exemples de lecture : mesures conformes à l'étude → 85 / 76, Rust ; agents à parité (`IA` ≈ 1) et performances égales →
82 / 84, égalité ; agents nettement plus efficaces en C++ (`IA ≤ 1/1,2`, notes 3 / 5) → 78 / 88, C++.

Le rapport Q4 donne pour chaque variante : tableau des CA, indices `IA`, `IT`, `IP`, scores recalculés. Le solution-architect
en tire l'ADR de plateforme (statut « Proposé ») ; l'owner décide.
