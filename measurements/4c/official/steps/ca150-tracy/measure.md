| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-150 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-150 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-150 | trace Tracy conservée | 4.0 Mo | > 0 |  | PASS | raw\ca150-tracy\scene.tracy |
| CA-150 | [tracy] cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-150 | [tracy] [passe 1] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-150 | [tracy] [passe 1] build avec/sans fonctionnalité profiling | profiling=True | profiling=True |  | PASS |  |
| CA-150 | [tracy] [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [tracy] commit du binaire profiling | 9892b9a71f55 | = HEAD 9892b9a71f55 |  | PASS |  |
| CA-150 | [tracy] frames > 25 ms | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-150 | [tracy] fps médian avec profilage (consigné) | 166.0 (sans profilage : 165.2) | consigné | ADR-0017 pt 6 | INFO |  |
| CA-150 | [tracy pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
