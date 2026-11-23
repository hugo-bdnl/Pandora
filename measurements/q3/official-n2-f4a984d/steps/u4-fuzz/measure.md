| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| CA-72 | fuzz de l'hôte, 600 s, graine 3 (release) | code 0 | code 0 |  | PASS |  |
| CA-72 | attente maximale du présentateur | 0.237 ms | <= 1000 ms | ENF-19 | PASS |  |
| CA-72 | durée maximale d'un chargement hostile | 3296.6 ms | <= 10000 ms | ENF-19 | PASS |  |
| CA-72 | durée mesurée du fuzz | 600.0 s | >= 600 s | ENF-19 | PASS |  |
| CA-72 | violation (plantage, chargement > 10 s, blocage, état modifié) | aucune | aucune | ENF-19 | PASS |  |
