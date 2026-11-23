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
| CA-80 | [passe 1] gitCommit sans « -dirty » | 6110994ca52b4b41cd172912912aa81185af010e | arbre propre |  | PASS |  |
| CA-80 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 1] build | release | release |  | PASS |  |
| CA-80 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 2] gitCommit sans « -dirty » | 6110994ca52b4b41cd172912912aa81185af010e | arbre propre |  | PASS |  |
| CA-80 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 2] build | release | release |  | PASS |  |
| CA-80 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | [passe 3] gitCommit sans « -dirty » | 6110994ca52b4b41cd172912912aa81185af010e | arbre propre |  | PASS |  |
| CA-80 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-80 | [passe 3] build | release | release |  | PASS |  |
| CA-80 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-80 | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-80 | nombre de passes | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-80 | fenêtre mesurée par passe (après chauffe) | 74.6 s, 74.4 s, 74.3 s | >= 60 s |  | PASS | `durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv |
| CA-80 | fps médian (médiane des passes) | 164.9 | >= 60 | ENF-01 | PASS | 165.0, 164.9, 164.9 |
| CA-80 | p99 du temps de frame (médiane des passes) | 9.44 ms | <= 25 ms | ENF-01 | PASS | 9.49 ms, 9.44 ms, 9.37 ms |
| CA-80 | bornages d'horloge (toutes les passes) | 0 / 12256 frames, 0 / 12217 frames, 0 / 12226 frames | 0 | spec 003 CA-80 | PASS |  |
| CA-80 | débit physique (médiane des passes) | 1.000 an/s | >= 0.999 an/s | ENF-05 | PASS | 1.000, 1.000, 1.000 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-80 | frames > 25 ms (toutes les passes) | 0, 1, 1 | 0 imputable à la physique | ENF-20 | ALERT | attribution à faire : trace Tracy de l'étape ca80-tracy (aucune zone Tracy sur le fil de la physique : à examiner à la main, décision de l'orchestrateur) |
| CA-80 | temps GPU médian (consigné) | 3.295 ms | consigné |  | INFO |  |
| CA-80 | mode de présentation (défaut du produit) | fifo -> fifo | fifo demandé |  | PASS |  |
| CA-80 | images sim_stale (consigné, aucun seuil) | 0 / 12256 (0.00 %), 0 / 12217 (0.00 %), 0 / 12226 (0.00 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| CA-80 | fenêtre mesurée dans la plage de simulation (années, par passe) | 1984.0 à 2058.5, 1984.0 à 2058.4, 1984.0 à 2058.3 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| CA-84 | [produit] temps CPU actif, médiane (médiane des passes) | 1.609 ms | <= 2 ms |  | PASS | 1.686, 1.599, 1.609 ms par passe |
| CA-84 | [produit] temps CPU actif, p99 (consigné) | 2.864 ms | consigné |  | INFO |  |
| CA-85 | [produit] passe planets, décade 10^8 m (consigné) | 0.2614 ms (4486 frames) (FAIL) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^9 m (consigné) | 0.0430 ms (653 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^10 m (consigné) | 0.0089 ms (776 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^11 m (consigné) | 0.0394 ms (653 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^12 m (consigné) | 0.0087 ms (482 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^13 m (consigné) | 0.0087 ms (466 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^14 m (consigné) | 0.0087 ms (528 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^15 m (consigné) | 0.0087 ms (536 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décade 10^16 m (consigné) | 0.0087 ms (185 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-85 | [produit] passe planets, décades inférieures (consigné) (consigné) | 10^5: 0.130 ms, 10^6: 0.142 ms, 10^7: 0.074 ms (INFO) | sans seuil |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
