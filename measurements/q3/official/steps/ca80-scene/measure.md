| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-80 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-80 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-80 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-80 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-80 | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-80 | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-80 | [passe 1] gitCommit sans « -dirty » | e56d51048d600d1afee5b32a07d1391b5c5e8469 | arbre propre |  | PASS |  |
| CA-80 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 1] build | release | release |  | PASS |  |
| CA-80 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 2] gitCommit sans « -dirty » | e56d51048d600d1afee5b32a07d1391b5c5e8469 | arbre propre |  | PASS |  |
| CA-80 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 2] build | release | release |  | PASS |  |
| CA-80 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 3] gitCommit sans « -dirty » | e56d51048d600d1afee5b32a07d1391b5c5e8469 | arbre propre |  | PASS |  |
| CA-80 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 3] build | release | release |  | PASS |  |
| CA-80 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | nombre de passes | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-80 | fenêtre mesurée par passe (après chauffe) | 70.9 s, 70.9 s, 70.7 s | >= 60 s |  | PASS | `durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv |
| CA-80 | fps médian (médiane des passes) | 165.4 | >= 60 | ENF-01 | PASS | 165.6, 165.4, 165.4 |
| CA-80 | p99 du temps de frame (médiane des passes) | 11.72 ms | <= 25 ms | ENF-01 | PASS | 11.59 ms, 11.72 ms, 11.74 ms |
| CA-80 | bornages d'horloge (toutes les passes) | 4634 / 11250 frames, 4628 / 11263 frames, 4596 / 11198 frames | 0 | spec 003 CA-80 | FAIL |  |
| CA-80 | débit physique (médiane des passes) | 0.605 an/s | >= 0.999 an/s | ENF-05 | FAIL | 0.605, 0.605, 0.606 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-80 | frames > 25 ms (toutes les passes) | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-80 | temps GPU médian (consigné) | 3.414 ms | consigné |  | INFO |  |
| CA-80 | mode de présentation (défaut du produit) | fifo -> fifo | fifo demandé |  | PASS |  |
| CA-84 | [produit] temps CPU actif, médiane (médiane des passes) | 4.401 ms | <= 2 ms |  | FAIL | 4.476, 4.330, 4.401 ms par passe |
| CA-84 | [produit] temps CPU actif, p99 (consigné) | 9.840 ms | consigné |  | INFO |  |
| CA-85 | [produit] passe planets, décade 10^8 m | 0.2966 ms (4478 frames) | <= 0.05 ms |  | FAIL |  |
| CA-85 | [produit] passe planets, décade 10^9 m | 0.0429 ms (630 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^10 m | 0.0090 ms (655 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^11 m | 0.0390 ms (767 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^12 m | 0.0088 ms (462 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^13 m | 0.0088 ms (458 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^14 m | 0.0088 ms (510 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^15 m | 0.0088 ms (517 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décade 10^16 m | 0.0088 ms (180 frames) | <= 0.05 ms |  | PASS |  |
| CA-85 | [produit] passe planets, décades inférieures (consigné) | 10^5: 0.136 ms, 10^6: 0.155 ms, 10^7: 0.077 ms | sans seuil |  | INFO |  |
