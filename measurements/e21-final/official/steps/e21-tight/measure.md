| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 192-SER | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-SER | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-SER | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-SER | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-SER | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-SER | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-FLUIDITE | [tight] nombre de passes relevées | 3 | >= 3 | CA-169 | PASS |  |
| 192-FLUIDITE | [tight, passe 1] fluidité de la date affichée | 153.6 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-FLUIDITE | [tight, passe 2] fluidité de la date affichée | 154.7 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-FLUIDITE | [tight, passe 3] fluidité de la date affichée | 152.9 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-SER | [passe 1] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.48e+16 m, fin 2.49e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-SER | [passe 2] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.49e+16 m, fin 2.49e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-SER | [passe 3] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.49e+16 m, fin 2.49e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-SER | nombre de passes analysées | 3 | >= 3 | CA-169 | PASS |  |
| 192-SER | fenêtre mesurée par passe (après chauffe) | 70.0 s, 69.9 s, 70.2 s | >= 60 s |  | PASS |  |
| 192-SER | [passe 1] scène chargée puis publiée (37 massifs, 10000 masses-tests) | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | § 5 | PASS |  |
| 192-SER | [passe 2] scène chargée puis publiée (37 massifs, 10000 masses-tests) | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | § 5 | PASS |  |
| 192-SER | [passe 3] scène chargée puis publiée (37 massifs, 10000 masses-tests) | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | § 5 | PASS |  |
| 192-SER | [passe 1] aucun événement parasite pendant la passe | 11 événements au journal | 11 (les poses) | § 5 | PASS |  |
| 192-SER | [passe 2] aucun événement parasite pendant la passe | 11 événements au journal | 11 (les poses) | § 5 | PASS |  |
| 192-SER | [passe 3] aucun événement parasite pendant la passe | 11 événements au journal | 11 (les poses) | § 5 | PASS |  |
| 192-SER | [passe 1] gitCommit sans « -dirty » | 410166e62168c735e6ad749195627331b7f41a58 | arbre propre |  | PASS |  |
| 192-SER | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-SER | [passe 1] build | release | release |  | PASS |  |
| 192-SER | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-SER | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-SER | [passe 2] gitCommit sans « -dirty » | 410166e62168c735e6ad749195627331b7f41a58 | arbre propre |  | PASS |  |
| 192-SER | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-SER | [passe 2] build | release | release |  | PASS |  |
| 192-SER | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-SER | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-SER | [passe 3] gitCommit sans « -dirty » | 410166e62168c735e6ad749195627331b7f41a58 | arbre propre |  | PASS |  |
| 192-SER | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-SER | [passe 3] build | release | release |  | PASS |  |
| 192-SER | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-SER | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-SER | mode de présentation (défaut du produit) | fifo | fifo |  | PASS |  |
| 192-SER | fenêtre mesurée dans la plage de simulation (années, par passe) | 1983.2 à 2007.2, 1983.2 à 2006.9, 1983.2 à 2007.1 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| 192-SER | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 1.5 s, horloge 1.08e+07 s/s (monde en retard sur 1 an/s : débit 0.342 an/s); passe 2 : cran pris à 1.5 s, horloge 1.07e+07 s/s (monde en retard sur 1 an/s : débit 0.339 an/s); passe 3 : cran pris à 1.4 s, horloge 1.07e+07 s/s (monde en retard sur 1 an/s : débit 0.340 an/s) | horloge > 10 s/s après le geste | validité | PASS |  |
| 192-SER | [passe 1] images par seconde, médiane | 171.7 | >= 60 | D151 | PASS |  |
| 192-SER | [passe 1] temps d'image, 99e centile | 10.87 ms | <= 25 ms | D151 | PASS |  |
| 192-SER | [passe 1] débit, sur les mêmes images | 0.342 an/s | >= 0.1 an/s | D151 | PASS | pente du temps simulé affiché contre le temps mural |
| 192-SER | [passe 2] images par seconde, médiane | 172.0 | >= 60 | D151 | PASS |  |
| 192-SER | [passe 2] temps d'image, 99e centile | 10.95 ms | <= 25 ms | D151 | PASS |  |
| 192-SER | [passe 2] débit, sur les mêmes images | 0.339 an/s | >= 0.1 an/s | D151 | PASS | pente du temps simulé affiché contre le temps mural |
| 192-SER | [passe 3] images par seconde, médiane | 172.0 | >= 60 | D151 | PASS |  |
| 192-SER | [passe 3] temps d'image, 99e centile | 11.17 ms | <= 25 ms | D151 | PASS |  |
| 192-SER | [passe 3] débit, sur les mêmes images | 0.340 an/s | >= 0.1 an/s | D151 | PASS | pente du temps simulé affiché contre le temps mural |
| 192-SER | bornages d'horloge (consigné) | 0 / 10756, 0 / 10822, 0 / 10730 | consigné |  | INFO | un bornage : instant voulu hors de la plage des éphémérides ; ce n'est PAS l'indicateur d'un monde en retard (voir images sim_stale) |
| 192-SER | images sim_stale (consigné) | 0 / 10756 (0.00 %), 0 / 10822 (0.00 %), 0 / 10730 (0.00 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| 192-SER | images de plus de 25 ms (consigné) | 0, 0, 0 | consigné |  | INFO |  |
| 192-SER | temps GPU médian (consigné) | 4.079 ms, 4.091 ms, 4.084 ms | consigné |  | INFO |  |
| 192-SER | CPU actif du fil de rendu, médiane (consigné) | 1.694 ms, 1.701 ms, 1.698 ms | consigné |  | INFO |  |
| 192-SER | [pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 34 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-SER | [pass-2] ombres actives (run.json) | shadows.enabled = true, participants = 34 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-SER | [pass-3] ombres actives (run.json) | shadows.enabled = true, participants = 34 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-RENDU | [variante serrée] CPU actif du fil de rendu, médiane des passes | 1.698 ms | <= 2 ms | ENF-27 | PASS | 1.694, 1.701, 1.698 ms par passe |
| CA-202 | [variante serrée] aucun recul de la date, arrêt le plus long, à chaque passe | 0 recul(s) / 18 ms, 0 recul(s) / 17 ms, 0 recul(s) / 18 ms | 0 recul et arrêt <= 50 ms | D163 | PASS |  |
