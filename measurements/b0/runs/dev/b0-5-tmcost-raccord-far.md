## B0-5 : coût des masses-tests

- Machine (`PANDORA_MACHINE`) : **non renseignée : mesure non officielle**
- Commit : `c1d19e5e4` (arbre modifié : mesure non officielle)
- Processeurs logiques visibles : 12
- Profil : release

| Population | Fils | Masses-tests E1.1 (s/an, minimum) | Masses-tests E1.2 P-B (s/an, minimum) | Rapport des temps (min) | Rapport des temps (médiane) | Rapport des sous-pas | Rapport des évaluations de force | Seuil D111 | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| jeu d'E1.1 (même jeu, D111) | 1 | 0.551 | 0.707 | 1.284 | 1.283 | 1.0000 | 1.0002 | <= 1,2 | FAIL |
| jeu d'E1.1 (même jeu, D111) | 6 | 0.156 | 0.196 | 1.257 | 1.191 | 1.0000 | 1.0002 | <= 1,2 | FAIL |
| contrainte (moitié autour de Jupiter) | 1 | 0.504 | 0.954 | 1.893 | 1.930 | 1.3485 | 1.3083 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
| contrainte (moitié autour de Jupiter) | 6 | 0.147 | 0.301 | 2.045 | 2.010 | 1.3485 | 1.3083 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
