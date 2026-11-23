| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-80 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-80 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-80 | trace Tracy conservée | 3.7 Mo | > 0 |  | PASS | raw\ca80-tracy\scene.tracy |
| CA-80 | [tracy] [passe 1] gitCommit sans « -dirty » | 6110994ca52b4b41cd172912912aa81185af010e | arbre propre |  | PASS |  |
| CA-80 | [tracy] [passe 1] build avec/sans fonctionnalité profiling | profiling=True | profiling=True |  | PASS |  |
| CA-80 | [tracy] [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [tracy] commit du binaire profiling | 6110994ca52b | = HEAD 6110994ca52b |  | PASS |  |
| CA-80 | [tracy] frames > 25 ms | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-80 | [tracy] fps médian avec profilage (consigné) | 165.0 (sans profilage : 164.9) | consigné | ADR-0017 pt 6 | INFO |  |
