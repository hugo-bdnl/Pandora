| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-158 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-158 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-158 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-158 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-158 | [passe 3] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-158 | [passe 3] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 3] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-158 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 2.2 s, horloge 5.17e+06 s/s (monde en retard sur 1 an/s : débit 0.164 an/s); passe 2 : cran pris à 2.2 s, horloge 5.2e+06 s/s (monde en retard sur 1 an/s : débit 0.165 an/s); passe 3 : cran pris à 2.2 s, horloge 5.66e+06 s/s (monde en retard sur 1 an/s : débit 0.179 an/s) | horloge > 10 s/s après le geste | validité | PASS |  |
| CA-158 | [passe 1] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-158 | [passe 1] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-158 | [passe 1] build | release | release |  | PASS |  |
| CA-158 | [passe 1] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-158 | [passe 2] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-158 | [passe 2] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-158 | [passe 2] build | release | release |  | PASS |  |
| CA-158 | [passe 2] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-158 | [passe 3] gitCommit sans « -dirty » | 9892b9a71f5564fe74bcb86d25a042e6a8fe04f3 | arbre propre |  | PASS |  |
| CA-158 | [passe 3] build avec/sans fonctionnalité profiling | profiling=False | profiling=False |  | PASS |  |
| CA-158 | [passe 3] build | release | release |  | PASS |  |
| CA-158 | [passe 3] résolution | 1920x1080 | 1920x1080 | ENF-01 | PASS |  |
| CA-158 | scène de charge chargée (corps massifs, masses-tests : chargés puis publiés) | 300 massifs, 10000 masses-tests (publiés : 300, 10000); 300 massifs, 10000 masses-tests (publiés : 300, 10000); 300 massifs, 10000 masses-tests (publiés : 300, 10000) | 300 massifs, 10000 masses-tests | ENF-26 | PASS |  |
| CA-158 | nombre de passes, scène de charge | 3 | >= 3 | spec 003 § 8 : 3 passes | PASS |  |
| CA-158 | fenêtre mesurée par passe, scène de charge (après chauffe) | 71.8 s, 71.1 s, 70.6 s | >= 60 s |  | PASS |  |
| CA-158 | fps médian, scène de charge complète (médiane des passes) | 164.2 | >= 60 (objectif ENF-26, non bloquant) | ENF-26 | INFO | scène de charge complète, un seul processus produit : rendu et physique simultanés ; 164.0, 164.2, 164.4 |
| CA-158 | débit physique, scène de charge complète (médiane des passes) | 0.165 an/s | >= 1 an/s (objectif ENF-26, non bloquant) | ENF-26 | ALERT | scène de charge complète, un seul processus produit : rendu et physique simultanés ; 0.164, 0.165, 0.179 ; un clic manqué sur le cran 1 an/s donne ~0 ici |
| CA-158 | p99 du temps de frame, scène de charge (consigné) | 37.87 ms | consigné |  | INFO |  |
| CA-158 | bornages d'horloge, scène de charge (consigné) | 0 / 8496 frames, 0 / 8705 frames, 0 / 8758 frames | consigné |  | INFO | un bornage = la physique n'a pas suivi l'horloge demandée : débit réel inférieur au cran |
| CA-158 | fenêtre mesurée dans la plage de simulation (années, par passe) | 1981.8 à 1993.5, 1981.8 à 1993.5, 1981.8 à 1994.4 | [1976,0 ; 2076,99[ | D42 | PASS | scène : saut de date avant le cran 1 an/s (tools/q3/gestures.py) ; hors plage, l'horloge borne et le débit chute |
| CA-158 | débit physique, 300 massifs, 6 fils (médiane de 3) | 1.78 an/s | >= 1 an/s (objectif ENF-26, non bloquant) | ENF-26 | INFO | massifs seuls (le banc n'a pas de masses-tests) ; durée du processus entier, chargement de la scène compris |
| CA-158 | débit physique, 300 massifs, 1 fil (consigné) | 0.48 an/s | consigné |  | INFO |  |
| CA-158 | [lab drawcalls passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-158 | [lab drawcalls passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [lab drawcalls passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-158 | fps médian, 10^4 corps instanciés (lab drawcalls, immediate) | 166.0 | >= 60 (objectif ENF-26, non bloquant) | ENF-26 | INFO | rendu seul, sans physique |
