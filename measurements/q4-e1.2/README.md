# Banc de précision d'E1.2 contre Horizons (lot 4b : CA-102, CA-103, CA-104)

Rapport de banc de CA-102 (`docs/specs/004-e1.2-lunes-ombres-eclipses.md` § 8.2). Verdicts : `measurements/4b/verdicts.md`.
Commit de base : `8b3d5ef` (branche `feat/e1.2-4a`) plus les fichiers nouveaux du lot 4b ; mesures du 2026-12-17 (UTC), poste de dev non au repos.

## Contenu

| Fichier | Rôle |
|---|---|
| `ca102-ca103-cellules.csv`, `ca102-ca103-cellules.md` | une ligne par (T0, horizon, genre, corps) : pire des deux nœuds de grille, seuil, exigence D103, marge, verdict (CA-102, CA-103) |
| `windows.csv` | fenêtres de CA-104 (définies dans `tools/event_bench/windows.py`, lues par le banc Rust) |
| `horizons/*.csv` | trajectoires Horizons des fenêtres : Soleil, Terre, Lune (`500@0`, DE441) ; Soleil, barycentre 5 (`500@0`) + Jupiter et galiléennes (`500@5`). Requêtes, sources déclarées, version de l'API et date en commentaire de chaque fichier |
| `pandora/*.csv` | trajectoires du monde du produit aux mêmes instants (`ca104_dump_trajectories`) |
| `ca104-evenements.md`, `ca104-ecarts.csv` | événements Pandora contre Horizons (`TOL-64`, `TOL-65`), contrôle NASA (`TOL-75`), contrôles du banc |

Sorties brutes des tests : `measurements/4b/`.

## Reproduire

Depuis la racine du dépôt, `CARGO_BUILD_JOBS=6 PANDORA_REQUIRE_TEXTURES=1`.

```text
# CA-102 / CA-103 (4 commandes indépendantes ; 167 s, 165 s, 45 s, 5 s ; un cargo nextest par T0, --no-capture impose un test à la fois)
cargo nextest run -p pandora-world --locked --run-ignored only --no-capture -E 'binary_id(=pandora-world::e12_4b_bench) & test(=cell_1976_01_01)' > measurements/4b/cell-1976_01_01.txt
  (idem cell_1976_07_01, cell_2026_01_01, cell_2076_01_01)
cd tools && python -m event_bench.cells_report ../measurements/4b/cell-*.txt --csv ../measurements/q4-e1.2/ca102-ca103-cellules.csv --md ../measurements/q4-e1.2/ca102-ca103-cellules.md

# CA-104 : Horizons (réseau, 75 requêtes à 1 par seconde ; le cache .cache/horizons-4b rend la relance hors ligne)
cd tools && python -m event_bench.fetch --out ../measurements/q4-e1.2/horizons --cache ../.cache/horizons-4b
# CA-104 : Pandora (20 s)
PANDORA_4B_OUT=D:/Projects/Pandora/measurements/q4-e1.2/pandora cargo nextest run -p pandora-world --locked --run-ignored only --no-capture -E 'binary_id(=pandora-world::e12_4b_bench) & test(=ca104_dump_trajectories)'
# CA-104 : comparaison
cd tools && python -m event_bench.compare --horizons ../measurements/q4-e1.2/horizons --pandora ../measurements/q4-e1.2/pandora --md ../measurements/q4-e1.2/ca104-evenements.md --csv ../measurements/q4-e1.2/ca104-ecarts.csv
```

## Sources

- Horizons : API `https://ssd.jpl.nasa.gov/api/horizons.api`, `EPHEM_TYPE='VECTORS'`, `REF_SYSTEM='ICRF'`, `REF_PLANE='FRAME'`, `VEC_TABLE='2'`, `VEC_CORR='NONE'`, `OUT_UNITS='KM-S'`, `TIME_TYPE='TDB'`,
  `CSV_FORMAT='YES'`, pas 2 min (fenêtres) et 30 min (balayages), requêtes du 2026-12-17 (UTC), API 1.2. Soleil, Terre, Lune : DE441 ; Jupiter et galiléennes : barycentre `5` (DE441, `500@0`) + `599`, `501` à `504`
  en `500@5` (JUP365). Jamais `599@0` (`validation.md`).
- NASA GSFC, Fred Espenak, consulté le 2026-12-17 : `https://eclipse.gsfc.nasa.gov/LEplot/LEplot2001/LE2026Mar03T.pdf` ; tableaux `https://eclipse.gsfc.nasa.gov/LEdecade/LEdecade2021.html`, `LEdecade2031.html`,
  `https://eclipse.gsfc.nasa.gov/SEdecade/SEdecade2021.html`, `SEdecade2031.html`.
- Constantes de l'algorithme : `docs/physics/constantes.md` (rayons pck00011, R☉ IAU 2015 B3, pôles IAU), règle de Danjon et temps de lumière : `docs/physics/ombres-eclipses.md` § 1.3, § 2.
