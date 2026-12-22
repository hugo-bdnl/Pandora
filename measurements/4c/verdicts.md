# Lot 4c : recette de performance d'E1.2 (CA-150 à CA-159, CA-127, CA-96)

Campagne officielle n° 2, 2026-12-22, commit `9892b9a`, PC owner au repos (Ryzen 5 5500, RX 6700), 87,6 min :
`measurements/4c/official/summary.md`. Campagne n° 1 (`official-n1-0ed72b7/`) non recevable (cran 1 an/s non pris),
suivie de la procédure D102 (`measurements/4c/d102/README.md` : débit 0,845 → 1,69 an/s à 6 fils, bit à bit).

| CA | Verdict | Preuve |
|---|---|---|
| CA-150 | **PASS** | simultané, ombres actives (25 participants), cran pris dans les 3 passes : 165,2 fps médian, p99 16,15 ms, débit 1,000 an/s, 0 bornage, 0 frame > 25 ms (Tracy aussi), GPU médian 3,56 ms |
| CA-151 | **PASS** | CPU actif du rendu 1,849 ms (≤ 2,0) ; `path` ≤ 1,2 × B |
| CA-152 | **PASS** | `path --scene e12` ≤ 0,05 ms par décade ≥ 10⁸ m ; plein écran Saturne et Jupiter consignés (165 fps, p99 6,2 ms), captures à présenter |
| CA-153 | **PASS** (marge faible) | démarrage médian 4,98 s pour 5 s (5,11 ; 4,98 ; 4,98 ; 5,00 ; 4,98) |
| CA-154 | **PASS** | pics RAM et VRAM ≤ 4 Go sur 60 s à 1 an/s |
| CA-155 | CONSIGNÉ | ombres : +2,339 ms au pire (oblique, centre de l'ombre) |
| CA-156 | **écart accepté (D139)** | E1.2 / E1.1 : ×1,22 à ×1,31 (1 fil), ×1,27 à ×1,37 (6 fils) pour ×1,2 |
| CA-157 | CONSIGNÉ | débit à 5 ans/s demandés : voir `steps/ca157-rate/measure.md` |
| CA-158 | CONSIGNÉ, à présenter | scène de charge (300 massifs + 10⁴ masses-tests) simultanée : 164,2 fps, p99 37,9 ms, **0,165 an/s** (objectif 1 an/s, non bloquant) ; 300 massifs seuls 1,78 an/s à 6 fils |
| CA-159 | **PASS** | latence médiane : masse-test 0,092 s, massif 0,167 s, lune 0,167 s (≤ 0,5 s) |
| CA-127 | **PASS** | sous-budget ombres +2,339 ms ≤ 2,6 ms (D117) |
| CA-96 | **PASS** | publication de la vue ≤ 0,45 ms, 26 corps |
| CA-03 | **PASS** | aucune panique ni plantage |

Suivis : SUIVI-10 et SUIVI-20 consignés (`steps/suivis-render/measure.md`) ; sous-budget `atmosphere` à inscrire dans
`budget-performance.md` § 2.5 (orchestrateur). Débit de base de la machine à 6 fils plus bas qu'au 2026-11-25 (B0 rejoué :
2,33 contre 3,18 an/s, même code), cause environnementale non isolée.
