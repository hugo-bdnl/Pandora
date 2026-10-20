| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| §4.3 | marqueurs stdout | FIRST_FRAME x1, DONE x1 | FIRST_FRAME puis DONE, une fois chacun |  | PASS |  |
| CA-03 | pas de plantage (code de sortie 0) | code 0 | 0 |  | PASS |  |
| CA-20 | fps médian [passe 1] | 584.8 | >= 60 |  | PASS |  |
| CA-20 | p99 du temps de frame [passe 1] | 3.15 ms | <= 25 ms |  | PASS |  |
| CA-20 | bornages d'horloge sur la fenêtre [passe 1] | 0 | 0 |  | PASS |  |
| CA-21 | temps GPU médian [passe 1] | 1.00 ms | <= 6 ms (alerte > 9) |  | INFO |  |
| CA-20 | profil d'altitude du scénario path | min 2 m, max 1e+26 m | min <= 10 m, max ~ 1e26 m |  | PASS |  |
| CA-30 | pic RAM (Private Bytes) | 742 Mo | <= 4 Go | ENF-04 | PASS | 28 échantillons |
| CA-30 | pic VRAM (Dedicated Usage) | 614 Mo | <= 4 Go | ENF-04 | PASS |  |
| CA-21 | temps GPU médian (1 passes) | 1.00 ms | cible <= 6 ms, alerte > 9 |  | INFO |  |
