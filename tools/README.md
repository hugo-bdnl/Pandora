# Outils de mesure et d'empaquetage (lot Q0)

Python 3.12, bibliothèque standard seulement (aucune dépendance à installer). Tout se lance depuis la racine du dépôt.

## Tests du harnais et de l'empaquetage

```
python -m unittest discover -s tools -t tools
```

Fixtures : `tools/harness/tests/fixtures/` (`frames_ok.csv`, `run_ok.json`, `state_a.json`, `state_b.json`), régénérables par
`python tools/harness/tests/make_fixtures.py`. Données synthétiques : elles testent la mécanique, ce ne sont pas des mesures.

## Commandes (`python tools/harness/cli.py ...`)

| Commande | CA | Rôle |
|---|---|---|
| `build [--root .] [--reps 5] [--integrator crates/sim/src/ias15.rs] [--target-dir D]` | CA-12 | `cargo build -p pandora-app --bin pandora --locked` (dev, sans `lab`) : amorce, médiane de 5 pour (a) un commentaire et (b) une instruction ajoutés au fichier de l'intégrateur, reconstruction sur fichier restauré, arbre git propre, binaire sans « -dirty » |
| `startup --exe EXE [--reps 5] [--run-json RUN.json] [-- ARGS]` | CA-81 | lancement jusqu'à `PANDORA_FIRST_FRAME` (stdout), médiane <= 5 s ; ENF-03 : `testMassSet` du `--run-json` doit être `Full` (absent : FAIL « non prouvé ») |
| `memory --exe EXE [--timeout-s 90] [-- ARGS]` | CA-82 | pics RAM (Private Bytes, ctypes) et VRAM (`typeperf` Dedicated Usage) <= 4 Go ; échantillon 1 s |
| `runs --exe EXE --n 50 --out DIR [-- ARGS]` | CA-13 | n exécutions, `--metrics DIR/run-NNN` ajouté ; stdout, stderr, run.json, frames.csv conservés par exécution ; marqueurs et code de sortie contrôlés |
| `analyze OUT_DIR --criteria ca10,ca11,ca14,ca80,ca84,ca85 [--base-b-ms B] [--refresh-hz HZ] [--profiling]` | CA-10, 11, 14, 80, 84, 85, 67 | statistiques de `frames.csv` sur la fenêtre mesurée, tableau par décade, CPU actif, fps/p99, présentation (CA-14 : fréquence de l'écran = `--refresh-hz`, sinon `displayRefreshHz` de run.json ; provenance affichée ; ni l'un ni l'autre : FAIL « non prouvé ») ; contrôle du build (« -dirty », profilage) et de la validation ; `ca80` (ENF-01) exige `testMassSet` = `Full` dans run.json (ADR-0019) |
| `compare A.json B.json --limit-m X --ca CA-.. --tol TOL-..` | P1, P2 | écart de position max par corps entre deux états ; la limite vient de `docs/physics/tolerances.md` (jamais codée ici) |

Option globale `--out-campaign DIR` (avant la commande) : écrit `DIR/steps/<commande>/{measure.json,measure.md,campaign.json}`.
`harness.campaign.load_campaign(DIR)` relit ce découpage (et la disposition à plat) : correction **H2** (le `run_q4` du
prototype ne lisait que la racine). Correction **D5** : `buildmeasure.run_ca12`.
Code de sortie : 0 aucun FAIL ; 1 au moins un FAIL ; 2 usage invalide ou erreur du harnais.

## Dossier portable

```
python tools/package/make_portable.py --version X.Y.Z --out <dossier> [--root .] [--allow-missing-data] [--no-zip]
```

Vérifie l'absence de `tracy-client` (`cargo tree -e features -p pandora-app --locked`, avec contrôle positif
`--features profiling`), compile en release `--locked` sans profilage, copie `pandora.exe`, `data/`, `assets/`, vérifie que
chaque fichier de `assets/` a une entrée `` `assets/chemin` `` (depuis la racine, `*` dans un segment, convention ENF-14) dans `assets/LICENSES.md` (CA-04), contrôle le contenu (aucun
`pandora-lab`/`pandora-sim`), produit le zip. ADR-0019 : **échoue** (avant le build) si `data/sources.json`, `data/bodies/`
`data/ephemeris/` manquent ou si `data/testmasses/full/` est absent ou diffère du manifeste versionné
`tools/data/manifests/testmasses-full.json` (objets, années, SHA-256 de l'index et de chaque `.bin`, via
`data.tmdataset.verify_against_manifest`) ; jamais de repli sur l'échantillon. Sous `data/testmasses/` seul `full/` est copié
(pas l'échantillon) et la copie est revérifiée. Étape 2c (U4k, W-13) : génère la partie de démo `data/saves/demo-meteor-moon.pandora-save`
par `cargo run --release --locked -p pandora-sim-cli -- game demo --set full --out data/saves/demo-meteor-moon.pandora-save`
(commande de développement équivalente, depuis la racine ; la CLI relit et recharge la partie, code 1 si le hachage D7 diffère),
contrôle le résumé JSON `pandora-game-demo/1` (taille et SHA-256 du fichier, jeu `full`, hachage D7) et recontrôle le SHA-256 de
la copie ; fichier absent ou rechargement en échec : **le packaging s'arrête** (sans ce fichier, « Démo » est grisée). `user/` est créé par l'application au premier lancement, pas ici.

## Formats lus par le harnais (à écrire par `app::metrics` et `lab`)

`frames.csv` (une ligne par frame, chauffe comprise ; `t_wall_s` relatif à la première frame ; le harnais retire `warmupS`) :

| Colonne | Unité | Notes |
|---|---|---|
| `frame` | - | entier, consécutif |
| `t_wall_s` | s | horloge murale, strictement croissante |
| `cpu_frame_ms` | ms | durée CPU totale de la frame du fil de rendu, attentes comprises |
| `cpu_active_ms` | ms | temps CPU actif du fil de rendu (spec § 5.2) : attentes exclues |
| `cpu_wait_ms` | ms | attentes de synchronisation (acquisition, présentation, barrières) ; `active + wait <= frame` (+0,01) |
| `cpu_submit_ms` | ms | préparation des instances -> retour de la soumission (définition CA-28 du prototype) |
| `gpu_total_ms` | ms | temps GPU de la frame (timestamps) |
| `gpu_<passe>_ms` | ms | une colonne par passe, nom libre (`gpu_planets_ms` requise par CA-10/CA-85) |
| `sim_t_tdb_s` | s | temps simulé TDB |
| `sim_clamped` | 0/1 | bornage d'horloge sur cette frame |
| `sim_stale` | 0/1 | 1 si l'instant de l'image reçue diffère bit à bit de l'instant voulu, `HostHandle::present_tdb_s()` ; un instant borné (`sim_clamped`) ou une pause ne comptent pas |
| `cam_altitude_m` | m | altitude de la caméra (décades de CA-10/85) |

`run.json` (`schema` = `"pandora-run/2"`) : `build` ("debug"|"release"), `profiling` (bool), `gitCommit` (se termine par
`-dirty` si l'arbre l'était), `adapter`, `driver`, `presentModeRequested`, `presentModeObtained` (chaînes ; si différents,
`presentFallbackReason` non vide obligatoire, CA-14), `resolution` [w, h], `validation` {`requested`, `layerActive`
(bool), `errors`, `warnings` (entiers), `firstMessages` (liste)}, `warmupS`, `durationS` (s), `scenario` (chaîne, ou
`null` pour le produit), `testMassSet` (`"Full"` | `"Sample"`, jeu de masses-tests chargé, ADR-0019 point 4 ; optionnel pour
le contrat, mais absent ou `Sample` = FAIL pour les mesures officielles ENF-01/ENF-03). Champs supplémentaires tolérés (`physics`, `snapshotStats`, `lastPhase`...).

Marqueurs stdout : `PANDORA_FIRST_FRAME` (première frame interactive) puis `PANDORA_DONE`, une fois chacun, sur leur propre
ligne ; code de sortie 0.

États (`compare`, `states.py`) : `{"tTdbS": f64, "bodies": [{"id", "positionM": [x,y,z], "velocityMPerS": [..]}], "stateSha256": hex}`.
Hachage D7 : SHA-256 des octets LE de t puis, par corps dans l'ordre de la scène, x,y,z,vx,vy,vz,GM (f64).

## Campagne de performance officielle (lot Q3)

```
set PANDORA_MACHINE=<machine>        (obligatoire : refus sinon)
python tools/q3/run_q3.py            mesures officielles -> measurements/q3/official/ ; --rehearsal : répétition non officielle ; --list : durées
```

Une seule commande enchaîne : compilations (`build`, `portable`), repos de 5 min, sonde du dossier portable, CA-81, CA-80 / 84 / 85 (scène
de référence jouée par `tools/q3/drive.ps1`), CA-82, Tracy, `lab path`, CA-83, mesures d'U4 (CA-76, CA-72), puis `summary.md` (un verdict par
CA). Elle réutilise `harness.apprun`, `harness.analysis`, `harness.campaign` ; `apprun.launch` a reçu `during=` (pilotage de la fenêtre
après la première frame). Procédure complète, seuils, gestes manuels : `measurements/q3/PROTOCOLE.md`. Tests : `tools/q3/tests/`.

## Non porté du prototype (hors Q0)

`q2`/`q4` (`q3` : voir ci-dessus), `agents`, `indices`, `loc`, `staticchecks`, `simcli`, `physics_checks`, `procgen_oracle`, `png`, centroïdes
(`jitter`, `zfight`, `stars`) et `tolerances.py` (valeurs TOL-xx du prototype, périmées) : à porter au lot qui en a besoin.
