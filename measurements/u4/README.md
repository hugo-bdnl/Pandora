# U4g : mesures et clôture du lot sauvegarde (plan U4 § 4, § 6, § 10)

Partie **automatisable** d'U4g. Le contrôle à l'écran (§ 6.3) et la vidéo CA-46 (§ 6.1, volet D) restent à faire avec l'owner
(sections vides plus bas).

- Commit mesuré : `dfd325f1f1b4fadd2cd9e65a7efbfae5339e665f` (branche `feat/e1.1-suite`) ; arbre propre au départ, puis seuls
  les fichiers de ce dossier et `crates/ui/tests/u3g_cost.rs` (un cas ajouté) sont modifiés.
- `PANDORA_MACHINE` : **non posée**, donc toutes les mesures sont **non officielles** (le § 6 demande une machine de
  référence au repos, D18). Machine réelle : `DESKTOP-RCVTEH3`, AMD Ryzen 5 5500 (6 c / 12 t), 15,9 Go, Windows 11 Pro
  (10.0.26300), rustc 1.99.0, poste de dev (environ 5,8 Go libres avant la campagne de fuzz, soit plus de 5 Go).
  `CARGO_BUILD_JOBS=4`. Date : 2026-11-16.

## Synthèse

| Critère | Valeur mesurée | Verdict |
|---|---|---|
| Partie de démo régénérée, jeu complet | 7 909 839 o, SHA-256 `770928135c1bbfbd8fa813830573061e7b228201288a50578949930c85db945c`, `state_hash` `e08e2a70b751bf71e8f4ff917416c1f2f05c3e3ebf804f278d61f0109d5f6e1f`, `present_tdb_s` 822204000, 0 avertissement | fait |
| CA-72 / ENF-19, fuzz hôte 10 min, graine 3 (après correctif de comptabilité) | `PASS [600.474s]` ; 26 275 entrées (13 130 scénarios, 13 145 parties, 10 minutes complètes par format) ; 0 violation ; attente maximale du présentateur 0,273 ms (limite 1 000 ms) ; chargement maximal 1 428 ms (limite 10 s) ; 3 443 scénarios et 1 838 parties acceptés | TENU |
| EF-31b (3) taille d'une partie du jeu complet | 7,94 Mo au plus (limite 32 Mo ; seuil « compression v2 » 16 Mo) | TENU |
| EF-31b (3) chargement, médiane de 5 | j12 (hôte réel) : 0,083 à 0,086 s ; mesure d'application : 0,093 à 0,100 s (limite 2 s) | TENU |
| e5 `u4_demo_plays_without_intervention`, 3 fois seul | 3 PASS : 28,282 s, 28,465 s, 28,397 s (limite 60 s murales) | TENU |
| e6 `u4_demo_plays_on_the_full_set` | PASS ; `u4e : 27.6 s murales, pause 1.35 s après l'impact, tir à l'image 129` | TENU |
| Cas `file_menu_open` de `u3g_cost` (plan § 2.10) | médiane 122,8 us, p99 196,1 us (limites 1 000 / 1 500 us) | TENU |
| Reprise (`u4_game_resume`, `u4_game_resume_more`, `u4_game_refusals`) | j1 à j11 verts, j12 vert en release | TENU (réserve j10, § 10) |
| Import 100 ans / démo P8f (indicatif) | 19,7 s / 0,28 s ; export 2 à 9 ms | indicatif |
| Constantes du directeur | aucune modification | voulu |

### CA-72 : première campagne rouge sur sa comptabilité, corrigée

La première exécution (`FAIL [600.658s]`, « 9 minutes complètes enregistrées au lieu de 10 ») venait de la fermeture de la
dernière minute, liée à la fin d'une entrée et non à l'horloge de fin. Correctif `seal_minutes` (`u4_fuzz/campaign.rs`), test
`f0_the_last_minute_is_closed_by_the_end_clock_not_by_a_late_entry`, puis nouvelle campagne verte (ligne ci-dessus).
Sorties : `fuzz-host-load.{md,csv}`.

## Commandes (depuis la racine, `--locked`, `CARGO_BUILD_JOBS=4`)

```
cargo run --release --locked -p pandora-sim-cli -- game demo --set full --out data/saves/demo-meteor-moon.pandora-save
PANDORA_FUZZ_OUT_DIR=<ici> PANDORA_FUZZ_SEED=3 PANDORA_FUZZ_SECONDS=600 cargo nextest run -p pandora-world --release --locked \
  --run-ignored ignored-only -E 'test(u4_host_load_fuzz_ten_minutes)' --no-capture
cargo nextest run -p pandora-app --release --locked -E 'test(u4_demo_plays_without_intervention)'      # x3, seul
cargo nextest run -p pandora-app --release --locked --run-ignored ignored-only -E 'test(u4_demo_plays_on_the_full_set)' --no-capture
cargo nextest run -p pandora-world --release --locked -E 'binary(u4_game_resume) | binary(u4_game_refusals)'
cargo nextest run -p pandora-ui --release --locked --run-ignored ignored-only -E 'test(u3g_cost)' --no-capture   # ui-cost.{csv,md}
```

