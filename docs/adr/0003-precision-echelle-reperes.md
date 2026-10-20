# ADR-0003 : Précision, échelle et repères — SI float64, TDB, ICRF barycentrique ; rendu relatif à la caméra

- Statut : Accepté (2026-10-11) ; remplacé en partie par ADR-0010 (2026-10-20) : log depth remplacé par reverse-Z à
  plan lointain infini, rendu relatif caméra par cellule `i64³` + décalage `f64³` ; SI, float64, TDB, ICRF conservés
- Décideurs : owner (Hugo), orchestrateur, solution-architect, astrophysicien (consulté)

## Contexte
Les échelles vont de 10⁻³ m (détails de surface) à 10¹³ m (système solaire étendu). Un float32 (GPU) n'a
que ~7 chiffres significatifs : à 10¹² m, la résolution tombe à ~10⁵ m, d'où tremblements et z-fighting.
Les éphémérides JPL sont exprimées en TDB, repère ICRF (ADR-0004). Lié : ADR-0001, ADR-0002.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| SI float64 côté simulation + rendu relatif caméra (soustraction float64 sur CPU) + log depth buffer | Approche utilisée par NASA Eyes (Three.js, Float64, log depth) ; unités SI conformes aux règles projet | Log depth désactive l'early-Z (coût de fragment) ; conversion par frame de chaque position | https://eyes.nasa.gov/apps/solar-system/ ; https://discourse.threejs.org/t/beware-of-logarithmic-depth-buffer-it-can-degrade-scene-performance/88495 |
| Unités normalisées (UA, jour, masse solaire) + float32 partout | Valeurs proches de 1 | Contraire à la règle SI ; float32 insuffisant pour les positions | — |
| Reverse-Z au lieu du log depth | Meilleure précision, garde l'early-Z | Non porté sur le WebGPURenderer de Three.js | https://discourse.threejs.org/t/does-three-js-webgpu-support-reverse-z-buffer/87687 |

## Décision
Simulation en unités SI (m, s, kg) et float64, temps interne TDB (secondes depuis J2000 TDB), repère ICRF
centré sur le barycentre du système solaire ; rendu en coordonnées relatives à la caméra (soustraction
float64 sur CPU avant envoi en float32 au GPU) avec log depth buffer.

- Les types et noms portent l'unité (`positionM`, `epochTdbS`…).
- Conversion UTC ↔ TDB à la frontière UI uniquement (méthode à détailler dans `docs/physics/`).
- Objets trop petits à l'écran : labels / marqueurs ; bascule échelle réelle / agrandie (réelle par défaut).

## Conséquences
- Plus facile : comparaison directe avec Horizons, pas de conversion d'unités dans le noyau.
- Plus difficile : coût du log depth à mesurer dans le prototype (ADR-0001) ; double représentation des
  positions (simulation / rendu).
- Risque : réexaminer reverse-Z si Three.js le porte sur WebGPU.
