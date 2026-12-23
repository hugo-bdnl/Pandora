| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-156 | [1 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.257, médiane x1.290, max x1.305 | ratio_max <= x1.2 | D111 | FAIL | 10 rondes ; coût des médianes E1.1 0.6420 s/an, E1.2 0.8280 s/an |
| CA-156 | [1 fil(s)] rondes exclues (coût <= 0) | 0 | 0 (ALERT jusqu'à rounds/3, FAIL au-delà) | D111 | PASS |  |
| CA-156 | [1 fil(s)] J2 terrestre actif sur les masses-tests (D113) | true | true | D113 | PASS |  |
| CA-156 | [1 fil(s)] jeu de 10^4 masses-tests | 10000 | 10000 |  | PASS |  |
| CA-156 | [6 fil(s)] coût des masses-tests E1.2 / E1.1 (rapports appariés par ronde) | min x1.168, médiane x1.213, max x1.268 | ratio_max <= x1.2 | D111 | ALERT | 10 rondes ; coût des médianes E1.1 0.1526 s/an, E1.2 0.1850 s/an ; l'intervalle [x1.168 ; x1.268] chevauche x1.2 : écart non tranché, à présenter à l'owner |
| CA-156 | [6 fil(s)] rondes exclues (coût <= 0) | 0 | 0 (ALERT jusqu'à rounds/3, FAIL au-delà) | D111 | PASS |  |
| CA-156 | [6 fil(s)] J2 terrestre actif sur les masses-tests (D113) | true | true | D113 | PASS |  |
| CA-156 | [6 fil(s)] jeu de 10^4 masses-tests | 10000 | 10000 |  | PASS |  |
| CA-156 | fils mesurés | 1, 6 | 1 et 6 | B0-5 | PASS |  |
