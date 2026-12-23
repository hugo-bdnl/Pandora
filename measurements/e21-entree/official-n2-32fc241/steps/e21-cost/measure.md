| CA | Contrôle | Mesure | Seuil | TOL | Verdict | Détail |
|---|---|---|---|---|---|---|
| 169-COUT | banc e21_step_cost (contrôle bloc contre monde compris) | code 0, 85 s | code 0 |  | PASS |  |
| 169-COUT | [e12] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 286.6 pas/an, 28.030 us/pas (noyau seul) | consigné | CA-169 | INFO | 14 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [e12] monde sans rendu, 10000 masses-tests : calcul par an simulé | 0.4946 s/an (2.0220 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.4888 à 0.4963 s/an |
| 169-COUT | [e12] monde sans rendu, 0 masses-tests : calcul par an simulé | 0.3310 s/an (3.0209 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.3278 à 0.3318 s/an |
| 169-COUT | [reference] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 286.6 pas/an, 57.359 us/pas (noyau seul) | consigné | CA-169 | INFO | 24 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [reference] monde sans rendu, 10000 masses-tests : calcul par an simulé | 0.6665 s/an (1.5004 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.6642 à 0.6673 s/an |
| 169-COUT | [reference] monde sans rendu, 0 masses-tests : calcul par an simulé | 0.3955 s/an (2.5282 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 0.3901 à 0.3964 s/an |
| 169-COUT | [tight] noyau massif seul (bloc global isolé) : pas par an simulé et coût d'un pas | 3337.7 pas/an, 53.531 us/pas (noyau seul) | consigné | CA-169 | INFO | 25 corps, IAS15, 1PN solaire, sans aplatissement ; NOYAU SEUL, pas le coût d'un pas dans le monde |
| 169-COUT | [tight] monde sans rendu, 10000 masses-tests : calcul par an simulé | 2.5126 s/an (0.3980 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 2.4883 à 2.5312 s/an |
| 169-COUT | [tight] monde sans rendu, 0 masses-tests : calcul par an simulé | 1.0095 s/an (0.9906 an/s) | consigné | CA-169 | INFO | 12 fils, 3 tours, de 1.0005 à 1.0264 s/an |
| 169-COUT | coût marginal par pas supplémentaire dans le monde (serrée moins référence), 10000 masses-tests | 605 us/pas (+1.8461 s/an pour +3051.1 pas/an) | consigné | CA-169 | INFO | suppose le même nombre de pas dans le monde que dans le bloc isolé ; comprend aussi le 37e corps |
| 169-COUT | coût marginal par pas supplémentaire dans le monde (serrée moins référence), 0 masses-tests | 201 us/pas (+0.6140 s/an pour +3051.1 pas/an) | consigné | CA-169 | INFO | suppose le même nombre de pas dans le monde que dans le bloc isolé ; comprend aussi le 37e corps |