Mesures d'application (tests temporaires retirés, sources dans `sources/*.rs.txt`) : voir `game-size-and-load.md` et
`import-times.md`. Les sorties de `u3g_cost` écrivent dans `measurements/u3/` ; elles ont été copiées ici (`ui-cost.{csv,md}`)
et `measurements/u3/` a été restauré à l'état versionné.

## Fichiers

`fuzz-host-load.{md,csv}`, `game-size-and-load.md`, `import-times.md`, `ui-cost.{csv,md}`, `sources/game_size_load.rs.txt`,
`sources/import_times.rs.txt`. `shots/` et `dlg.ps1` datent d'U4c.

## Contrôle à l'écran (§ 6.3) : à remplir avec l'owner

2026-11-18, owner, PC fixe (machine de référence), build release de `2b7d5e6`, client 1920 x 1080 (`PANDORA_MEASURE_SIZE`). Point 2 à revoir sur le build de `4707a57`.

| # | Point | Résultat | Capture / note |
|---|---|---|---|
| 1 | Enregistrer : boîte au premier plan, `user/saves/`, nom proposé, `essai.pandora-save`, écrasement (E8), rendu qui continue, fenêtre principale sans clic | OK (owner) | |
| 2 | Masse de la Terre modifiée, tir sur la Lune, enregistrement avant l'impact, saut confirmé, chargement : date, badge « modifié », cadrage, aucun rejeu ; impact ensuite ; badge « historique » sans « Annuler » ; tir annulable | OK (owner, revu le 2026-11-18 sur `4707a57`) : chargement conforme ; Terre sans texture après baisse de masse (atmosphère à rayon fixe) au premier passage, corrigé en `4707a57`, texture conservée au second | |
| 3 | Idem avec « Exporter le scénario… » puis « Importer un scénario… » : barre de rejeu, événements annulables | OK (owner) | |
| 4 | Enregistrer dans `data/` : refus traduit, aucun fichier | OK (owner) | |
| 5 | Partie tronquée, partie de 33 Mo, scénario de version 99 : notice traduite, détail, rien ne bouge | OK (owner) | |
| 6 | Événement non enregistré : « Charger une partie… » demande confirmation ; « Annuler » ne fait rien | OK (owner) | |
| 7 | Démo en FR puis en EN ; interruption à la barre d'espace à l'étape 2 : le directeur s'arrête | OK (owner) | |
| 8 | Rapport et bandeau pendant la démo : recouvrements éventuels (ligne SUIVIS « U3 écran ») | OK (owner), aucun recouvrement signalé | |

## Grille CA-46 (§ 6.1, volet D) : à remplir avec l'owner

Volet T : e5 (3 PASS) et e6 (PASS), sorties ci-dessus. Volet D : préparation (partie de démo à jour, build release, client
1920 x 1080 via `PANDORA_MEASURE_SIZE`, interface en français, Game Bar à 60 i/s, qualité élevée, audio coupé) : fait par l'owner le 2026-11-18 sur le PC fixe, build release de `4707a57`,
partie de démo régénérée sur ce commit, client 1920 x 1080, interface en français. Capture par Radeon ReLive (pilote AMD)
au lieu de Game Bar, sans installation : écart sans effet sur la preuve.

| # | Point | Horodatage | Constat |
|---|---|---|---|
| 1 | Progression, puis le monde à `DEMO_DATE` | dans la vidéo | OK (owner) |
| 2 | Vol vers la Lune | dans la vidéo | OK (owner) |
| 3 | Tir en direct, notice d'application, panneau « créé » | dans la vidéo | OK (owner) |
| 4 | Ralentissement et météore visible | dans la vidéo | OK (owner) |
| 5 | Pause à l'impact | dans la vidéo | OK (owner) |
| 6 | Rapport : énergie, TNT, cratère, régime, mentions « estimé, non simulé » | dans la vidéo | OK (owner) |
| 7 | Lune « modifiée (événement n) » | dans la vidéo | OK (owner) |
| 8 | Aucune notice d'avertissement de données ni d'autre build | dans la vidéo | OK (owner) |

Remarque de l'owner : aucun libellé d'étape vu pendant la démo. C'est conforme au plan, qui n'en prévoit pas (§ 2.5, § 6.1) ;
les clés `ui-demo-*` existent mais ne sont pas affichées (ligne SUIVIS).

Archive : `ca46-demo-meteor-moon-4707a57.mp4` (hors git, `.gitignore` : `measurements/**/*.mp4`).
- SHA-256 : `1dff980005875900b0a70fa0a6c853a7301576193c8d9cd011b7771dcb1ac98a`
- Durée 64,3 s ; 1920 x 1080 ; 60 i/s (3 856 images) ; 18 577 452 octets ; commit `4707a57`.
- Release : https://github.com/hugo-bdnl/Pandora/releases/tag/e1.1-u4 (fusion `0388a3a`). Validation de l'owner : D87 (2026-11-18).

## § 10 du plan : écarts à la livraison

Reportés dans `docs/architecture/plan-u4.md` § 10.
