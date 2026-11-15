# Extraction des données initiales (lot P2, ADR-0004)

Python 3.12, bibliothèque standard. Réseau **au build seulement** (jamais à l'exécution du produit, EF-01). Depuis la racine :

```
python tools/data/cli.py bodies                         # data/bodies/bodies.json (header.440 : GM ; rayons : constantes.md)
python tools/data/cli.py ephemeris                      # data/ephemeris/<année>.json, 1976 à 2076, 14 corps, journalier
python tools/data/cli.py testmasses                     # jeu complet : data/testmasses/full.tmp/ -> vérification -> full/ + manifeste (~31 000 requêtes, ≈ 14 h)
python tools/data/cli.py testmasses --sample            # échantillon versionné data/testmasses/ (18 objets ; 2 par population + 99942,101955,433,65803)
python tools/data/cli.py testmasses --sample --offline  # reconversion depuis le cache seul, aucune requête réseau
python tools/data/cli.py stars                          # data/stars/stars.bin + stars.json (Gaia DR3 G <= 10 + Hipparcos 1997, ADR-0025) ; section « Catalogue d'étoiles » ci-dessous
python tools/data/cli.py stars --offline                # reconversion depuis .cache/stars/ seul, aucune requête
python tools/data/cli.py stars-dump data/stars/stars.bin --check   # empreintes, comptes de stars.json, CA-63 (20 plus brillantes, aucun doublon Gaia - Hipparcos à 3")
python tools/data/cli.py stars-dump data/stars/stars.bin --limit 20 [--hip ID] [--gaia ID]   # texte (revue)
python tools/data/cli.py stars-reference                # crates/data/tests/fixtures/stars-reference.{bin,expected.json} (parité Python / Rust)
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

## Catalogue d'étoiles (lot R3a, ADR-0025)

`python tools/data/cli.py stars` écrit `data/stars/stars.bin` (56 octets par étoile, en-tête de 128 octets, format :
`tools/data/starformat.py`) et `data/stars/stars.json` (provenance). Règles de fusion, photométrie, distances :
`docs/physics/catalogue-etoiles.md` § 3 à § 5 ; code : `tools/data/stars.py`. Réseau au build seulement.

**Sources et requêtes (extraction du 2026-11-15, UTC)**

| Catalogue | Table et version | Point d'accès | Requêtes (exactes, aussi dans `stars.json`) |
|---|---|---|---|
| Gaia DR3 (`gaia-dr3`, CC BY-NC 3.0 IGO, D31) | `gaiadr3.gaia_source`, Gaia DR3 (figé) | `https://gea.esac.esa.int/tap-server/tap/sync` (`MAXREC=1000000`, CSV) | `SELECT source_id, ra, dec, parallax, parallax_error, pmra, pmdec, phot_g_mean_mag, bp_rp FROM gaiadr3.gaia_source WHERE phot_g_mean_mag <= 10` (2026-11-15T00:58:13Z, 482 106 lignes) ; comptage `SELECT COUNT(*) AS n FROM gaiadr3.gaia_source WHERE phot_g_mean_mag <= 10` (00:58:09Z, 482 106) |
| Hipparcos 1997 (`hipparcos-1997`, CC BY-NC 3.0 IGO, crédit « ESA ») | `public.hipparcos` de l'archive Gaia ESA = ESA SP-1200 (champs H1 à H60), 118 218 entrées | même point d'accès | `SELECT hip, ra, de, rahms, dedms, vmag, hpmag, plx, e_plx, pmra, pmde, b_v FROM public.hipparcos WHERE vmag <= 10 OR (vmag IS NULL AND hpmag <= 10)` (2026-11-15T00:58:45Z, 108 003 lignes) ; comptage `SELECT COUNT(*) AS n FROM public.hipparcos WHERE vmag <= 10 OR (vmag IS NULL AND hpmag <= 10)` (00:58:44Z, 108 003) |

- **Écart au plan sur Hipparcos** : `tapvizier.cds.unistra.fr` (TAPVizieR, `I/239/hip_main`) n'a pas répondu le 2026-11-15 (connexion expirée, résolution
  DNS valide ; `vizier.cds.unistra.fr` répondait « page unavailable »). Le même catalogue ESA 1997 est publié par l'archive Gaia
  (`public.hipparcos`) : mêmes comptes que `I/239/hip_main` (118 218 entrées, 108 003 de V <= 10, `catalogue-etoiles.md` § 4), Sirius à V = −1,44 et ϖ = 379,21 mas.
  Même licence et même crédit (ESA). Si TAPVizieR revient, `I/239/hip_main` reste la source nommée par l'ADR : à re-vérifier avant une régénération.
- **Écart au plan sur Gaia** : requête synchrone (`/sync` avec `MAXREC`) au lieu d'un job asynchrone. Les jobs `/async` sont restés en phase
  `EXECUTING` plus de 5 minutes le 2026-11-15, même pour un comptage ; `/sync` rend les 482 106 lignes en 34 s. Sans `MAXREC`, le serveur coupe à 50 000 lignes :
  le comptage de contrôle détecte toute troncature (l'extraction échoue si lignes reçues ≠ lignes annoncées). `--async` choisit les jobs UWS.
- Cache : `.cache/stars/` (ignoré par git) : `gaia-dr3-g10.csv`, `hipparcos-v10.csv` (réponses brutes), les deux comptages et un `.meta.json`
  par réponse (requête, URL, date UTC, SHA-256, nombre de lignes). Les dates de `stars.json` viennent du cache : même cache, mêmes octets
  (`stars --offline` sur une autre racine redonne le même SHA-256 et le même `stars.json`).
- Contrôles à l'écriture (l'outil refuse d'écrire sinon) : lignes reçues = comptage ; CA-63 : les 20 numéros HIP de `catalogue-etoiles.md` § 4 présents
  avec la provenance Hipparcos 1997, aucune paire Gaia - Hipparcos à 3" ou moins (J2016,0, sans condition de magnitude), G <= 10 pour toute étoile Gaia.
- Pour les sorties produites : voir `stars.json` (`counts` : chaque étape de fusion ; `stars_bin` : taille, `file_sha256`, `payload_sha256`).
  Le SHA-256 de l'en-tête (octets 32 à 63) est `payload_sha256` ; `file_sha256` est celui du fichier entier.
- Choix non écrits dans la spec (à valider par astrophysicist) :
  distance estimée : tranche de 1 mag en G pour Gaia, en V pour Hipparcos (aucune tranche vide rencontrée) ;
  appariement sans test de magnitude quand Hp ou B − V manque (215 cas) ; B − V ramené au domaine −0,25 à 1,9 pour G_prédit seulement ;
  Hipparcos sans position en degrés (120 entrées) : position sexagésimale H3, H4 (0,15" de précision) ;
  Hipparcos : B − V gardé tel quel, sans drapeau « hors domaine » (ce drapeau ne vaut que pour BP − RP, § 4 bis).
