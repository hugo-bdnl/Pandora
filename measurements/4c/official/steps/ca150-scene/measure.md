| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-150 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-150 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-150 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-150 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-150 | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-150 | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-150 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.7 s, horloge 3.16e+07 s/s; passe 2 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 3 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-151 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.7 s, horloge 3.16e+07 s/s; passe 2 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 3 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-150 | [passe 1] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-150 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 1] build | release | release |  | PASS |  |
| CA-150 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [passe 2] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-150 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 2] build | release | release |  | PASS |  |
| CA-150 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [passe 3] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-150 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 3] build | release | release |  | PASS |  |
| CA-150 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | nombre de passes | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-150 | fenêtre mesurée par passe (après chauffe) | 69.8 s, 69.7 s, 69.5 s | >= 60 s |  | PASS | `durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv |
| CA-150 | fps médian (médiane des passes) | 165.2 | >= 60 | ENF-01 | PASS | 165.2, 165.1, 165.2 |
| CA-150 | p99 du temps de frame (médiane des passes) | 16.15 ms | <= 25 ms | ENF-01 | PASS | 16.29 ms, 16.15 ms, 16.05 ms |
| CA-150 | bornages d'horloge (toutes les passes) | 0 / 10674 frames, 0 / 10699 frames, 0 / 10699 frames | 0 | spec 003 CA-80 | PASS |  |
| CA-150 | débit physique (médiane des passes) | 1.000 an/s | >= 0.999 an/s | ENF-05 | PASS | 1.000, 1.000, 1.000 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-150 | frames > 25 ms (toutes les passes) | 0 | 0 | ENF-20 | PASS | aucune frame longue : rien à imputer à la physique |
| CA-150 | temps GPU médian (consigné) | 3.559 ms | consigné |  | INFO |  |
| CA-150 | mode de présentation (défaut du produit) | fifo -> fifo | fifo demandé |  | PASS |  |
| CA-150 | images sim_stale (consigné, aucun seuil) | 0 / 10674 (0.00 %), 0 / 10699 (0.00 %), 0 / 10699 (0.00 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| CA-150 | fenêtre mesurée dans la plage de simulation (années, par passe) | 1989.5 à 2059.3, 1989.5 à 2059.2, 1989.5 à 2059.1 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| CA-151 | [produit] temps CPU actif, médiane (médiane des passes) | 1.849 ms | <= 2 ms |  | PASS | 1.849, 1.867, 1.841 ms par passe |
| CA-151 | [produit] temps CPU actif, p99 (consigné) | 4.036 ms | consigné |  | INFO |  |
| CA-152 | [produit] passe planets, décade 10^8 m (consigné) | 0.6140 ms (4252 frames) (FAIL) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^9 m (consigné) | 0.0478 ms (604 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^10 m (consigné) | 0.0091 ms (755 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^11 m (consigné) | 0.0091 ms (632 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^12 m (consigné) | 0.0089 ms (446 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^13 m (consigné) | 0.0089 ms (436 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^14 m (consigné) | 0.0089 ms (494 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^15 m (consigné) | 0.0089 ms (503 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^16 m (consigné) | 0.0089 ms (177 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décades inférieures (consigné) (consigné) | 10^5: 0.206 ms, 10^6: 0.269 ms, 10^7: 0.089 ms (INFO) | sans seuil |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-150 | [sonde] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-2] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-3] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
