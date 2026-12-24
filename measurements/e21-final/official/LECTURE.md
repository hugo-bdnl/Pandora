# Campagne finale d'E2.1, n° 2 (`410166e`) : RECEVABLE, tous les seuils tenus

Officielle, arbre propre, 12 étapes jouées, aucune sautée, 44,7 min, aucune veille, charge CPU 1 % au départ. Barrière complète
(3051/3051) et niveau lent (49/49) verts sur le même commit juste avant. Les 15 `phase.log` ne contiennent ni erreur, ni panique,
ni reprise de surface : la panne de la campagne n° 1 ne s'est pas reproduite, et sa correction n'a pas eu à servir ici.

| Critère | Référence (36 massifs) | Variante serrée (37 massifs) | Seuil |
|---|---|---|---|
| Images par seconde, médiane, par passe | 178,8 ; 179,2 ; 178,5 | 171,7 ; 172,0 ; 172,0 | ≥ 60 |
| Temps d'image, 99e centile, ms | 14,19 ; 14,32 ; 14,10 | 10,87 ; 10,95 ; 11,17 | ≤ 25 |
| Débit, an/s | 1,000 aux trois passes | 0,342 ; 0,339 ; 0,340 | ≥ 1 ; ≥ 0,1 |
| Fil de rendu, ms | 1,515 | 1,698 | ≤ 2,0 |
| Mémoire vive ; vidéo, Mo (pic) | 2340 ; 1764 | 2304 ; 1764 | ≤ 4 Go chacune |

| Autre mesure | Valeur | Seuil |
|---|---|---|
| Démarrage, médiane de 5, à chaud | 3,68 s | ≤ 5 s |
| Ombres, pire scène | 2,338 ms | ≤ 2,6 ms (D117) |
| Effet d'une création ou modification (CA-193), médianes | 0,128 ; 0,116 ; 0,116 s | ≤ 0,5 s |
| Débit estimé contre mesuré (CA-194) | facteurs 1,00 et 1,07 | ≤ 2 |
| Date affichée, variante serrée (CA-202) | 0 recul, arrêt ≤ 18 ms | 0 recul, ≤ 50 ms |
| Sources secondaires, consigné | +0,038 ms | 0,3 ms, non bloquant |

Limites : le débit de référence est plafonné par la vitesse choisie (1 an/s), il ne dit pas la marge ; le démarrage est à chaud ;
CA-193 ne compte ni la saisie ni la présentation par le GPU. Une lecture de la liste des processus et du journal a eu lieu pendant
le banc d'ombres `e12_2b_cost`.
