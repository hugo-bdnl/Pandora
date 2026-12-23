# Campagne n° 2 du banc d'entrée d'E2.1 (2026-12-23, `32fc241`) : RECEVABLE, CA-169 conclu

Seuils D151 tenus dans les deux scènes, à chacune des trois passes, arbre propre, PC au repos.

| Grandeur (passes 1 / 2 / 3) | Seuil | Référence | Variante serrée |
|---|---|---|---|
| Images par seconde, médiane | >= 60 | 170,6 / 170,0 / 170,9 | 170,9 / 171,5 / 170,6 |
| 99e centile | <= 25 ms | 14,12 / 14,62 / 14,19 | 10,93 / 10,90 / 11,14 |
| Débit, an/s | >= 1 ; >= 0,1 | 1,000 / 1,000 / 1,000 | 0,369 / 0,366 / 0,368 |
| Débit maximal sans rendu, an/s | consigné | 1,50 | 0,40 |

- **À trancher, hors D151** : variante serrée, la date affichée ne change que ~15 fois par seconde (arrêts jusqu'à 0,22 s) et recule 210 à 226 fois
  par passe, jusqu'à 3,6 j. Référence : ~160 changements par seconde, aucun recul. Les images par seconde ne le montrent pas.
- **Débit estimé (lot 1)** : 605 us par pas supplémentaire dans le monde avec 10^4 masses-tests, 201 us sans ; le noyau seul (~54 us) ne calibre pas.
- Limites : `PROTOCOLE.md` § 3 (étoiles créées non éclairantes, caméra qui ne visite pas le système créé).
