## B0-5 : coût des masses-tests

- Machine (`PANDORA_MACHINE`) : PC owner : Ryzen 5 5500, RX 6700, Windows 11 Pro
- Commit : `505303a3b`
- Processeurs logiques visibles : 12
- Profil : release

J2 de la Terre et de Mars sur les masses-tests (D113) non porté par le prototype : coût final prouvé par CA-150.

| Population | Fils | Années par mesure | Masses-tests E1.1 (s/an, minimum) | Masses-tests E1.2 P-B (s/an, minimum) | Rapport des minima (verdict) | Rapport médian (appariés) | Dispersion des rapports appariés (min-max) | Rapport des sous-pas | Rapport des évaluations de force | Seuil D111 | Verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| jeu d'E1.1 (même jeu, D111) | 1 | 3 | 0.461 | 0.497 | 1.078 | 1.078 | 1.071 - 1.088 | 1.0000 | 0.9999 | <= 1,2 | PASS |
| jeu d'E1.1 (même jeu, D111) | 6 | 9 | 0.112 | 0.126 | 1.123 | 1.105 | 0.987 - 1.187 | 1.0025 | 1.0019 | <= 1,2 | PASS |
| contrainte (moitié autour de Jupiter) | 1 | 3 | 0.414 | 0.723 | 1.746 | 1.757 | 1.736 - 1.779 | 1.3680 | 1.3253 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
| contrainte (moitié autour de Jupiter) | 6 | 10 | 0.110 | 0.216 | 1.951 | 1.955 | 1.881 - 1.982 | 1.3900 | 1.3455 | <= 1,2 | au-dessus (borne haute, hors jeu d'E1.1) |
