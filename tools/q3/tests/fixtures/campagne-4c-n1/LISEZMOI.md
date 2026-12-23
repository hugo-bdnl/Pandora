# Fixtures : campagne 4c n° 1 (2026-12-21, commit 0ed72b7)

Réductions des vrais `frames.csv` de `measurements/4c/official-n1-0ed72b7/raw/` (ces sorties ne sont pas modifiées ; `run.json` copié tel quel).
Colonnes conservées : celles que lit le harnais (`FRAMES_REQUIRED` et `sim_stale`). Une image sur 20, sauf la fenêtre du saut de date
(t_wall_s de 4,4 à 8,0 s), gardée en entier ; la colonne `frame` est renumérotée (le contrat exige des numéros consécutifs). Les statistiques de
fps ne sont donc pas celles de la campagne ; l'horloge simulée (`sim_t_tdb_s`), elle, est exacte.

- `ca150-scene-pass-1` : cran 1 an/s NON actif. Saut de date vers 1980 à 7,25 s (Go appuyé à 4,60 s : 2,64 s de saut), puis 1 s/s jusqu'à la fin.
- `ca158-load-scene-pass-1` : cran actif, monde en retard (horloge à ~5,7e6 s/s, soit 0,18 an/s) : n'est PAS une passe invalide.
