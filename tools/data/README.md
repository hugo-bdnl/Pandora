# Extraction des données initiales (lot P2, ADR-0004)

Python 3.12, bibliothèque standard. Réseau **au build seulement** (jamais à l'exécution du produit, EF-01). Depuis la racine :

```
python tools/data/cli.py bodies                         # data/bodies/bodies.json (header.440 : GM ; rayons : constantes.md)
python tools/data/cli.py ephemeris                      # data/ephemeris/<année>.json, 1976 à 2076, 14 corps, journalier
python tools/data/cli.py testmasses                     # data/testmasses/ : liste complète de 10 000 objets (~35 000 requêtes, 12 à 16 h)
python tools/data/cli.py testmasses --per-population 2 --include 99942,101955,433,65803   # échantillon (~1 min)
python tools/data/make_fixture.py                       # crates/data/tests/fixtures/horizons-epochs.csv (TOL-31)
python -m unittest discover -s tools -t tools           # tests (sans réseau)
```

- Cache : `target/data-cache/` (ignoré par git). Chaque réponse brute y est conservée ; relancer une commande ne refait
  aucune requête déjà faite (reprise après interruption, régénération reproductible). Supprimer le dossier pour réextraire.
- Recette des masses-tests (masses-tests-donnees.md § 3.6) : Horizons intègre un petit corps de `E_sol` (ligne `EPOCH=` de l'en-tête) à la première date demandée. Une requête de sonde lit `E_sol` et le drapeau non gravitationnel (AMRAT, A1, A2, A3 de l'en-tête) ; jambe avant = une requête dont la première date est >= `E_sol` ; jambe arrière = segments de grille sans rencontre ; une requête par fenêtre. 2 à 3 requêtes par objet sans rencontre, +1 à +2 par fenêtre. `fixtures/horizons-testmasses-direct.csv` (requêtes directes) sert de référence au test Rust.
- Débit : requêtes séquentielles, au plus une par seconde (`--min-interval-s`), reprise avec attente croissante sur
  429 / 5xx. `TLIST` est limité à 80 époques par requête (troncature silencieuse d'Horizons au-delà, vérifiée par le code).
- `data/sources.json` (rédacteur unique : l'orchestrateur) donne les `SourceId` par la clé `key`. Une clé absente est une erreur (pas de repli, ENF-12).
- Formats : en-têtes de `crates/data/src/{bodies,ephemeris,testmasses}.rs`.
- Non fait ici : fermeture par propagation (masses-tests-donnees.md § 3.4 point 2), qui exige l'intégrateur de production
  (lot P3) ; masse estimée des masses-tests (point ouvert O-3, jamais inventée : `gm_m3_per_s2` est `null` sans GM SBDB).
