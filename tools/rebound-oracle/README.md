# rebound-oracle (local, exclu du bundle, ENF-15)

1. `python -m venv .venv && .venv/Scripts/python -m pip install rebound==5.2.2` (REBOUND est GPL : jamais importé par `src/`, aucune dépendance npm).
2. Oracle : `.venv/Scripts/python tools/rebound-oracle/reb_kepler.py 0.9 0 1000 SI 0.7,0.3,0.4` (unités `SI` ou `G1`).
3. Pandora, mêmes CI : `node tools/rebound-oracle/kepler-pandora.ts 0.9 0 1000 0.7,0.3,0.4` (Node ≥ 22, types retirés nativement).
4. Résultats de référence et configuration : `docs/physics/validation.md` § Kepler à deux corps (mesures du 2026-10-12).
