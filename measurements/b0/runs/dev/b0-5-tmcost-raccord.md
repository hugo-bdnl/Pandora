## B0-5 : coût des masses-tests

- Machine (`PANDORA_MACHINE`) : **non renseignée : mesure non officielle**
- Commit : `c1d19e5e4` (arbre modifié : mesure non officielle)
- Processeurs logiques visibles : 12
- Profil : release

| Population | Fils | Masses-tests E1.1 (s/an, minimum) | Masses-tests E1.2 P-B (s/an, minimum) | Rapport des temps (min) | Rapport des temps (médiane) | Rapport des sous-pas | Rapport des évaluations de force | Seuil D111 | Verdict |
|---|---|---|---|---|---|---|---|---|---|
| jeu d'E1.1 (même jeu, D111) | 1 | 0.536 | 0.601 | 1.121 | 1.113 | 1.0000 | 1.0003 | <= 1,2 | PASS |
| jeu d'E1.1 (même jeu, D111) | 6 | 0.158 | 0.172 | 1.091 | 1.123 | 1.0000 | 1.0003 | <= 1,2 | PASS |
| contrainte (moitié autour de Jupiter) | 1 | 0.493 | 0.884 | 1.795 | 1.836 | 1.3485 | 1.3082 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
| contrainte (moitié autour de Jupiter) | 6 | 0.153 | 0.282 | 1.840 | 1.968 | 1.3485 | 1.3082 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
