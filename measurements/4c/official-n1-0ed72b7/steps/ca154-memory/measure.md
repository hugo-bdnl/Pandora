| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-154 | [passe 1] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-154 | [passe 1] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 1] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-154 | [passe 1] durée de la mesure | 33 échantillons, 90 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| CA-154 | [passe 1] pic RAM (Private Bytes) | 1984 Mo | <= 4 Go | ENF-04 | PASS | 33 échantillons |
| CA-154 | [passe 1] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
| CA-154 | [passe 2] marqueurs stdout | FIRST_FRAME x1, DONE x1 | une fois chacun, dans l'ordre |  | PASS |  |
| CA-154 | [passe 2] pas d'arrêt ni de plantage (code 0) | code 0 | 0 |  | PASS |  |
| CA-03 | [passe 2] stderr vide (aucune panique) | vide | vide |  | PASS |  |
| CA-154 | [passe 2] durée de la mesure | 33 échantillons, 90 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| CA-154 | [passe 2] pic RAM (Private Bytes) | 1984 Mo | <= 4 Go | ENF-04 | PASS | 33 échantillons |
| CA-154 | [passe 2] pic VRAM (Dedicated Usage) | 1764 Mo | <= 4 Go | ENF-04 | PASS |  |
