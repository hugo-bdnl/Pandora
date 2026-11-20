# Campagne Q3 officielle n° 3 : décisions de l'orchestrateur sur les ALERT

Commit mesuré : `6110994` (arbre propre, aucune veille, 38,9 min). Résumé : `summary.md`.

## CA-80 : frames > 25 ms (0, 1, 1) : non imputables à la physique, ENF-20 tenu

Recalcul sur l'intervalle entre frames (`t_wall_s`), fenêtre après 10 s de chauffe, comme `tools/q3/product.py` :

| Passe | Frame | Intervalle | CPU actif | Attente | Soumission | GPU | `sim_stale` |
|---|---|---|---|---|---|---|---|
| 2 | 12566 (76,7 s) | 38,6 ms | 2,07 ms | 0,95 ms | 1,40 ms | 3,93 ms | 0 |
| 3 | 5621-5622 (34,2 s) | 35,1 ms | 1,23 ms | 33,49 ms | 0,90 ms | 3,25 ms | 0 |

- Passe 3 : le temps est dans l'attente de présentation (`fifo`), pas dans le travail du fil de rendu.
- Passe 2 : la frame elle-même dure 3 ms ; le trou de 38 ms est hors de la frame instrumentée (boucle d'événements,
  système, gestes pilotés).
- Depuis D94 et D95 (ADR-0028 et amendement 1), le fil de rendu ne prend plus le verrou du monde : la physique ne peut
  pas le bloquer. `sim_stale` = 0 sur toutes les images, débit physique 1,000 an/s. La passe Tracy (`ca80-tracy`) n'a
  aucune frame longue.

Décision : frames attribuées au compositeur ou au système. Aucune n'est imputable à la physique. CA-80 PASS.

## CA-84 `lab path` : 0,369 ms > 1,2 × B (B = 0,156 ms) : hausse justifiée, B mise à jour

Médianes du CPU sur la fenêtre :

| Mesure | Commit | CPU actif | Soumission |
|---|---|---|---|
| T-E1 (base B d'origine) | | 0,156 ms | |
| T-E4b (second encodeur) | | ≈ 0,19 ms | |
| R2 (`measurements/r2/perf/lab-path/`) | `2c6fc1b` | 0,418 ms | 0,388 ms |
| Q3 n° 2 | `f4a984d` | 0,422 ms | 0,396 ms |
| Q3 n° 3, passes 1 à 3 | `6110994` | 0,370 / 0,368 / 0,369 ms | 0,344 ms |

La hausse date de R1 et R2 (atmosphères, LUT, tonemap : passes de rendu ajoutées). Elle porte presque entièrement sur
la soumission, et elle a baissé depuis. C'est un gain de qualité, accepté par D30b et la spec 003 § 5.2. Les lots
D93 à D95 ne l'ont pas aggravée. B passe à 0,369 ms (`tools/q3/product.py`, `measurements/q3/PROTOCOLE.md`).
Le critère éliminatoire de CA-84 (produit ≤ 2,0 ms) est PASS : 1,609 ms (1,686 / 1,599 / 1,609).

Décision : CA-84 PASS.

## Bilan

Tous les CA de Q3 sont PASS, sauf CA-83 (consigné, crochet produit manquant, voir `docs/SUIVIS.md`).
