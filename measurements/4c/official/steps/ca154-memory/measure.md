| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-154 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-154 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-154 | [passe 1] durée de la mesure | 34 échantillons, 93 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| CA-154 | [passe 1] pic RAM (Private Bytes) | 2301 Mo | <= 4 Go | ENF-04 | PASS | 34 échantillons |
| CA-154 | [passe 1] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| CA-154 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-154 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-154 | [passe 2] durée de la mesure | 34 échantillons, 93 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| CA-154 | [passe 2] pic RAM (Private Bytes) | 2309 Mo | <= 4 Go | ENF-04 | PASS | 34 échantillons |
| CA-154 | [passe 2] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| CA-154 | cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 8.6 s, horloge 3.16e+07 s/s; passe 2 : cran pris à 8.6 s, horloge 3.16e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
