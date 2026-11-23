| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-83 | débit physique, 300 massifs, 6 fils (médiane de 3) | 1.76 an/s | >= 1 an/s (objectif ENF-26, non bloquant) | ENF-26 | INFO | massifs seuls (le banc n'a pas de masses-tests) ; durée du processus entier, chargement de la scène compris |
| CA-83 | débit physique, 300 massifs, 1 fil (consigné) | 0.45 an/s | consigné |  | INFO |  |
| CA-83 | [lab drawcalls passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-83 | [lab drawcalls passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [lab drawcalls passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-83 | fps médian, 10^4 corps instanciés (lab drawcalls, immediate) | 165.1 | >= 60 (objectif ENF-26, non bloquant) | ENF-26 | INFO | rendu seul, sans physique |
| CA-83 | scène de charge complète (300 massifs + 10^4 masses-tests, rendu et physique simultanés) | non mesurable | consigné | ENF-26 | SKIP | crochet produit manquant : ni le produit ni lab ne chargent cette scène ; mesure partielle ci-dessus, non simultanée |
