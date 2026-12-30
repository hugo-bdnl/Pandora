| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 192-REF | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-REF | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-REF | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-REF | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-REF | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-REF | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-FLUIDITE | [reference] nombre de passes relevées | 3 | >= 3 | CA-169 | PASS |  |
| 192-FLUIDITE | [reference, passe 1] fluidité de la date affichée | 141.0 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-FLUIDITE | [reference, passe 2] fluidité de la date affichée | 139.9 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-FLUIDITE | [reference, passe 3] fluidité de la date affichée | 139.3 changements/s, arrêt le plus long 0.02 s, 0 recul(s) (le plus grand 0.00 j), sim_stale 0.0 % | 0 recul et sim_stale <= 1 % (convention du harnais, pas D151) | hors D151 | PASS |  |
| 192-REF | [passe 1] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.49e+16 m, fin 2.48e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-REF | [passe 2] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.49e+16 m, fin 2.48e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-REF | [passe 3] trajet de caméra du protocole (validité de la passe) | min 4e+05 m, max 1.49e+16 m, fin 2.48e+08 m ; étapes : loin, 400 km | >= 1e+16 m, puis <= 5e+05 m, puis fin entre 1.0e+08 et 6.03e+08 m (Saturne) | validité | PASS |  |
| 192-REF | nombre de passes analysées | 3 | >= 3 | CA-169 | PASS |  |
| 192-REF | fenêtre mesurée par passe (après chauffe) | 69.8 s, 69.8 s, 69.9 s | >= 60 s |  | PASS |  |
| 192-REF | [passe 1] scène chargée puis publiée (36 massifs, 10000 masses-tests) | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | § 5 | PASS |  |
| 192-REF | [passe 2] scène chargée puis publiée (36 massifs, 10000 masses-tests) | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | § 5 | PASS |  |
| 192-REF | [passe 3] scène chargée puis publiée (36 massifs, 10000 masses-tests) | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | § 5 | PASS |  |
| 192-REF | [passe 1] aucun événement parasite pendant la passe | 10 événements au journal | 10 (les poses) | § 5 | PASS |  |
| 192-REF | [passe 2] aucun événement parasite pendant la passe | 10 événements au journal | 10 (les poses) | § 5 | PASS |  |
| 192-REF | [passe 3] aucun événement parasite pendant la passe | 10 événements au journal | 10 (les poses) | § 5 | PASS |  |
| 192-REF | [passe 1] gitCommit sans « -dirty » | 628e60addf68a6ce607f2ef33b2378c96fb7006d | arbre propre |  | PASS |  |
| 192-REF | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-REF | [passe 1] build | release | release |  | PASS |  |
| 192-REF | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-REF | [passe 1] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-REF | [passe 2] gitCommit sans « -dirty » | 628e60addf68a6ce607f2ef33b2378c96fb7006d | arbre propre |  | PASS |  |
| 192-REF | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-REF | [passe 2] build | release | release |  | PASS |  |
| 192-REF | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-REF | [passe 2] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-REF | [passe 3] gitCommit sans « -dirty » | 628e60addf68a6ce607f2ef33b2378c96fb7006d | arbre propre |  | PASS |  |
| 192-REF | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| 192-REF | [passe 3] build | release | release |  | PASS |  |
| 192-REF | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| 192-REF | [passe 3] jeu de masses-tests | Full | Full | ENF-01 | PASS |  |
| 192-REF | mode de présentation (défaut du produit) | fifo | fifo |  | PASS |  |
| 192-REF | fenêtre mesurée dans la plage de simulation (années, par passe) | 1989.5 à 2059.2, 1989.5 à 2059.2, 1989.5 à 2059.4 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| 192-REF | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 1.4 s, horloge 3.15e+07 s/s (monde en retard sur 1 an/s : débit 0.999 an/s); passe 2 : cran pris à 1.4 s, horloge 3.15e+07 s/s; passe 3 : cran pris à 1.4 s, horloge 3.15e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| 192-REF | [passe 1] images par seconde, médiane | 165.4 | >= 60 | D151 | PASS |  |
| 192-REF | [passe 1] temps d'image, 99e centile | 16.37 ms | <= 25 ms | D151 | PASS |  |
| 192-REF | [passe 1] débit, sur les mêmes images | 0.999 an/s | >= 0.999 an/s | D151 | FAIL | pente du temps simulé affiché contre le temps mural |
| 192-REF | [passe 2] images par seconde, médiane | 165.2 | >= 60 | D151 | PASS |  |
| 192-REF | [passe 2] temps d'image, 99e centile | 17.03 ms | <= 25 ms | D151 | PASS |  |
| 192-REF | [passe 2] débit, sur les mêmes images | 0.999 an/s | >= 0.999 an/s | D151 | PASS | pente du temps simulé affiché contre le temps mural |
| 192-REF | [passe 3] images par seconde, médiane | 165.1 | >= 60 | D151 | PASS |  |
| 192-REF | [passe 3] temps d'image, 99e centile | 17.49 ms | <= 25 ms | D151 | PASS |  |
| 192-REF | [passe 3] débit, sur les mêmes images | 0.999 an/s | >= 0.999 an/s | D151 | PASS | pente du temps simulé affiché contre le temps mural |
| 192-REF | bornages d'horloge (consigné) | 0 / 9851, 0 / 9763, 0 / 9743 | consigné |  | INFO | un bornage : instant voulu hors de la plage des éphémérides ; ce n'est PAS l'indicateur d'un monde en retard (voir images sim_stale) |
| 192-REF | images sim_stale (consigné) | 0 / 9851 (0.00 %), 0 / 9763 (0.00 %), 0 / 9743 (0.00 %) | consigné |  | INFO | sim_stale = 1 : l'image affiche un instant différent de l'instant voulu ; seuil à décider par l'owner |
| 192-REF | images de plus de 25 ms (consigné) | 0, 0, 0 | consigné |  | INFO |  |
| 192-REF | temps GPU médian (consigné) | 3.247 ms, 3.291 ms, 3.508 ms | consigné |  | INFO |  |
| 192-REF | CPU actif du fil de rendu, médiane (consigné) | 1.693 ms, 1.684 ms, 1.690 ms | consigné |  | INFO |  |
| 192-REF | [pass-1] ombres actives (run.json) | shadows.enabled = true, participants = 33 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-REF | [pass-2] ombres actives (run.json) | shadows.enabled = true, participants = 33 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-REF | [pass-3] ombres actives (run.json) | shadows.enabled = true, participants = 33 | shadows.enabled = true et participants > 0 | CA-150 | PASS |  |
| 192-RENDU | [référence] CPU actif du fil de rendu, médiane des passes | 1.690 ms | <= 2 ms | ENF-27 | PASS | 1.693, 1.684, 1.690 ms par passe |
