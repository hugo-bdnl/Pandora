# Couverture d'E2.2a (CA-255, ENF-17) : seuil de 80 % tenu

**Verdict au 2026-12-30 : tenu.** Le premier relevé, ci-dessous, donnait quatre fichiers sous le seuil. Après cinq tests ajoutés dans
`content` : `debris_cluster.rs`, `neutron_star.rs`, `black_hole.rs` et `long_advance.rs` à 100 % des lignes, avec les seuls tests de `content`
(`cargo llvm-cov nextest -p pandora-content --locked --summary-only`, 210/210). Les autres nouveaux fichiers sont à 83 % ou plus.

## Premier relevé

Code de `d5aedff` avec les tests ajoutés par la recette (non commités). Méthode d'E2.1, plus `pandora-data` (nouveau `visitors.rs`) :
`cargo llvm-cov nextest -p pandora-sim -p pandora-events -p pandora-content -p pandora-model -p pandora-procgen -p pandora-world
-p pandora-data --locked --no-fail-fast --no-report`, puis `cargo llvm-cov report ... --summary-only` (`coverage-summary.txt`).
Niveau courant seul. Dossier cible à part : `D:\Projects\pandora-cov-target`.

## Nouveaux fichiers (ajoutés depuis `main`, six crates et `data`), lignes

| Fichier | Couverture |
|---|---|
| `content/src/categories/debris_cluster.rs` | **60,00 %** (9/15) |
| `content/src/categories/neutron_star.rs` | **60,00 %** (9/15) |
| `content/src/events/long_advance.rs` | **68,52 %** (37/54) |
| `content/src/categories/black_hole.rs` | **77,78 %** (21/27) |
| `world/src/host/report.rs` | 83,33 % |
| `world/src/host/advance.rs` | 85,08 % |
| tous les autres | >= 90,77 % |

- `events/src/tidal.rs` : absent du relevé (types et constantes, aucune ligne exécutable comptée) ; `end_of_life/tests.rs` : fichier de test.
- Total des sept crates : 94,62 % des lignes.
- Les trois fichiers de catégories sont des tables que l'application et le rendu appellent ; `pandora-app` n'est pas dans la mesure
  (même remarque qu'en E2.1 pour `appearance.rs`, alors hors critère). Non vérifié ici que leurs lignes manquantes le sont bien ainsi.
  `events/long_advance.rs` est un fichier d'événement : il est sous le seuil au sens du critère. Ses lignes manquantes : refus de charge utile et migration, testés depuis.

## Exécution

1778 tests, 1777 verts. L'échec, `u4_replay_budget::n3b_a_few_hundred_particles_in_a_tight_orbit_are_refused_fast`, est la limite de
10 s de temps réel dépassée sous instrumentation (déjà vu en E2.1) ; le même test est vert dans le niveau courant.
