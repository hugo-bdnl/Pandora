| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-156 | [1 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.231, médiane x1.258, max x1.350 | ratio_max <= x1.2 | D111 | FAIL | 10 rondes ; coût des médianes E1.1 0.6378 s/an, E1.2 0.8021 s/an |
| CA-156 | [1 fil(s)] rondes exclues (coût <= 0) | 0 | 0 (ALERT jusqu'à rounds/3, FAIL au-delà) | D111 | PASS |  |
| CA-156 | [1 fil(s)] J2 terrestre actif sur les masses-tests (D113) | true | true | D113 | PASS |  |
| CA-156 | [1 fil(s)] jeu de 10^4 masses-tests | 10000 | 10000 |  | PASS |  |
| CA-156 | [6 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.206, médiane x1.317, max x1.349 | ratio_max <= x1.2 | D111 | FAIL | 10 rondes ; coût des médianes E1.1 0.3094 s/an, E1.2 0.4075 s/an |
| CA-156 | [6 fil(s)] rondes exclues (coût <= 0) | 0 | 0 (ALERT jusqu'à rounds/3, FAIL au-delà) | D111 | PASS |  |
| CA-156 | [6 fil(s)] J2 terrestre actif sur les masses-tests (D113) | true | true | D113 | PASS |  |
| CA-156 | [6 fil(s)] jeu de 10^4 masses-tests | 10000 | 10000 |  | PASS |  |
| CA-156 | fils mesurés | 1, 6 | 1 et 6 | B0-5 | PASS |  |
