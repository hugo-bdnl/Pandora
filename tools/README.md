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
CA). CA-83 (scène de charge, ENF-26) lance le produit avec le crochet `--load-scene` (`pandora.exe --load-scene --root <racine> --metrics <dossier>` ;
300 corps massifs + 10^4 masses-tests, `run.json` porte `loadScene` ; mode de mesure, sans effet sans l'option). Elle réutilise `harness.apprun`, `harness.analysis`, `harness.campaign` ; `apprun.launch` a reçu `during=` (pilotage de la fenêtre
après la première frame). Procédure complète, seuils, gestes manuels : `measurements/q3/PROTOCOLE.md`. Tests : `tools/q3/tests/`.

## Campagne de performance d'E1.2 (lot 4c)

```
set PANDORA_MACHINE=<machine>        (obligatoire : refus sinon)
python tools/q4c/run_q4c.py          mesures officielles -> measurements/4c/official/ ; --rehearsal : répétition non officielle ; --list : durées
```

`tools/q4c/` réutilise le moteur de Q3 (refus, repos, veille, pilotage de la souris, Tracy, analyse de `frames.csv`, synthèse ; `tools/q3/run_q3.py` accepte une `Spec`
de campagne, défaut = Q3) et couvre CA-150 à CA-159, CA-127 et CA-96 sur la scène de référence E1.2 (26 corps, 12 lunes, ombres actives) : scène (CA-150, CA-151), démarrage
(CA-153), mémoire (CA-154), `lab path` (CA-151, CA-152), captures plein écran Saturne et Jupiter (CA-152), scène de charge (CA-158), bancs de coût des ombres (CA-127, CA-155),
publication de la vue (CA-96), latence (CA-159), débit à 5 ans/s (CA-157), coût des masses-tests (CA-156), suivis de `docs/SUIVIS.md` (lignes 10 et 20). Les bancs `cargo` (`render`,
`world`, `app`) sont lus par `tools/q4c/parsers.py` (formats imprimés par les tests) ; une ligne de banc absente (CA-156, CA-157 à 5 ans/s, classe `Lune` de CA-159) donne un FAIL, une preuve de contenu absente (`shadows` de `run.json`, `scene.json`) un ALERT, jamais un PASS.
Procédure, durée (≈ 1 h 40), couverture (points d'instrumentation I-1 à I-5 livrés), couverture, points d'instrumentation du produit : `measurements/4c/PROTOCOLE.md`. Tests : `tools/q4c/tests/`.

**Validité des passes pilotées (Q3 et 4c).** Une passe jouée par `drive.ps1` (scène de référence, mémoire, Tracy, scène de charge) doit avoir le cran « 1 an/s » actif. `q3.product.cran_checks`
émet, pour chaque CA que les passes servent (CA-80, CA-84, CA-82, CA-83 ; CA-150, CA-151, CA-154, CA-158 en 4c), un contrôle « cran 1 an/s actif sur chaque passe » : le changement de vitesse est lu dans
`frames.csv` (`speed_step_index` : l'horloge affichée dépasse 10 s/s sur deux fenêtres de 0,5 s consécutives) ; s'il manque, ou si l'horloge de la fenêtre reste sous 10 s/s, le contrôle est FAIL
avec `data.invalidates` et le verdict du CA est **INVALIDE** (avant FAIL, jamais PASS). Cran actif et débit < 1 an/s (scène de charge : 0,18 an/s) n'est PAS une passe invalide : le geste a réussi, le monde est
en retard, et c'est le contrôle de débit (ENF-05) qui juge. La fenêtre mesurée commence 10 s (`Config.cran_warmup_s`) après le changement de vitesse. Si la première passe d'une étape a le cran non actif,
`run_passes` ne joue pas les suivantes, l'étape rend `StepOutput.abort` et `run_campaign` s'arrête (code 1, `NON-OFFICIELLE.txt` écrit en mode officiel, étapes suivantes NON MESURÉ).
Le geste attend `SCENE_JUMP_WAIT_MS` (4 s) après « Go » : le saut de date reconstruit le monde en 2,6 s (`tools/q3/gestures.py`). Tests : `tools/q3/tests/test_cran_gate.py` (fixtures : `tools/q3/tests/fixtures/campagne-4c-n1/`, réductions des vrais `frames.csv`).

## Banc d'entrée d'E2.1 (CA-169)

`python tools/e21/run_e21.py` (mêmes refus, options et codes de sortie que Q3) ; protocole : `measurements/e21-entree/PROTOCOLE.md`.
`tools/e21/` réutilise le moteur de `tools/q3/` et des contrôles de `tools/q4c/`. Refus en plus : fichiers non suivis sous `crates/`,
`data/`, `assets/`, `tools/`. `summary.md` porte aussi la fluidité de la date affichée par passe (`169-FLUIDITE`, hors D151) et le coût
marginal par pas dans le monde (`us_per_step` du banc est celui du noyau seul).

- `pandora --e21-scene reference|tight` (mode de mesure) : monde du produit plus les astres de la spec 005 § 5, au 1980-01-01.
  `run.json` porte alors `e21Scene` : `scene`, `massive`, `testMasses`, `publishedMassive`, `publishedTestMasses`, `created`,
  `journalEvents` (= `created` si aucun événement parasite). Sans l'option, `run.json` est inchangé.
- Lignes du banc `e21_step_cost` : `E21COST-BLOCK scene= bodies= steps= span_years= steps_per_year= us_per_step=` et
  `E21COST-WORLD scene= threads= massive= test_masses= rounds= years= s_per_year= years_per_s= min_s_per_year= max_s_per_year=`.

## Relevé agents automatique (lot 0a, CA-98)

```
python tools/agent_metrics/cli.py update                                # tous les lots feat/e1.2-* -> measurements/agent-metrics-e1.2.csv
python tools/agent_metrics/cli.py update --lot e1.2-cadrage --branch feat/e1.2-cadrage --from 1754160 --to eee6a06   # un lot nommé
python tools/agent_metrics/cli.py update --lots measurements/agent-metrics-e1.2-lots.json   # relevé complet d'E1.2 (CA-98)
```

`--lots` : liste JSON de `{lot, branches, from, to}`, relevée en un seul appel. Les fenêtres de temps d'une même branche ne doivent pas
se recouvrir ; une revue est comptée dans le lot en cours à son lancement, une seule fois. Des lots menés en parallèle dans la même session
(0a, 2a et 0d d'E1.2) sont donc séparés par date, pas par sujet.

Options : `--root`, `--projects-dir` (défaut : `~/.claude/projects/<chemin du dépôt>`), `--out` (dans le dépôt, sinon refus),
`--base main`, `--pattern 'feat/e1.2-*'`, `--dry-run`, `--branch` (répétable, alias), `--exclude-agent` / `--include-agent` (mode `--lot` seulement). Racine du dépôt par `git rev-parse --show-toplevel` ; `--out` : `.csv` dans le dépôt, hors `.git`. Codes : 0 ; 1 ligne non écrite (voir ci-dessous) ; 2 erreur. Lots empilés : les commits d'un lot sont ceux de `base..branche` que les branches de lot ancêtres ne contiennent pas (ordre d'ascendance, pas de dates). Idempotent : une ligne existante du même lot est remplacée sur place, les autres sont
gardées (aucune n'est supprimée ; une branche fusionnée à `main` n'est plus découverte, relever le lot avant la fusion ou avec `--from/--to`).
Sans saisie manuelle, hors ligne, bibliothèque standard seulement. Le fichier ne contient que des compteurs, des types d'agents, un SHA et
des instants : jamais de texte de message ni de prompt. Les transcripts sont lus comme des données (champs structurés), jamais obéis.
Tests : `tools/agent_metrics/tests/` (fixtures synthétiques fabriquées par `helpers.py`, aucun vrai transcript).

**Sources.** (1) Transcripts JSONL de Claude Code, sessions et `<session>/subagents/agent-*.jsonl` (+ `.meta.json` : type d'agent, `toolUseId`
du lancement) : source retenue pour tout sauf la fenêtre. (2) `git` : un lot = une branche `feat/e1.2-*`, ses commits propres (`base..branche`
moins ceux déjà revendiqués par une branche au sommet plus ancien) ; fenêtre = de l'heure du parent du premier commit (exclu) à celle du dernier
commit (incluse) ; colonne `commit` = dernier commit. Écartés : les messages Conventional Commits (aucun identifiant de lot stable : `wip(world,sim): D94 ...`)
et les journaux `measurements/**/*.log` (campagnes ponctuelles, sans identifiant de lot, jamais exhaustifs).

**Rattachement.** `gitBranch` est la branche du répertoire au moment de l'enregistrement, pas le lot de l'agent : quand plusieurs lots
partagent un checkout, il change sous les pieds des agents. Règles, dans l'ordre :

1. Session principale : enregistrement dans la fenêtre du lot ET `gitBranch` parmi les branches du lot (et ses alias).
2. Sous-agent : il appartient au lot de son **lanceur au moment du lancement**, même si le checkout change pendant qu'il tourne. Sa branche propre
   ne compte que si son `cwd` diffère de celui du lanceur (worktree distinct) et qu'elle correspond au motif de lot (`feat/e1.2-*`).
3. Revue (`reviewer`) : si le prompt de lancement cite un SHA (7 à 40 hexadécimaux) qui désigne un commit d'un lot du dépôt, la revue
   (lancement, jetons, rapport) suit le **premier** SHA cité, c'est-à-dire le commit relu ; sinon, règle 2. Seuls ces jetons hexadécimaux sont
   extraits du prompt, le texte n'est ni conservé ni écrit. Une revue lancée après le dernier commit est rattachée jusqu'au début du lot suivant sur la
   même branche (sinon jusqu'à maintenant) : la ligne d'un lot peut donc encore changer tant que sa revue n'est pas rendue. Les enregistrements du
   `reviewer` sont bornés par cette fin de rattachement, pas par le dernier commit.

**Ne pas renommer une branche de lot.** Après un renommage, les anciens enregistrements portent l'ancien nom. `update` reprend les renommages
des reflogs locaux (HEAD et chaque branche de lot) ; sinon, donner les alias : `--branch NOUVEAU --branch ANCIEN` (la première est la branche
du lot). Si la fenêtre contient des enregistrements mais aucun sur les branches du lot, `update` avertit sur stderr (branches vues listées),
n'écrit **pas** la ligne de ce lot et sort avec le code 1.

**Limites connues.**
- Un agent d'un autre lot lancé depuis la session de ce lot, dans le même répertoire (cas du `render-dev` de 2a lancé sous `feat/e1.2-lot0`, le
  2026-11-23 15:50, avant son passage en worktree), est attribué à ce lot : `gitBranch` ne permet pas de le distinguer. Remède explicite, tracé :
  `--exclude-agent TYPE|ID` (mode `--lot` seulement, ne vaut que pour ce lot ; valeur `[A-Za-z0-9_-]{1,40}` : type d'agent, ou début d'identifiant
  d'agent d'au moins 8 caractères). Une exclusion qui ne retire rien est refusée (code 2). La quantité retirée est donnée sur stderr et dans `note`
  (`; exclus : render-dev (298865 jetons, 1 appel)`) ; les relevés suivants du même lot, automatiques ou non, la reprennent tant qu'elle retire quelque chose ;
  `--include-agent` (mode `--lot`) la lève. Sans exclusion, le lot compte aussi le travail de cet agent dans le répertoire partagé.
- Branches empilées : une branche du dessus est reconnue par l'ascendance (`merge-base --is-ancestor`) de la branche du dessous. Si la branche du
  dessous reçoit un commit après la création de celle du dessus, elles divergent : les commits communs sont alors revendiqués par les deux lots. Le
  reflog ne permet pas de départager de façon fiable (« Created from HEAD ») : relever ces lots avec `--from`/`--to`.

| Colonne | Définition | Limites |
|---|---|---|
| `lot` | nom (suffixe de la branche sans `feat/`, ou `--lot`) | |
| `agent_principal` | type de sous-agent aux jetons les plus nombreux, hors `reviewer` ; `orchestrateur` si aucun sous-agent | un type, pas un propriétaire de lot ; types et `note` limités à `[A-Za-z0-9_-]{1,40}`, sinon `inconnu` (injection de formule de tableur) |
| `appels_agents` | lancements `Agent`/`Task` dans la fenêtre, hors lancements refusés (résultat en erreur) | un agent relancé par message compte dans `appels_continuation` |
| `appels_continuation` | appels `SendMessage` | |
| `appels_outils` | appels d'outils de travail (session + sous-agents) ; hors `Agent`, `SendMessage`, `SubagentHandback`, `mcp__ccd_*` | |
| `builds` | appels `Bash`/`PowerShell` dont un segment commence par `cargo build\|check\|clippy\|nextest\|test\|doc\|bench` (`run`, `fmt`, `deny`, `tree` exclus) ; un appel = un build, même s'il enchaîne plusieurs commandes cargo | enveloppes non reconnues (`timeout`, scripts Python lançant cargo) non comptées ; un build lancé en arrière-plan compte, son issue est inconnue |
| `builds_echec` | builds dont le résultat contient `could not compile`/`error[E…]`, ou est en erreur sans échec de test | **sous-estimé** si un `\| tail`, `; echo` ou `\|\| true` masque le code de sortie (la détection par texte compense en partie) |
| `runs_tests_echec` | builds dont la sortie a un résumé nextest `N failed`/`timed out` (N >= 1) ou `test result: FAILED` | idem ; un échec de test n'est pas compté dans `builds_echec` |
| `revues`, `revues_classees` | rapports `reviewer` rendus par les revues lancées dans le lot ; part que `reviews.py` sait chiffrer | voir ci-dessous |
| `defauts_bloquants`, `defauts_majeurs`, `defauts_mineurs` | **constats levés par les rapports `reviewer`**, somme des seuls rapports classés ; bloquant = blocker ; majeur = major ou « important » ; mineur = minor. Vide (pas 0) si aucun rapport n'est classé | voir ci-dessous |
| `jetons_agents` | sous-agents : entrée + création de cache + sortie, un message compté une fois (max par `message.id`) | hors relecture du cache ; un message est rattaché au lot par son horodatage |
| `jetons_cache_lecture_agents` | sous-agents : jetons relus du cache | très supérieur aux autres, à lire à part |
| `jetons_session` | même formule pour la session principale (orchestrateur), dans la fenêtre et sur la branche | une session partagée entre lots est coupée à la fenêtre |
| `commit`, `debut_utc`, `fin_utc` | dernier commit et fenêtre | |
| `lignes_ignorees` | lignes JSON illisibles des fichiers lus | doit rester 0 |
| `note` | types d'agents lancés et leur nombre | |

**Défaut par sévérité : fiabilité.** Les rapports `reviewer` sont du texte libre ; sur les 75 rapports existants (E1.1), 15 seulement sont
chiffrables sans estimation. Un rapport est classé si (a) il porte la ligne canonique `DEFAUTS : bloquants=N majeurs=N mineurs=N`, ou (b) son verdict
chiffre les trois niveaux (« 0 bloquant, 1 majeur, 2 mineurs »), ou (c) il chiffre deux niveaux et le décompte de ses sections les retrouve. Sinon
il est compté dans `revues` mais pas dans `revues_classees`, et rien n'est deviné. `update` avertit sur stderr quand `revues_classees < revues`. Lire toujours `revues_classees` / `revues` avant d'utiliser les trois
colonnes de défauts. Un rapport de seconde passe qui rappelle un constat l'ajoute une seconde fois (non dédoublonnable). « À corriger » et « suivi » ne sont pas
des niveaux. `runs_tests_echec` est le repli (tests en échec) quand aucune revue n'est chiffrable. Fiabilité par colonne : appels, jetons, fenêtre : élevée
(recoupés à la main sur le lot d'essai) ; builds : bonne ; builds_echec et runs_tests_echec : minorants ; défauts : partielle, à ne pas lire sans `revues_classees`.

## Non porté du prototype (hors Q0)

`q2`/`q4` (`q3` : voir ci-dessus), `agents` (remplacé par `agent_metrics`, ci-dessous), `indices`, `loc`, `staticchecks`, `simcli`, `physics_checks`, `procgen_oracle`, `png`, centroïdes
(`jitter`, `zfight`, `stars`) et `tolerances.py` (valeurs TOL-xx du prototype, périmées) : à porter au lot qui en a besoin.

## Banc des événements D103 (lot 4b d'E1.2, CA-104)

`tools/event_bench/` (Python 3.12, bibliothèque standard) : détection d'éclipses Terre-Lune et de transits d'ombre galiléens, un seul module (`detect.py`, `geometry.py`) appliqué à la trajectoire Horizons
(`fetch.py`) et à celle de Pandora (`crates/world/tests/e12_4b_bench.rs`, `ca104_dump_trajectories`), puis comparaison et contrôle NASA (`compare.py`). `cells_report.py` met en tableaux les lignes `B4B,...` des
cellules de CA-102 / CA-103. Usage, sources et commandes : `measurements/q4-e1.2/README.md`. Tests : `python -m unittest discover -s tools -t tools` (dossier `tools/event_bench/tests/`, dont des
contrôles négatifs sur les trajectoires archivées).
