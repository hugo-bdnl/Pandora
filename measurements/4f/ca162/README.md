# CA-162 : volets M de CA-13, CA-14 et CA-67 rejoués pour E1.2

Nuit du 22 au 23/12/2026, code `3423d08`, PC de référence laissé libre, RX 6700, pilote AMD 26.12.1, écran 165 Hz, 1920 × 1080.
Données brutes dans `.cache/ca162/` (local).

| CA | Résultat | Verdict |
|---|---|---|
| CA-13 | 50 exécutions `drawcalls` release consécutives, 0 arrêt, codes de sortie 0, stderr vides, 0 ligne `watchdog` | PASS |
| CA-67 | `jitter` : écart du centroïde 0 px sur 7 226 images (seuil 0,5) ; `zfight` : 0 pixel bleu à l'origine et au loin ; 0 erreur de validation sur `path`, `jitter`, `zfight` (debug) | PASS |
| CA-14 | `drawcalls` en `immediate` : médianes 167,0, 165,7 et 167,6 fps pour plus de 181,5 | **FAIL** |

Deux premiers essais de CA-13 invalides (mauvaise commande : chemin relatif, puis `cli.py runs` qui ajoute `--metrics` alors que
`pandora-lab` attend `--out`) : aucun n'a ouvert le programme, non comptés. Série valide faite avec `measurements/t-e3/run_series.py`.

## CA-14 : E1.1 et E1.2 alternés, même séance

Tag `e1.1` recompilé sur ce PC (`aea07f0`), trois passes par version, en alternance.

| Passe | E1.1 fps médian / soumission CPU (ms) | E1.2 fps médian / soumission CPU (ms) |
|---|---|---|
| 1 | 171,7 / 4,639 | 177,4 / 4,392 |
| 2 | 178,3 / 4,420 | 177,7 / 4,384 |
| 3 | 174,1 / 4,579 | 176,2 / 4,429 |

- E1.1 échoue aussi aujourd'hui (198 à 203 fps le 28/10/2026, pilote 26.10.1) : pas de recul mesurable d'E1.2 face à E1.1.
- Sur les 50 exécutions de CA-13 : médianes de 167,0 à 181,2 fps, aucune au-dessus du seuil.
- Le temps vient de la soumission CPU (3,74 ms alors, 4,4 à 4,6 ms aujourd'hui), pas de l'attente (0,38 ms). La cause côté PC
  (pilote, Windows, programmes en fond) n'est pas isolée ; la baisse rejoint la réserve R9 (débit à 6 fils en baisse de 26 %).
- Pas de capture Tracy : la seconde branche du critère (cause documentée par un appel bloquant) n'est pas remplie.
