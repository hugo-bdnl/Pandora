# Lecture de la campagne n° 3 (2026-12-23, commit `56056d4`)

Campagne **recevable** : 16 étapes jouées en 96,8 min, CPU 2,5 % au départ, aucune veille, cran 1 an/s actif sur chaque passe.
Elle lève la réserve R3 d'E1.2 (performance non remesurée après le lot 4d). Comparaison : campagne n° 2 (`../official/`, commit `9892b9a`).

| Mesure | N° 2 | N° 3 | Seuil |
|---|---|---|---|
| Fps médian, scène de référence (CA-150) | 165,2 | 166,3 | ≥ 60 |
| Temps GPU médian (CA-150) | 3,559 ms | 3,395 ms | consigné |
| CPU actif du fil de rendu (CA-151) | 1,849 ms | 1,848 ms | ≤ 2,0 ms |
| Ombres, pire scène (CA-127, CA-155) | 2,339 ms | 2,336 ms | ≤ 2,6 ms |
| Saturne plein écran, passe planètes (CA-152) | 0,5944 ms | 0,5934 ms | consigné |
| Démarrage, médiane de 5 (CA-153) | 4,98 s | 4,97 s | ≤ 5 s |
| Masses-tests E1.2 / E1.1, 1 fil et 6 fils (CA-156) | ×1,266 et ×1,318 | ×1,290 et ×1,213 | ≤ ×1,2 |
| Débit, scène de charge (CA-158) | 0,165 an/s | 0,164 an/s | 1 an/s, non bloquant |

## Contrôles non verts

- **CA-156, FAIL** (code de sortie 1 du programme) : écart déjà accepté par D139 (×1,25 à ×1,33). À 1 fil ×1,290, à 6 fils ×1,213.
- **CA-158, ALERT** : écart déjà accepté par D142, optimisation à faire avant E2.
- **CA-150, ALERT** : 2 images de plus de 25 ms sur 33 350, dans la passe 2 seulement (0 en campagne n° 2). **Non imputées à la physique** :
  - image 9408 (25,27 ms, t = 59,06 s, 400 km d'altitude) : l'image précédente a coûté 19,99 ms de GPU au lieu d'environ 4,4 ;
  - image 12808 (26,83 ms, t = 80,40 s) : 24,54 ms d'attente du fil de rendu, GPU normal (3,69 ms) ;
  - dans les deux cas le CPU actif reste à environ 2 ms, `sim_stale` = 0 et le débit à 1,000 an/s. La passe Tracy n'a aucune image longue.

  C'est une déduction depuis `frames.csv` : la trace n'a pas de zone sur le fil de la physique, et la cause exacte n'est pas établie.

## Limites

- Radeon Software s'est relancé seul avant un premier départ, refusé par le programme, puis a été refermé. Il était absent au départ et à la
  fin ; le programme ne contrôle pas les processus entre les deux, donc un retour temporaire n'est pas exclu.
- Mode d'alimentation « Utilisation normale », comme en campagne n° 2 (le protocole recommande « Meilleures performances »).
- CA-153 n'a que 0,03 s de marge, et ne mesure le démarrage qu'à chaud.
