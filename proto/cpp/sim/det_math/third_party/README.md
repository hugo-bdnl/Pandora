# det_math/third_party

Emplacement du code tiers de `det_math` (port de la libm de musl, MIT, ou equivalent). Regles :

- Licence du code tiers copiee dans ce dossier (fichier `LICENSE-*`), avant tout ajout (CA-04).
- Sources `.c` / `.cpp` decouvertes automatiquement (`sim/CMakeLists.txt`) ; exclues de clang-tidy
  (`SKIP_LINTING`) et de clang-format (`/third_party/`). `/W4 /WX` y est assoupli par
  `set_source_files_properties` dans `sim/CMakeLists.txt` (proprietaire : physics-dev).
- Jamais `/fp:fast`, `/fp:contract`, `/arch:*` (refuse au configure, y compris ici).
