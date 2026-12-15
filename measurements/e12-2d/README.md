# Lot 2d d'E1.2 : textures des lunes, banc B4 et coût

Mesures du 2026-12-10 sur les 13 textures du lot (12 lunes + Pluton), contre leurs originaux.

- Machine : AMD Radeon RX 6700 (Vulkan), 12 coeurs, Windows 11 ; Python 3.12.10, numpy 2.4.4, Pillow 12.2.0.
- Campagne refaite après la revue (règle `zero_rule`, bornes de bande fractionnaires : les 13 textures sont régénérées). Commit de départ : `33f87a8` (travail du lot en wip, plus les correctifs de revue non committés) ; première campagne : `d15eb8c`.
- Seuils : D92 (SSIM luma >= 0,98 ; pire tuile >= 0,95). Le seuil « alpha <= 16/255 » vise les anneaux ; ici l'alpha est le masque de
  couverture, informatif (le shader l'ignore), et ses blocs de bord BC7 ont des écarts jusqu'à 239 niveaux, acceptés.

## Fichiers

| Fichier | Contenu |
|---|---|
| `b4.csv` | résultat par texture (SSIM luma, PSNR, pire tuile, SSIM par canal, alpha) |
| `b4.log` | journal de la campagne (non versionné) |
| `e12_2d_cost.txt` | mémoire GPU allouée et temps GPU d'une frame plein écran 1080p par corps (Lune d'E1.1 en témoin) |

## Reproduire

```
python -I tools/textures/build_textures.py download --record
python -I tools/textures/build_textures.py build --keys pluto,io,europa,ganymede,callisto,titan,triton,charon,miranda,ariel,umbriel,titania,oberon
python -I tools/textures/measure_b4.py --keys pluto,io,europa,ganymede,callisto,titan,triton,charon,miranda,ariel,umbriel,titania,oberon --channels --out measurements/e12-2d/b4.csv
PANDORA_2D_PERF=measurements/e12-2d cargo test -p pandora-render --locked --release --test e12_2d_moons e12_2d_cost -- --ignored --nocapture
```

## Lecture

- Les cinq lunes d'Uranus (1 440 px) sont livrées en RGBA8 sRGB non compressé : SSIM 1, PSNR 99 (identique à la référence), alpha exact.
- Les huit autres (8 192 px) sont en BC7 mode 6 : SSIM luma 0,9973 à 0,9988, pire tuile >= 0,9953.
- Écart maximal des texels neutres de bord par carte : `.cache/textures/BUILD.json` (`coverage.decoded`, non versionné).
