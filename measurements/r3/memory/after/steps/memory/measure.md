| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-82 | durée de la mesure | 23 échantillons, 60 s | >= 60 échantillons ou >= 60 s |  | PASS |  |
| CA-82 | pic RAM (Private Bytes) | 1808 Mo | <= 4 Go | ENF-04 | PASS | 23 échantillons |
| CA-82 | pic VRAM (Dedicated Usage) | 1182 Mo | <= 4 Go | ENF-04 | PASS |  |
| CA-82 | marqueurs stdout | FIRST_FRAME x1, DONE x0 | une fois chacun, dans l'ordre |  | FAIL |  |
| CA-82 | pas d'arrêt ni de plantage (code 0) | code 1, délai dépassé | 0 |  | FAIL |  |
