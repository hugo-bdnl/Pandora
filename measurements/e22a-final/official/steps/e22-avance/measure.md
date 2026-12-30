| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-03 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-03 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 254-AVANCE | [passe 1] date demandée atteinte | 9999.79 ans | 10000 ans | validité | PASS |  |
| 254-AVANCE | [passe 1] fenêtre d'avance mesurée | 219.0 s | >= 60 s | validité | PASS |  |
| 254-AVANCE | [passe 1] images pendant l'avance, médiane | 165.8 i/s | >= 60 i/s | ENF-01 | PASS |  |
| 254-AVANCE | [passe 1] images > 25 ms pendant l'avance | 2 sur 35575, pire 27.6 ms | aucune due à la physique | ENF-20 | ALERT | à attribuer à la main |
| CA-03 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-03 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 254-AVANCE | [passe 2] date demandée atteinte | 9999.79 ans | 10000 ans | validité | PASS |  |
| 254-AVANCE | [passe 2] fenêtre d'avance mesurée | 217.8 s | >= 60 s | validité | PASS |  |
| 254-AVANCE | [passe 2] images pendant l'avance, médiane | 165.7 i/s | >= 60 i/s | ENF-01 | PASS |  |
| 254-AVANCE | [passe 2] images > 25 ms pendant l'avance | 2 sur 35358, pire 34.7 ms | aucune due à la physique | ENF-20 | ALERT | à attribuer à la main |
| CA-03 | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-03 | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 254-AVANCE | [passe 3] date demandée atteinte | 9999.79 ans | 10000 ans | validité | PASS |  |
| 254-AVANCE | [passe 3] fenêtre d'avance mesurée | 219.4 s | >= 60 s | validité | PASS |  |
| 254-AVANCE | [passe 3] images pendant l'avance, médiane | 165.8 i/s | >= 60 i/s | ENF-01 | PASS |  |
| 254-AVANCE | [passe 3] images > 25 ms pendant l'avance | 3 sur 35635, pire 44.9 ms | aucune due à la physique | ENF-20 | ALERT | à attribuer à la main |
