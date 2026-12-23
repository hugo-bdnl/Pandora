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
| CA-150 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 2 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 3 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-151 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 2 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 3 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-150 | [passe 1] gitCommit sans « -dirty » | 56056d48df0f75c64f73a877bef8d82c656d3ee0 | arbre propre |  | PASS |  |
| CA-150 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 1] build | release | release |  | PASS |  |
| CA-150 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [passe 2] gitCommit sans « -dirty » | 56056d48df0f75c64f73a877bef8d82c656d3ee0 | arbre propre |  | PASS |  |
| CA-150 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 2] build | release | release |  | PASS |  |
| CA-150 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | [passe 3] gitCommit sans « -dirty » | 56056d48df0f75c64f73a877bef8d82c656d3ee0 | arbre propre |  | PASS |  |
| CA-150 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-150 | [passe 3] build | release | release |  | PASS |  |
| CA-150 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-150 | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| CA-150 | nombre de passes | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-150 | fenêtre mesurée par passe (après chauffe) | 69.7 s, 69.6 s, 69.6 s | >= 60 s |  | PASS | `durationS` de run.json vaut 0 pour le produit (pas de scénario) : fenêtre de frames.csv |
| CA-150 | fps médian (médiane des passes) | 166.3 | >= 60 | ENF-01 | PASS | 166.3, 166.3, 166.3 |
| CA-150 | p99 du temps de frame (médiane des passes) | 16.15 ms | <= 25 ms | ENF-01 | PASS | 16.12 ms, 16.29 ms, 16.15 ms |
| CA-150 | bornages d'horloge (toutes les passes) | 0 / 11154 frames, 0 / 11081 frames, 0 / 11115 frames | 0 | spec 003 CA-80 | PASS |  |
| CA-150 | débit physique (médiane des passes) | 1.000 an/s | >= 0.999 an/s | ENF-05 | PASS | 1.000, 1.000, 1.000 ; un clic manqué sur le cran 1 an/s échoue ici |
| CA-150 | frames > 25 ms (toutes les passes) | 0, 2, 0 | 0 imputable à la physique | ENF-20 | ALERT | attribution à faire : trace Tracy de l'étape ca80-tracy (aucune zone Tracy sur le fil de la physique : à examiner à la main, décision de l'orchestrateur) |
| CA-150 | temps GPU médian (consigné) | 3.395 ms | consigné |  | INFO |  |
| CA-150 | mode de présentation (défaut du produit) | fifo -> fifo | fifo demandé |  | PASS |  |
| CA-150 | images sim_stale (consigné, aucun seuil) | 0 / 11154 (0.00 %), 0 / 11081 (0.00 %), 0 / 11115 (0.00 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| CA-150 | fenêtre mesurée dans la plage de simulation (années, par passe) | 1989.5 à 2059.2, 1989.5 à 2059.2, 1989.5 à 2059.1 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| CA-151 | [produit] temps CPU actif, médiane (médiane des passes) | 1.848 ms | <= 2 ms |  | PASS | 1.848, 1.824, 1.851 ms par passe |
| CA-151 | [produit] temps CPU actif, p99 (consigné) | 3.995 ms | consigné |  | INFO |  |
| CA-152 | [produit] passe planets, décade 10^8 m (consigné) | 0.5978 ms (4474 frames) (FAIL) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^9 m (consigné) | 0.0479 ms (649 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^10 m (consigné) | 0.0091 ms (814 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^11 m (consigné) | 0.0091 ms (650 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^12 m (consigné) | 0.0089 ms (470 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^13 m (consigné) | 0.0089 ms (467 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^14 m (consigné) | 0.0089 ms (529 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^15 m (consigné) | 0.0089 ms (541 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décade 10^16 m (consigné) | 0.0089 ms (185 frames) | <= 0.05 ms |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-152 | [produit] passe planets, décades inférieures (consigné) (consigné) | 10^5: 0.188 ms, 10^6: 0.230 ms, 10^7: 0.086 ms (INFO) | sans seuil |  | INFO | consigné, non comparable à CA-85 : la spec 003 (§ 8.8, l. 291 ; § 5.1 point 2) définit CA-85 sur le `path` seul ; cette mesure est un maintien de 27 s sur Saturne (anneaux plein écran) à ~2,5e8 m, pas une passe `path` |
| CA-150 | [sonde] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-2] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| CA-150 | [pass-3] ombres actives (run.json) | shadows.enabled = true, participants = 25 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
