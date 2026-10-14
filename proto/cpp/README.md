# Prototype de depart, variante cpp (spec 002)

C++ 20, MSVC 14.50 (`cl`), CMake + Ninja de VS Build Tools 2026, Vulkan-Hpp RAII / VMA / vk-bootstrap.
Code jetable. Racine gelee apres le lot L0 (modification = demande a l'orchestrateur).

## Commandes (depuis `proto/cpp/`)

| Action | Commande |
|---|---|
| Test (commande unique) | `x.cmd workflow dev` (configure + build + ctest, Debug optimise `/O2`, `/W4 /WX /permissive-`) |
| Lint | `x.cmd workflow lint` (build `/W4 /WX` + clang-tidy sur chaque unite + `clang-format --dry-run --Werror`) |
| Release | `x.cmd workflow release` |
| Sanitizer | `x.cmd workflow asan` (`/fsanitize=address`) |

Toute commande est lancee via `python proto/tools/logged.py --variant cpp --lot <lot> --agent <agent> --kind <k> -- cmd /c .\x.cmd workflow dev`
(sous Git Bash : `export MSYS_NO_PATHCONV=1` et `'.\x.cmd'` ; ni CreateProcess ni cmd ne cherchent `x.cmd` dans le repertoire courant). `x.cmd` charge `vcvars64.bat`, fixe `VCPKG_ROOT` (vcpkg de VS),
`VULKAN_SDK` (1.4.363.0) et `PANDORA_AGENT` (defaut `local`) ; le repertoire de build est
`$PANDORA_BUILD_ROOT/cpp/<PANDORA_AGENT>/<preset>/` (defaut `D:/pandora-build`, exporte par `logged.py`), avec
`vcpkg_installed`, `vcpkg_buildtrees` et `vcpkg_packages` propres a chaque agent dans le meme dossier : rien de volumineux
sous `proto/cpp/`, et deux configures d'agents differents ne partagent aucun repertoire.

## Arborescence et proprietaires (spec 3.1)

| Dossier | Proprietaire | Contenu |
|---|---|---|
| racine : `CMakeLists.txt`, `CMakePresets.json`, `vcpkg*.json`, `cmake/`, `.clang-*`, `x.cmd`, `README.md` | render-dev principal (L0), gele | build |
| `sim/` (+ `sim/det_math/`) | physics-dev | IAS15, scene, hachage d'etat, runner, libm portable |
| `procgen/` | physics-dev | generateur procedural |
| `sim-cli/` | physics-dev | executable `pandora-sim` |
| `coords/` | render-dev principal | coordonnees hierarchiques |
| `render/` (hors sous-dossiers ci-dessous) | render-dev principal | device, graphe de frame, UI |
| `render/src/{planet,atmosphere,tonemap}/`, `render/shaders/{planet,atmosphere,tonemap}/` | render-dev principal (G3) | |
| `render/src/{stars,galaxy}/`, `render/shaders/{stars,galaxy}/` | render-dev G4 | |
| `app/` | render-dev principal | executable `pandora-proto` |

Convention d'un module `<m>/` : `include/pandora/<m>/` (en-tetes publics), `src/**` (bibliotheque), `tests/**` (Catch2,
executable `<m>_tests`), `main/main.cpp` (executable, si present), `CMakeLists.txt` (un appel a `pandora_add_module`, cf.
`cmake/PandoraModule.cmake`). Sources, tests et shaders sont decouverts par `file(GLOB_RECURSE ... CONFIGURE_DEPENDS)` :
ajouter un fichier ne modifie aucun fichier commun. Shaders GLSL 4.60 (`*.vert|frag|comp`) compiles en SPIR-V par `glslc`
dans `<build>/shaders/<sous-dossier>/<nom>.spv` (macro `PANDORA_SHADER_DIR`). Les en-tetes des passes (`render/src/<pass>/`)
sont prives au module `render`.

## Determinisme (spec 2.4)

