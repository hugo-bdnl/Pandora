# P6d2 : tir visé branché dans le monde, `TOL-24` par cible et coût d'un tir

**Statut : indicatif** (machine de développement partagée, Windows 11, 12 processeurs logiques, non mise au repos).
Code : `crates/world/src/world_aim.rs` sur `092d88d` (arbre non commité), scène de référence à 14 corps massifs sans
masse-test (`Fixture` des tests P5), registres livrés.

## Tenue de `TOL-24` par cible (monde réel)

- Test : `measure_tol_24_per_target` de `crates/world/tests/p6d_aim_measure.rs` (`#[ignore]`), graine `0x5eed0f2300a4`
  (générateur MMIX de `p6d_common`).
- Commande : `cargo nextest run -p pandora-world --locked --release --run-ignored ignored-only -E 'test(measure_)' --no-capture`
- 150 tirs par cible ; météore R = 10 m ; `t_i - t_e` tiré dans [10 j ; 1 année julienne] ; `b` dans {0 ; 0,5 ; 0,9} ;
  `t_e` dans [T0 ; T0 + 300 j] ; direction uniforme sur la sphère ; vitesse de `v_min` à 3 `v_lib` (`v_min` : 1,5 `v_lib`
  pour la Lune, 1,0001 `v_lib` pour les autres, c'est-à-dire le bord du domaine). `t_c` : instant de l'événement
  `impact` du monde (bissection de la détection, 10⁻⁶ s).

| Cible | Tirs acceptés | Refusés (`AimFailed`) | Impacts sur la cible | Pire `|t_c - t_i|` (s) | `TOL-24` (s) |
|---|---|---|---|---|---|
| Lune | 150 | 0 | 150 | 1,1009 | 10 |
| Terre | 150 | 0 | 150 | 1,1957 | 10 |
| Mars | 150 | 0 | 150 | 1,4813 | 10 |
| Jupiter | 150 | 0 | 150 | 2,5888 | 10 |

Lecture. Les écarts sont ceux de l'écart de départ `Δt₀ = 10⁻³ (R_T + R_p) / (v_imp √(1 − b²))` (modele-dynamique.md) :
Jupiter à 1,0001 `v_lib` et `b` = 0,9 donne 2,66 s par le calcul. Marge sur `TOL-24` : 3,9 (Jupiter) à 9,1 (Lune).

Tirs des tests de la suite (`p6d_spawn_aim.rs`, mêmes critères, durée 10 j) : f1, 20 tirs (5 par cible), pire écart
Lune 0,439 s, Terre 0,328 s, Mars 0,355 s, Jupiter 1,002 s, 0 refus ; f2, 100 météores de 20 km/s sur la Lune,
pire écart 0,196 s, 0 refus.

## Coût d'un tir visé

- Test : `measure_aim_cost` (`#[ignore]`) : durée de `advance_to(t_e)` qui applique le `spawn-body` visé (la région est déjà
  à `t_e - 1 s`), Lune, 20 km/s, 6 fils, 5 tirs par durée, scène à 14 corps.

| `t_i - t_e` | Médiane | Minimum | Maximum |
|---|---|---|---|
| 10 j | 3,2 ms | 2,5 ms | 3,3 ms |
| 100 j | 7,9 ms | 7,6 ms | 8,2 ms |
| 1 an (365,25 j) | 19,6 ms | 18,2 ms | 19,9 ms |

Le bac à sable est mono-fil (`Ias15Config::threads = 1`) : le nombre de fils du monde n'y change rien. Un rejeu après
retour arrière ou annulation refait ce calcul à l'identique (aucun cache). Le risque « bac à sable lent à chaque
rejeu » du plan (§ 8) est de l'ordre de 20 ms par tir visé d'un an.
