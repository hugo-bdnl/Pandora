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
| CA-80 | [passe 1] gitCommit sans « -dirty » | f4a984d3c38ff38c1e9f28a78bae44e4bae28f48 | arbre propre |  | PASS |  |
| CA-80 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 1] build | release | release |  | PASS |  |
| CA-80 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 2] gitCommit sans « -dirty » | f4a984d3c38ff38c1e9f28a78bae44e4bae28f48 | arbre propre |  | PASS |  |
| CA-80 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 2] build | release | release |  | PASS |  |
| CA-80 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 3] gitCommit sans « -dirty » | f4a984d3c38ff38c1e9f28a78bae44e4bae28f48 | arbre propre |  | PASS |  |
| CA-80 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 3] build | release | release |  | PASS |  |
| CA-80 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | nombre de passes | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-80 | fenêtre mesurée par passe (après chauffe) | 74.5 s, 74.4 s, 74.5 s | >= 60 s |  | PASS | `durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv |
| CA-80 | fps médian (médiane des passes) | 165.3 | >= 60 | ENF-01 | PASS | 165.3, 165.5, 165.0 |
| CA-80 | p99 du temps de frame (médiane des passes) | 14.87 ms | <= 25 ms | ENF-01 | PASS | 14.65 ms, 14.88 ms, 14.87 ms |
| CA-80 | bornages d'horloge (toutes les passes) | 0 / 11307 frames, 0 / 11274 frames, 0 / 10975 frames | 0 | spec 003 CA-80 | PASS |  |
| CA-80 | débit physique (médiane des passes) | 1.000 an/s | >= 0.999 an/s | ENF-05 | PASS | 1.000, 1.000, 1.000 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-80 | frames > 25 ms (toutes les passes) | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-80 | temps GPU médian (consigné) | 3.108 ms | consigné |  | INFO |  |
| CA-80 | mode de présentation (défaut du produit) | fifo -> fifo | fifo demandé |  | PASS |  |
| CA-80 | images sim_stale (consigné, aucun seuil) | 1185 / 11307 (10.48 %), 1184 / 11274 (10.50 %), 1163 / 10975 (10.60 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| CA-80 | fenêtre mesurée dans la plage de simulation (années, par passe) | 1984.1 à 2058.5, 1984.1 à 2058.5, 1984.1 à 2058.6 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| CA-84 | [produit] temps CPU actif, médiane (médiane des passes) | 2.275 ms | <= 2 ms |  | FAIL | 2.275, 2.292, 2.166 ms par passe |
| CA-84 | [produit] temps CPU actif, p99 (consigné) | 9.994 ms | consigné |  | INFO |  |
| CA-85 | [produit] passe planets, décade 10^8 m (consigné) | 0.1646 ms (4034 frames) (FAIL) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^9 m (consigné) | 0.0418 ms (590 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^10 m (consigné) | 0.0088 ms (690 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^11 m (consigné) | 0.0166 ms (586 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^12 m (consigné) | 0.0078 ms (438 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^13 m (consigné) | 0.0076 ms (427 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^14 m (consigné) | 0.0075 ms (472 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^15 m (consigné) | 0.0070 ms (484 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^16 m (consigné) | 0.0077 ms (166 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décades inférieures (consigné) (consigné) | 10^5: 0.117 ms, 10^6: 0.130 ms, 10^7: 0.055 ms (INFO) | sans seuil |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
