# Extraction des données initiales (lot P2, ADR-0004)

Python 3.12, bibliothèque standard. Réseau **au build seulement** (jamais à l'exécution du produit, EF-01). Depuis la racine :

```
python tools/data/cli.py bodies                         # data/bodies/bodies.json (header.440 : GM ; rayons : constantes.md)
python tools/data/cli.py ephemeris                      # data/ephemeris/<année>.json, 1976 à 2076, 14 corps, journalier
python tools/data/cli.py testmasses                     # jeu complet : data/testmasses/full.tmp/ -> vérification -> full/ + manifeste (~31 000 requêtes, ≈ 14 h)
python tools/data/cli.py testmasses --sample            # échantillon versionné data/testmasses/ (18 objets ; 2 par population + 99942,101955,433,65803)
python tools/data/cli.py testmasses --sample --offline  # reconversion depuis le cache seul, aucune requête réseau
python tools/data/cli.py dump data/testmasses/2029.bin [--object ID]   # texte d'un .bin (revue)
python tools/data/cli.py verify [--rust]                # règles de l'index (parité Rust), empreintes, manifeste, échantillon sous-ensemble ; --rust : lance `cargo test -p pandora-data --test testmasses_full --locked -- --ignored` (chargeur de production sur full/ : DERNIÈRE ÉTAPE après l'extraction)
python tools/data/make_tm_reference.py                  # fichier de référence Python/Rust du format .bin (crates/data/tests/fixtures/)
python tools/data/make_fixture.py                       # crates/data/tests/fixtures/horizons-epochs.csv (TOL-31)
python -m unittest discover -s tools -t tools           # tests (sans réseau)
```

- Cache : `target/data-cache/` (ignoré par git) pour `bodies` et `ephemeris` ; `.cache/horizons/` pour `testmasses`
  (ADR-0019, ignoré par git). Chaque réponse brute y est conservée ; relancer une commande ne refait aucune requête déjà
  faite (reprise après interruption, régénération reproductible). Une entrée de cache illisible ou invalide est refaite.
  Supprimer le dossier pour réextraire.
- Masses-tests (ADR-0019) : `<année>.bin` binaire f64 little-endian (format : en-tête de `tools/data/tmformat.py` et de
  `crates/data/src/testmasses/binary.rs`) + `index.json` (version 3 : `nongravitational` = `null` ou les paramètres de l'en-tête Horizons A1, A2, A3, AMRAT, DT, ALN, NK, NM, NN, R0 ; version 2 : `set`, `recipe_version`, `horizons_api_version`,
  `solution_epoch_jd_tdb`, `files` = SHA-256 des `.bin`). Le jeu complet est écrit dans `full.tmp/`, vérifié (empreintes, en-têtes,
  ids), puis renommé en `full/` ; `tools/data/manifests/testmasses-full.json` reçoit les empreintes. Même cache -> mêmes octets.
  Mémoire : l'extraction complète garde tous les états en mémoire (≈ 1 Go).
- Recette des masses-tests (masses-tests-donnees.md § 3.6) : Horizons intègre un petit corps de `E_sol` (ligne `EPOCH=` de l'en-tête) à la première date demandée. `E_sol` et le drapeau non gravitationnel (AMRAT, A1, A2, A3) se lisent dans l'en-tête de la première réponse : la première requête de fenêtre s'il y en a une, sinon une requête d'une date (la dernière de la grille) ; une fenêtre à cheval sur `E_sol` est coupée en [début, dernier jour < E_sol] et [premier jour >= E_sol, fin] ; jambe avant = une requête dont la première date est >= `E_sol` ; jambe arrière = segments de grille sans rencontre ; une requête par fenêtre. 3 requêtes par objet sans rencontre (2 pour une comète à `E_sol` < 1976), +1 par fenêtre, −1 sonde avec fenêtre ; moyenne 3,1 sur l'échantillon. `fixtures/horizons-testmasses-direct.csv` (requêtes directes) sert de référence au test Rust.
- Débit : requêtes séquentielles, au plus une par seconde (`--min-interval-s`), reprise avec attente croissante sur
  429 / 5xx. `TLIST` est limité à 80 époques par requête (troncature silencieuse d'Horizons au-delà, vérifiée par le code).
- `data/sources.json` (rédacteur unique : l'orchestrateur) donne les `SourceId` par la clé `key`. Une clé absente est une erreur (pas de repli, ENF-12).
- Formats : en-têtes de `crates/data/src/{bodies,ephemeris,testmasses}.rs` et `crates/data/src/testmasses/binary.rs`.
- Non fait ici : fermeture par propagation (masses-tests-donnees.md § 3.4 point 2), qui exige l'intégrateur de production
  (lot P3) ; masse estimée des masses-tests (point ouvert O-3, jamais inventée : `gm_m3_per_s2` est `null` sans GM SBDB).
