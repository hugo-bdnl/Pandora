# E2.1 contre E2.2a en alternance (D-6, 2026-12-30) : le code d'E2.2a n'est pas en cause

Même scène et mêmes gestes que la campagne (`e21-reference`), produits de `410166e` et `628e60a`, huit passes en ordre A B B A A B B A, 30 s de
repos. `ab.py` rejoue et relit. Mesure de diagnostic, hors campagne. Toute la durée à 1 an/s compte (79 s), chauffe comprise.

| Moyenne de 4 passes | E2.1 | E2.2a |
|---|---|---|
| Débit, an/s | 0,99940 (0,99924 à 0,99952) | 0,99935 (0,99928 à 0,99945) |
| Images par seconde, médiane | 165,1 | 165,0 |
| Temps d'image, 99e centile, ms | 16,86 | 16,36 |
| Fil de rendu, ms | 1,582 | 1,629 |

- **Débit et images : aucune différence.** L'écart entre versions (0,00005) est plus petit que l'écart entre passes d'une même version (0,0003).
- E2.1 elle-même a reculé depuis le 2026-12-24 sur le même PC : 178,8 à 165,1 images/s, et un retard de 0,02 à 0,03 % devenu 0,05 à 0,08 %. **Le
  recul vient donc de la machine**, cause non isolée (voir D145).
- Fil de rendu : + 0,05 ms (3 %) pour E2.2a, constant aux quatre passes ; loin du plafond de 2,0 ms.
- Les huit passes sont au-dessus de 0,999. La passe 1 de la campagne officielle (0,99874 sur la même durée) reste sous le seuil.
