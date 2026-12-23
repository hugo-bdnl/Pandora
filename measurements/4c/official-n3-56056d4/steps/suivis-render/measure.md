| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| SUIVI-20 | banc e12_3x_cost | code 0 | code 0 |  | PASS |  |
| SUIVI-20 | passe `atmosphere`, limbe 400 km (médiane) | 2.643 ms (1787 images) | consigné |  | INFO | valeur de référence du suivi : limbe à 400 km 2,42 -> 2,63 ms (3 passes, RX 6700) |
| SUIVI-20 | passe `atmosphere`, disque, pôle vers la caméra (médiane) | 1.897 ms (1069 images) | consigné |  | INFO | valeur de référence du suivi : limbe à 400 km 2,42 -> 2,63 ms (3 passes, RX 6700) |
| SUIVI-20 | sous-budget à inscrire (budget-performance.md § 2.5) | 2.643 ms au limbe | décision de l'orchestrateur |  | INFO | le § 2.5 natif ne fixe rien : une valeur mesurée au repos y est à inscrire |
| SUIVI-10 | banc des libellés | code 0 | code 0 |  | PASS |  |
| SUIVI-10 | coût CPU des libellés par image (médiane, consigné) | 20.7 us (p99 26.4 us) | consigné |  | INFO | 22 marqueurs, 8 libellés ; test e12_3c_labels (release) ; le coût DANS le produit est dans CA-151 (cpu_active_ms) ; le « corps plein écran » du suivi (0,09 ms, build de test) n'a pas de banc nommé |