`/fp:precise` ; ni `/fp:fast`, ni `/fp:contract`, ni `/arch:*`, ni `/Qpar` (refus au configure si present dans les drapeaux
globaux, `cmake/PandoraCompileOptions.cmake`). Test « garde FMA » : `sim/tests/fma_guard_test.cpp` (`ctest -R "garde FMA"`).
Les transcendantes passent uniquement par `sim/det_math/` (D3).

## Dependances figees (L0)

Registre vcpkg : depot `microsoft/vcpkg`, baseline `357b1a6f8343064ca982a20771e420fcecfe7efc` (`vcpkg-configuration.json`),
triplet `x64-windows`, vcpkg de VS version `2025-12-16-44bb3ce006467fc13ba37ca099f64077b8bbf84d`.
Ports installes (versions exactes) : catch2 3.16.0, glfw3 3.5.1, glm 1.0.3, imgui 1.92.9 (features `glfw-binding`,
`vulkan-binding`), nlohmann-json 3.12.0, picosha2 1.0.1 (SHA-256, MIT), stb 2026-08-02, tbb (oneTBB) 2023.1.0 (+ hwloc 2.11.2),
vk-bootstrap 1.4.363, vulkan-headers 1.4.363.0 (= SDK), vulkan-loader 1.4.357.0 (tire par imgui), vulkan-memory-allocator 3.4.0.
Le premier `vcpkg install` prend ~15 min (compilation des ports), ensuite le cache binaire utilisateur sert.
Vulkan-Hpp (`vulkan_raii.hpp`), `vulkan-1.lib` et `glslc` viennent du SDK 1.4.363.0 (`find_package(Vulkan)` force sur le SDK).

Hors vcpkg : Vulkan SDK 1.4.363.0 (Vulkan-Hpp `vulkan.hpp`, `vulkan-1.lib`, `glslc`), MSVC 14.50.35717, CMake 4.1.2,
clang-tidy / clang-format LLVM 20.1.8.

## Ajouts de la correction L0 (revue)

- **Garde D1/D2 sur les bibliotheques** : `pandora_sim` et `pandora_procgen` contiennent `fp_probe()` (`src/fp_probe.cpp`, avec
  `#error` sur `__AVX__`/`__AVX2__`/`__FMA__`), appelee par les tests de garde. De plus `pandora_add_module` refuse au configure
  (`cmake_language(DEFER)`) toute cible du projet dont `COMPILE_OPTIONS`, `INTERFACE_COMPILE_OPTIONS` ou `COMPILE_FLAGS` contient
  `/arch:`, `/fp:fast`, `/fp:contract` ou `/Qpar`.
- **Code tiers** : `sim/det_math/third_party/` (libm musl, etc.), licence copiee sur place ; sources `.c`/`.cpp` decouvertes,
  exclues de clang-tidy et clang-format, `/W3 /WX-` via `set_source_files_properties` dans `sim/CMakeLists.txt`.
- **Interface des passes** (`render/src/<pass>/<pass>_pass.hpp`) : ctor, `prepare(FrameContext&)`, `on_resize(const RenderContext&)`,
  `record(FrameContext&)` (+ `record_lut` pour l'atmosphere) : G3/G4 ne modifient jamais les fichiers de G1.
- **Ecart vulkan-loader** : `imgui[vulkan-binding]` tire `vulkan-loader` 1.4.357 ; la DLL `vulkan-1.dll` copiee app-local est
  supprimee apres chaque lien (`_pandora_use_system_vulkan_loader`) : le loader systeme (pilote GPU) est utilise, pas celui du
  SDK 1.4.363 ni celui du port. Les en-tetes (Vulkan-Hpp) sont ceux du SDK 1.4.363.0.
- **Ports** : verifies suffisants pour P1-P3 (picosha2, nlohmann-json, tbb) et G1-G5 (glfw3, imgui, vk-bootstrap, VMA, stb dont
  `stb_image_write.h` pour les captures, glm).
