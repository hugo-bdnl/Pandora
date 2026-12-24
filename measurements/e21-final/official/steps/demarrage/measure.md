| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 192-DEMARRAGE | démarrage jusqu'à PANDORA_FIRST_FRAME (médiane de 5) | 3.68 s | <= 5 s | ENF-03 | PASS |  |
| 192-DEMARRAGE | jeu de masses-tests | Full | Full | ENF-03 | PASS |  |
| 192-DEMARRAGE | essais (consignés, un seul à froid au mieux) | 3.79, 3.64, 3.68, 3.66, 3.72 s | consigné |  | INFO | mesure à chaud (cache disque) ; démarrage à froid : voir PROTOCOLE.md (facultatif) |
| 192-DEMARRAGE | découpage du démarrage par phase, s (écart à la campagne 4c n° 3) | adapter 0.094 (+0.006), event_loop 0.002 (-0.001), window 0.030 (+0.001), renderer 1.170 (-0.037), source 2.311 (-1.107), sky 0.106 (-0.138), total 3.725 (-1.258) | consigné |  | INFO | renderer : pipelines et shaders ; source : données et monde ; sky : catalogue d'étoiles |
