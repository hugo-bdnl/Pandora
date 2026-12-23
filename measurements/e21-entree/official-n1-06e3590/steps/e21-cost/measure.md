| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 169-COUT | banc e21_step_cost (contrôle bloc contre monde compris) | code 0, 85 s | code 0 |  | PASS |  |
| 169-COUT | [e12] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 286.6 pas/an, 28.495 us/pas (noyau seul) | consigné | CA-169 | INFO | 14 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [e12] monde sans rendu, 10000 masses-tests : calcul par an simulé | 0.4917 s/an (2.0337 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.4917 à 0.4966 s/an |
| 169-COUT | [e12] monde sans rendu, 0 masses-tests : calcul par an simulé | 0.3306 s/an (3.0251 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.3241 à 0.3567 s/an |
| 169-COUT | [reference] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 286.6 pas/an, 58.045 us/pas (noyau seul) | consigné | CA-169 | INFO | 24 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [reference] monde sans rendu, 10000 masses-tests : calcul par an simulé | 0.6657 s/an (1.5022 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.6623 à 0.6676 s/an |
| 169-COUT | [reference] monde sans rendu, 0 masses-tests : calcul par an simulé | 0.3953 s/an (2.5295 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.3894 à 0.3960 s/an |
| 169-COUT | [tight] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 3337.7 pas/an, 54.042 us/pas (noyau seul) | consigné | CA-169 | INFO | 25 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [tight] monde sans rendu, 10000 masses-tests : calcul par an simulé | 2.5255 s/an (0.3960 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 2.5152 à 2.5604 s/an |
| 169-COUT | [tight] monde sans rendu, 0 masses-tests : calcul par an simulé | 1.0080 s/an (0.9921 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 1.0065 à 1.0350 s/an |
| 169-COUT | coût marginal par pas supplémentaire dans le monde (serrée moins référence), 10000 masses-tests | 610 us/pas (+1.8598 s/an pour +3051.1 pas/an) | consigné | CA-169 | INFO | suppose le même nombre de pas dans le monde que dans le bloc isolé ; comprend aussi le 37e corps |
| 169-COUT | coût marginal par pas supplémentaire dans le monde (serrée moins référence), 0 masses-tests | 201 us/pas (+0.6127 s/an pour +3051.1 pas/an) | consigné | CA-169 | INFO | suppose le même nombre de pas dans le monde que dans le bloc isolé ; comprend aussi le 37e corps |
