# Harnais de départage (spec 002, lot Q1)

Python 3.12 standard + numpy. Ne dépend que des contrats du § 4 de la spec. Tout se lance depuis la racine du dépôt.

## Tests du harnais (sorties factices conformes et non conformes)

```
python -m unittest discover -s proto/tools/harness/tests -t proto/tools
```

`tests/fake_sim.py` et `tests/fake_app.py` imitent `pandora-sim` et `pandora-proto` ; le mode est choisi par
`PANDORA_FAKE_MODE` (ok, ts-drift, nondet, threads-diff, procgen-order, bad-schema, wrong-codes, slow, jitter, zfight,
clamp, crash, nomarker, badcsv, valerr, starsoff, badshots). Les états factices sont ceux de `proto/shared/reference/ts`.

## Une commande par étape

| Étape | Commande |
|---|---|
| Q2-x (recette d'une variante) | `python proto/tools/harness/cli.py q2 --variant rs --root <clone>/proto/rs --shared proto/shared --sim-exe <pandora-sim release> --sim-debug <pandora-sim debug> --app-release <pandora-proto release> --app-debug <pandora-proto debug> --out proto/results/acceptance-rs` (cpp : ajouter `--compile-commands <build>/compile_commands.json`) |
| Q3 (campagne) | `python proto/tools/harness/cli.py q3 --shared proto/shared --out proto/results/campaign-AAAA-MM-JJ --rs-root <proto/rs> --cpp-root <proto/cpp> --rs-sim <exe> --cpp-sim <exe> --rs-app <exe> --cpp-app <exe> --ts-cmd node proto/tools/ts-ref/measure-throughput.ts --ts-root=<worktree> --scene-dir=proto/shared/data/scenes` |
| Q4 (indices, verdict) | `python proto/tools/harness/cli.py q4 --metrics proto/results/agent-metrics.csv --log-dir proto/results/agent-log --q2-rs proto/results/acceptance-rs/q2.json --q2-cpp proto/results/acceptance-cpp/q2.json --campaign proto/results/campaign-AAAA-MM-JJ --out proto/results/campaign-AAAA-MM-JJ` |

Codes de sortie : 0 = aucun FAIL ; 1 = au moins un FAIL ; 2 = usage invalide ou erreur du harnais.
`q2` : `--skip-gates` saute CA-01/CA-02 (mise au point seulement). `q3 --only builds,ts,ca13,ca14,path,startup,drawcalls`,
`--dry-run`, `--reps`, `--rest-s`. Chaque étape écrit `<étape>.json` (complet) et `<étape>.md` (tableau à coller dans le
rapport de validation) ; les sorties brutes vont sous `raw/` (ignoré par git).

## Modules

| Module | Rôle |
|---|---|
| `contracts` | validation des formats du § 4 (sortie `run`, `procgen`, `frames.csv`, `run.json`) |
| `statehash`, `procgen_oracle` | hachage D7 (vérifié sur les 101 hachages de la référence TS) ; oracle du générateur du § 2.3 |
| `compare`, `tolerances` | états contre TS (CA-11, CA-12) et Horizons (TOL-01..06), seuils cités de `tolerances.md` |
| `simcli`, `physics_checks` | P-runs : CLI, CA-11 à CA-17 |
| `apprun`, `memcounters` | lancement de `pandora-proto`, marqueurs, démarrage (CA-31), mémoire (CA-30), validation (CA-25) |
| `analysis`, `png` | `frames.csv` (CA-20, 21, 28), `centroid.csv` (CA-23), `zfight.csv` (CA-24), `stars.csv` (CA-27), captures |
| `buildmeasure`, `loc` | build propre / incrémental / complet / tests, lignes de code, dépendances, `unsafe` (CA-32, CA-41) |
| `staticchecks` | D1 à D3 (rs et cpp), `unsafe` (CA-03) |
| `agents`, `indices` | `agent-metrics.csv`, CA-40, IA / IT / IP, grille, élimination, verdict |
| `q2`, `q3`, `q4`, `cli` | étapes |

## Formats (spec § 4 et § 4.4)

- `run.json` de l'application : `schema "pandora-run/1", variant, build, gitCommit, adapter, driver, presentMode,
  resolution [w, h], validation {requested, layerActive, errors, warnings, firstMessages[]}, warmupS, durationS,
  scenario` (champs supplémentaires tolérés). Si `validation.requested` et non `layerActive` : FAIL CA-25.
- `centroid.csv` : `frame,cx_px,cy_px` ; `zfight.csv` : `frame,phase,blue_px` (`phase` = `origin` | `far`) ;
  `stars.csv` : `star_id,x_px,y_px` (+ `aim_x,aim_y,aim_z` facultatifs) ; captures : `shot-<1..6>*.png`.
- `frames.csv` contient les frames de chauffe (`t_wall_s` relatif à la première) : le harnais retire `warmupS` de `run.json`.
  Passes `gpu_<passe>_ms` parmi `atmosphere_lut, planets, atmosphere, stars, galaxy, tonemap, ui`.
- CA-15 volet runner : relevé du résultat des tests dont le nom contient `runner` dans la sortie de la commande unique de
  test (nextest, libtest, CTest, Catch2) ; aucun trouvé (ou `--skip-gates`) : SKIP « à vérifier manuellement ».
- Q2 lance les builds debug avec `--validation on`, les builds release avec `--validation off`.
