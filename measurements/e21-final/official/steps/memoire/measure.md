| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 192-MEMOIRE | [référence] [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [référence] [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 1] durée de la mesure | 31 échantillons, 85 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 1] pic RAM (Private Bytes) | 2340 Mo | <= 4 Go | ENF-04 | PASS | 31 échantillons |
| 192-MEMOIRE | [référence] [passe 1] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| 192-MEMOIRE | [référence] [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [référence] [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 2] durée de la mesure | 31 échantillons, 85 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| 192-MEMOIRE | [référence] [passe 2] pic RAM (Private Bytes) | 2335 Mo | <= 4 Go | ENF-04 | PASS | 31 échantillons |
| 192-MEMOIRE | [référence] [passe 2] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| 192-MEMOIRE | [référence] cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 1.6 s, horloge 3.15e+07 s/s; passe 2 : cran pris à 1.5 s, horloge 3.15e+07 s/s | horloge > 10 s/s après le geste | validité | PASS |  |
| 192-MEMOIRE | [référence] [passe 1] scène chargée puis publiée (36 massifs, 10000 masses-tests) | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | § 5 | PASS |  |
| 192-MEMOIRE | [référence] [passe 2] scène chargée puis publiée (36 massifs, 10000 masses-tests) | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | scene=reference, massive=36, testMasses=10000, publishedMassive=36, publishedTestMasses=10000, created=10 | § 5 | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [variante serrée] [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 1] durée de la mesure | 30 échantillons, 85 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 1] pic RAM (Private Bytes) | 2304 Mo | <= 4 Go | ENF-04 | PASS | 30 échantillons |
| 192-MEMOIRE | [variante serrée] [passe 1] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [variante serrée] [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 2] durée de la mesure | 30 échantillons, 85 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 2] pic RAM (Private Bytes) | 2299 Mo | <= 4 Go | ENF-04 | PASS | 30 échantillons |
| 192-MEMOIRE | [variante serrée] [passe 2] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| 192-MEMOIRE | [variante serrée] cran 1 an/s actif sur chaque passe (validité de la passe) | passe 1 : cran pris à 1.5 s, horloge 1.06e+07 s/s (monde en retard sur 1 an/s : débit 0.335 an/s); passe 2 : cran pris à 1.6 s, horloge 1.05e+07 s/s (monde en retard sur 1 an/s : débit 0.334 an/s) | horloge > 10 s/s après le geste | validité | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 1] scène chargée puis publiée (37 massifs, 10000 masses-tests) | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | § 5 | PASS |  |
| 192-MEMOIRE | [variante serrée] [passe 2] scène chargée puis publiée (37 massifs, 10000 masses-tests) | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | scene=tight, massive=37, testMasses=10000, publishedMassive=37, publishedTestMasses=10000, created=11 | § 5 | PASS |  |
