| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-150 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-150 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-150 | trace Tracy conservée | 3.8 Mo | > 0 |  | PASS | raw\ca150-tracy\scene.tracy |
| CA-150 | [tracy] [passe 1] gitCommit sans « -dirty » | 0ed72b74da27555144b840f5140c6bb0bd0d242c | arbre propre |  | PASS |  |
| CA-150 | [tracy] [passe 1] build avec/sans fonctionnalité profiling | profiling=True | profiling=True |  | PASS |  |
| CA-150 | [tracy] [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [tracy] commit du binaire profiling | 0ed72b74da27 | = HEAD 0ed72b74da27 |  | PASS |  |
| CA-150 | [tracy] frames > 25 ms | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-150 | [tracy] fps médian avec profilage (consigné) | 165.1 (sans profilage : 165.1) | consigné | ADR-0017 pt 6 | INFO |  |
| CA-150 | [tracy pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
