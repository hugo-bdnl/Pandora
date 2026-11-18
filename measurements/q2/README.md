# Lot Q2 : recette E1.1 hors performance, sur clone propre

- Date : 2026-11-18. Machine : `DESKTOP-RCVTEH3`, AMD Ryzen 5 5500 (6 c / 12 t), 15,9 Go, Windows 11 Pro 10.0.26300, poste de
  dev **non mis au repos** (Discord, SteelSeries, OneDrive actifs ; 7,5 Go libres au départ). `CARGO_BUILD_JOBS=4`.
- Clone : `D:\Projects\Pandora-q2` (`git clone D:/Projects/Pandora`, puis `git checkout eaa12e0`, tête détachée).
  Commit : `eaa12e0b4d50f313eab333344d385f887215d58e`. Rien d'ignoré par git n'a été copié.
- Toolchain : `rustc 1.99.0 (b940084d7 2026-09-28)` ; `cargo-nextest 0.9.148` ; `cargo-llvm-cov 0.9.1` ; Python 3.12 (numpy 2.4.4, Pillow 12.2.0 déjà présents).
- Aucun outil installé, aucun réglage système modifié, aucun fichier suivi du dépôt modifié (`git status` du clone : seul `measurements/q2/` non suivi).
- Les évaluations « preuve existante » citent le fichier ; seuls les éléments notés « rejoué » ont été exécutés sur le clone.

## Durées sur clone propre (CA-01)

| Étape | Durée | Journal |
|---|---|---|
| Premier build à froid, `cargo build --workspace --all-targets --locked` (profil dev) | 7 min 58 s | `build-first.log` |
| `cargo nextest run --workspace --locked` (1re exécution, recompile ~218 unités puis arrêt au 1er échec) | 9 min 18 s (compilation incluse) | `nextest-full.log` |
| `cargo nextest run --workspace --locked --no-fail-fast` (à chaud) | **3 min 38 s** (tests : 214,4 s) ; 1877 lancés, 1874 PASS, **3 FAIL**, 49 ignorés | `nextest-full-nofailfast.log` |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 48,9 s, 0 avertissement | `clippy1.log` |
| clippy crates déterministes avec `-F clippy::disallowed_methods` | 16,1 s, 0 avertissement | `clippy2.log` |
| `cargo fmt --check` | code 0, sortie vide | `fmt.log` |

Remarque : après `cargo build --all-targets`, `cargo nextest run` a recompilé 218 unités (compilation comptée dans les 9 min 18 s) ;
la spec ne dit pas si les 5 min incluent la compilation (voir Écarts, E7).

## Tableau des critères d'acceptation

Méthodes : T test, M mesure, R revue, D démonstration owner. « Rejoué » = exécuté sur le clone dans ce lot (nextest global, sauf mention).
Les tests sont cités au niveau du binaire de test (`crate::binaire`) ; tous sont passés dans le run à chaud, sauf les 3 échecs listés.

| CA | Critère (court) | Méthode | Verdict | Preuve |
|---|---|---|---|---|
| CA-01 | Commande unique de test, code 0, ≤ 5 min ; clippy et fmt sans avertissement | T | **PASS** (après correctifs E1, E2) | Clone propre `eaa12e0` : 3 échecs (E1, E2), corrigés par l'orchestrateur le 2026-11-18 (`r2_rings` ignoré sans KTX2 comme `b7`/`ca60`, sauf `PANDORA_REQUIRE_TEXTURES` ; course de e5 corrigée par ui-dev) ; barrière ensuite verte (commit de clôture Q2). Durée à chaud 3 min 38 s ; à froid 9 min 18 s (E7). clippy x2, fmt : 0 avertissement |
| CA-02 | Couverture de lignes ≥ 80 % (sim, événements, coords, procgen) | M | **PASS** | Rejoué (D88) : sim 91,56 %, events 87,93 %, coords 96,95 %, procgen 100 % ; `cargo llvm-cov nextest` ; `coverage-summary.txt`, `coverage.json`. Réserve : `events/src/registry.rs` 42 %, `sim/src/testmass/propagator_sample.rs` 60,6 % |
| CA-03 | `forbid`/`deny(unsafe_code)` par crate, `unsafe` confiné, 0 plantage/panique | T, R | **PASS** (volet Q2) | Rejoué : recherche sur tous les `.rs` : `forbid` dans 15 crates, `deny` dans `render` et `win-dialog` ; `unsafe` réel seulement dans `render/src/hal_trap.rs` et `win-dialog/src/lib.rs` (autres occurrences : commentaires et chaînes de `static_rules.rs`) ; tests `pandora-lab::static_rules` (`every_crate_root_forbids_or_denies_unsafe_code`, `unsafe_is_confined_to_the_hal_trap_and_the_ffi_wrapper`) PASS. Aucune panique du produit : exécution de l'application 60 s (`ca75-stderr.log` vide), seules paniques = assertions des 3 tests en échec. Volet Q3 non évalué |
| CA-04 | `cargo deny`, pas de copyleft, 100 % des assets/données dans LICENSES.md | T | **PASS** | Rejoué : `deny.log` (`bans ok, licenses ok, sources ok`) ; `pandora-lab::enf14_licences::enf14_every_asset_and_data_file_is_licensed` PASS. Limite : le contrôle ne voit que les fichiers présents (KTX2 et jeu complet absents du clone) |
| CA-05 | Règles D1 à D7, garde FMA, FTZ/DAZ | T, R | **PASS** | Rejoué : `pandora-lab::static_rules` (d1_d2, d3, d4_d5), `pandora-lab::fma_discriminating`, `pandora-sim::fma_guard` PASS ; clippy `-F clippy::disallowed_methods` (`clippy2.log`) |
| CA-06 | Tableau de reprise du prototype | R | **PASS** (D90) | Aucun tableau de reprise dans le dépôt (le catalogue `docs/architecture/catalogue-reutilisation.md` est le catalogue de briques d'octobre, pas ce tableau). Tableau reconstruit par QA plus bas : destination et tests portés vérifiés, colonne revue non justifiable fichier par fichier (E5) ; owner D90 : tableau reconstruit accepté, revue = passe `reviewer` de chaque lot |
| CA-07 | Relevé agents : 100 % des lots | R | **Écart accepté** (D89) | `measurements/agent-metrics-e1.1.csv` : 1 seule ligne (P1) pour ~26 lots (E4) ; owner D89 : écart accepté pour E1.1, relevé automatique à partir d'E1.2 |
| CA-10 | `path` : passe planètes ≤ 0,05 ms par décade 10⁸ à 10²⁶ m | M | **PASS** (preuve existante) | `measurements/t-e1/official/summary.md` § CA-10 : 19 décades évaluées passent, pire 1e8 = 0,0368 ms ; 10⁷ m (0,0556 ms) consigné, hors seuil depuis D45. Le résumé conclut encore « FAIL » (texte antérieur à D45, E10). Non rejoué (machine non au repos) |
| CA-11 | CPU actif du rendu : médiane ≤ 1,0 ms, p99 ≤ 2,0 ms, ≥ 90 % attribué | M | **PASS** (preuve existante) | `t-e1/official/summary.md` § CA-11 : médiane 0,153 à 0,156 ms, p99 0,226 à 0,262 ms, 97,1 % attribué, B = 0,156 ms |
| CA-12 | Build incrémental ≤ 15 s | M | **PASS** (preuve existante) | `measurements/t-e2/official/summary.md` (médiane ~3 s, marge x5) |
| CA-13 | Arrêt E3 : rapport, 0 arrêt sur ≥ 50 | T, M | **PASS** (preuve existante) | `measurements/t-e3/rapport-ca13.md` : 50 exécutions, 0 arrêt, journaux `t-e3/runs/` ; test `pandora-lab::static_rules::t_e3_gpu_waits_are_bounded` PASS |
| CA-14 | `run.json` mode de présentation ; `drawcalls` immediate > 1,1 x écran | T, M | **PASS** (preuve existante) | `measurements/t-e4/summary.md` (FAIL initial, cause documentée), puis commit `3290329` (T-E4b) : 197,5 à 202,9 fps contre seuil 181,5 ; `measurements/t-e4b/` |
| CA-20 | Porte physique TOL-10 à 19, Horizons + 1 an | T | **PASS** | Rejoué : `pandora-sim::{conservation, horizons, kepler, mercury_precession, ts_reference, fma_guard}` PASS |
| CA-21 | ENF-06 : Horizons + 1, + 10, + 100 ans | M, T | **PASS** (D70) | `measurements/q4/README.md` § CA-21 : toutes les cellules exigées sous le seuil (rapport ≤ 0,39). D70 : une cellule n'est exigée que si T0 + horizon ≤ 2076-12-31 ; les cellules au-delà ne le sont pas |
| CA-22 | ENF-07 : (a) TOL-10 à 13, (b) TOL-14, CI TOL-15 | M, T | **PASS** (preuve existante) | `measurements/q4/README.md` (pire 8,1e-16 contre 1e-12 ; 2,49e-9 contre 1e-8 ; 6,5e-16 contre 1e-13) ; `conservation` PASS rejoué |
| CA-23 | ENF-08 : D7 identique 1/2/3/6 fils, accélération ≥ 3, scène 10 ans avec chaque événement | T, M | **PASS** (preuve existante) | `measurements/ca23/summary.md` (3,71, hachages identiques) ; `measurements/p6/ca23-p6-summary.md` (5 processus, un hachage). Versions non ignorées rejouées : `pandora-sim::p6b_state`, `pandora-sim-cli::p6f_events_cli`, `pandora-world::p6f_determinism`. Les versions « jeu complet » (ignorées) non rejouées : jeu complet absent du clone (E3) |
| CA-24 | ENF-15 : comparaison REBOUND relue par astrophysicist | R | **PASS** | Relu par astrophysicist le 2026-11-13 (`docs/physics/validation.md` § « Relecture du lot Q4 »), revérifié le 2026-11-18 : `measurements/q4/revue-astrophysicist.md`, conforme, 0 bloquant, 6 mineurs |
| CA-25 | EF-01 (TOL-31, sources, refus hors plage), EF-02, chargement par année | T, R | **PASS** | Rejoué : `pandora-data::ca25` (14 tests) PASS |
| CA-26 | EF-03 ; TOL-35, 35b, 37 ; B ≡ C ; indépendance de k, warp, anneau | T | **PASS** | Rejoué : `pandora-sim::{p3_testmass_kepler, p3_testmass_scheme}`, `pandora-world::{p3_nbody_region, p4b_testmass_world, p4b_tol39_bound}` PASS (échantillon). Versions « jeu complet » (ignorées, `p4b_closure_full`, `p4b_testmass_accuracy`) non rejouées ; preuves `measurements/p4b/` |
| CA-28 | ENF-10 : un second intégrateur se branche sans modifier le reste | T, R | **PASS** | Rejoué : `pandora-sim::second_integrator` PASS |
| CA-29 | ENF-11 UTC→TDB ≤ TOL-30 ; unités dans les noms ; ENF-12 source non vide | T, R | **PASS** | Rejoué : `pandora-world::p4_time` (5 tests CA-29), `pandora-world::p7_ca53_provenance` |
| CA-30 | EF-05 à EF-08, snapshots dans ENF-04 | T, M | **PASS** | Rejoué : `pandora-ui::ca30_time`, `pandora-world::p4_time`, `p5d_restore`. Budget mémoire des snapshots : `measurements/p4b/jump-full-memory*.txt` (preuve existante, jeu complet) |
| CA-40 | ENF-09, EF-14, EF-15 | T, R | **PASS** | Rejoué : `pandora-ui::ca40_journal` (7), `pandora-world::p5a_event_journal`, `p5a_boundaries` |
| CA-41 | EF-16 à EF-19 (TOL-27, 28) | T, R | **PASS** | Rejoué : `pandora-ui::u3c_forms`, `pandora-world::{p5b_physics, p5b_world, p5c_world}` |
| CA-42 | EF-20 supprimer | T | **PASS** | Rejoué : `pandora-world::{p5a_event_journal, p5d_restore}`, `pandora-app::u3_host_events` (annulation d'un corps créé) |
| CA-43 | EF-21 à EF-23 (TOL-24, 29) | T | **PASS** | Rejoué : `pandora-world::{p6d_spawn_world, p6d_spawn_aim}`, `pandora-sim::p6d_aim` |
| CA-44 | EF-24 à EF-29b (TOL-21 à 26, 32 à 34) | T, R | **PASS** | Rejoué : `pandora-ui::ca44_report` (8), `pandora-app::u3f_report_render`, `pandora-world::{p6c_impacts, p6e_roche}`, `pandora-sim::{p6e_tidal, p6b_contacts}` |
| CA-45 | Latence d'un événement immédiat à 1 an/s ≤ 0,5 s | M | **PASS** (preuve existante) | `measurements/p6/ca45-summary.md` (0,103 s masse-test, 0,137 s massif) ; depuis l'UI `measurements/u3/README.md` (0,328 s / 0,297 s). Tests ignorés, non rejoués |
| CA-46 | EF-30 démo sans intervention, vidéo, validée par l'owner | D, T | **PASS** (T et D) | T : e5 vert sur clone propre après correctif de la course (3 passages, 27 s ; E2) ; D : vidéo validée par l'owner (D87, `measurements/u4/README.md`) |
| CA-50 | ENF-21 : cellules à 0, 10²¹, 10²⁶ m ; position galactique sourcée | T, M | **PASS** | Rejoué : `pandora-world::p7_ca50_multiscale` (3), `pandora-coords` (2) |
| CA-51 | ENF-22 niveaux de fidélité | T | **PASS** | Rejoué : `pandora-world::p7_ca51_fidelity` (14), `p5d_fidelity` |
| CA-52 | ENF-23 : 10⁴ objets, 3 ordres, hachage identique | T | **PASS** | Rejoué : `pandora-world::p7_ca52_procgen` (4), `pandora-procgen::reference_values`, `pandora-sim-cli::procgen_cli` |
| CA-53 | ENF-24, EF-44 : badges, FR/EN | T, R | **PASS** | Rejoué : `pandora-ui::ca53_badges` (9), `pandora-world::p7_ca53_provenance` (6) |
| CA-54 | ENF-25 : catégorie factice, 0 ligne de noyau modifiée | T, R | **PASS** | Rejoué : `pandora-world::{p7_ca54_extensible, p8f_ca54_scenario}` ; diff : `measurements/p8/ca54-diff.txt` |
| CA-60 | EF-13 : 6 captures de référence, validées owner, test de différence d'image | D, T | **PASS** | D : D51 (captures 1 à 6), D80 (captures 4 à 6 remplacées) ; T rejoué : `pandora-render::{ca60_image_diff, ca60_framing}` PASS (GPU local) |
| CA-61 | Textures ≥ 4 096 px (exceptions listées), compression sous le seuil B4 | T, R | **PASS** (D92) | Exceptions listées dans `assets/LICENSES.md` (Uranus, Neptune, Pallas) ; banc B4 non mesuré (`docs/SUIVIS.md` « CA-61 ouvert », `tools/textures/README.md`) ; KTX2 non régénérables ici (E3) ; banc B4 mesuré le 2026-11-18 (`measurements/ca61-b4/`), seuil D92 tenu par les 15 textures ; contrôle à l'œil en D1 |
| CA-62 | Soleil : disque ≥ 2 px, flux Soleil/Sirius ± 10 %, plus lumineux, pas de gain par classe | T, R | **PASS** | Rejoué : `pandora-render::ca62_photometry` (7) PASS ; (d) revue : `crates/render/src/photometry.rs`, `measurements/r3/README.md` |
| CA-63 | EF-43 : Gaia DR3, 20 étoiles ≤ 1 px | T, R | **PASS** | Rejoué : `pandora-render::ca63_star_directions`, `pandora-data::stars_catalogue` ; `measurements/r3/README.md` § CA-63 (0,021 px) |
| CA-64 | Ni `procgen` ni galaxie factice dans le rendu | T, R | **PASS** | Rejoué : `pandora-app::ca64_no_fake_galaxy` (2) ; capture `measurements/r3/captures/6_solar_system_1e5au.png` |
| CA-65 | EF-11 marqueurs cliquables, EF-12 bascule d'échelle | T | **PASS** | Rejoué : `pandora-navigation::ca73_pick::ca65_click_on_a_marker_selects_the_body` ; tests de bascule : `pandora-world::p4b_product_path_golden`, `pandora-ui` (réserves SUIVIS : marqueur occulté cliquable) |
| CA-66 | EF-34b ; boîte native avant le renderer | T | **PASS** | Rejoué : `pandora-app::shell::tests::ca66_no_compatible_adapter_shows_the_dialog_and_exits_cleanly`, `missing_data_shows_the_dialog_before_probing_the_adapter`, `pandora-win-dialog` |
| CA-67 | `jitter` ≤ 0,5 px avec contrôle négatif ; `zfight` 0 pixel bleu ; 0 erreur de validation | T, M | **PASS** | Rejoué : `pandora-lab scenarios::jitter::tests::negative_control_*`, `the_centroid_does_not_jitter_at_1e26_m`, `scenarios::zfight::tests::no_blue_pixel_at_the_origin_nor_at_1e26_m` ; mesures `measurements/r0/{jitter,zfight}/` |
| CA-70 | EF-09, EF-09b, altitude min D39 | T, M | **PASS** | Rejoué : `pandora-navigation::{ca70_free, ca70_tracking}` ; `measurements/u1/README.md` |
| CA-71 | EF-10b ; « Saturne » puis « Saturn » validé owner | T, D | **D1** | T rejoué : `pandora-navigation::{ca71_flight, ca71_avoidance, ca71_search_then_fly}`, `pandora-ui::ca71_search` PASS. Démonstration owner : à D1 |
| CA-72 | EF-31, EF-32 ; fuzz ≥ 10 min (scénario et partie) | T | **PASS** (preuve existante) | Fuzz scénario : `measurements/p8/fuzz-import-{test,release}.md` (600 s, 0 panique) ; partie : `measurements/u4/README.md` (600,5 s, 26 275 entrées, 0 violation, attente max 0,273 ms). Tests de format rejoués : `pandora-scenario::*`, `pandora-world::{p8b_refusals, u4_game_refusals}`. Fuzz de 10 min non rejoués (ignorés) |
| CA-76 | EF-31b (1) à (6) | T, M | **PASS** | Rejoué : `pandora-world::{u4_game_resume, u4_game_resume_more, u4_game_refusals, u4_game_refusals_more, u4_game_save_halted, u4_replay_budget}`, `pandora-scenario::u4_save_*` PASS ; taille 7,94 Mo, chargement 0,083 à 0,100 s : `measurements/u4/README.md` (preuve existante) |
| CA-73 | EF-10, EF-33 | T | **PASS** | Rejoué : `pandora-navigation::ca73_pick` (8), `pandora-ui::ca73_inspector` (9), `pandora-i18n::ef33_catalog` |
| CA-74 | EF-34 crédits = LICENSES.md, ≤ 2 clics | T | **PASS** | Rejoué : `pandora-ui::ca74_credits` (3) |
| CA-75 | ENF-13 : réseau coupé, 0 connexion sortante sur 60 s | T | **PASS** (trafic) ; **D1** (réseau coupé) | Rejoué : `ca75-connections.csv` (97 relevés `Get-NetTCPConnection` et `Get-NetUDPEndpoint` sur 60 s, 0 connexion, 0 point UDP ; PID 3408 ; `PANDORA_FIRST_FRAME` puis `PANDORA_DONE`) ; aucun `std::net`, client HTTP ou socket dans `crates/` ni dans `cargo tree -p pandora-app`. Volet réseau coupé : D, owner (D1). Application lancée sans KTX2 ni jeu complet (E3) |
| CA-80 | ENF-01, 05, 20 simultanés, scène de référence | M | **Q3** | |
| CA-81 | ENF-03 démarrage ≤ 5 s | M | **Q3** | |
| CA-82 | ENF-04 pics VRAM / RAM ≤ 4 Go | M | **Q3** | |
| CA-83 | ENF-26 scène de charge, consigné | M | **Q3** | |
| CA-84 | CPU de rendu ≤ 2,0 ms sur la scène de référence | M | **Q3** | |
| CA-85 | `path` contenu complet, ≤ 0,05 ms par décade ≥ 10⁸ m | M | **Q3** | |
| CA-86 | ENF-18 : suite verte et démo EF-30 depuis la forme distribuée (dossier portable) | T, D | **PASS** (volet T) ; **D1** (démo) | `make_portable.py` s'arrête à l'étape 2b : `erreur: jeu complet de masses-tests absent : …\data\testmasses\full\index.json` (`make-portable.log`, idem avec `--allow-missing-data`) ; génération documentée = ~31 000 requêtes Horizons, ≈ 14 h (`tools/data/README.md`), non lancée (E3). Tests du harnais `python -m unittest discover -s tools -t tools` : 246 tests OK (1 ignoré), `tools-unittest.log` ; volet T fait le 2026-11-18 sur l'arbre complet (machine de référence) : `make_portable.py --version 0.0.0` code 0 (contrôle des licences aligné sur la convention W1), 243 fichiers, 947 Mo, zip 470 Mo, `pandora.exe` SHA-256 `8be4cb5f…abea` ; lancé depuis le dossier : première image, 25 s en marche, fermeture propre (`PANDORA_DONE`, stderr vide) ; barrière 1877/1877 sur la même machine |
Décompte (après correctifs et décisions du 2026-11-18) : PASS 48 (dont CA-86 volet T), Écart accepté 1 (CA-07, D89), D1 1 (CA-71), Q3 6 (CA-80 à CA-85). Total 56. Parties D restant pour D1 : CA-71, CA-75 (réseau coupé), CA-86 (démo).

## Écarts

- **E1 (CA-01, FAIL)** : `pandora-render::r2_rings::the_rendered_rings_with_the_delivered_strip_reproduce_salo_french_2010_table_5_tol_46` et `the_ring_normalisation_constants_are_the_means_of_the_delivered_strip` échouent : `assets/textures/saturn_rings.ktx2 absent` (panique explicite, pas d'`#[ignore]`). Les KTX2 sont gitignorés (D49) et générés par `tools/textures/build_textures.py`. Reproduction : clone propre, `cargo nextest run -p pandora-render --locked -E 'binary(r2_rings)'`. Procédure documentée : `download` (réseau, ~770 Mo, Pluto 310 Mo, Vesta 357 Mo) puis `build`. `download` impossible ici (délai de connexion dépassé, `WinError 10060`, `textures-download.log`). `build` hors ligne a produit 8 KTX2 de « solution d'attente » (WebP, `textures-build.log`) mais Terre, Lune, Pluton, Cérès, Vesta restent absentes ; avec cette bande de substitution les 2 tests échouent autrement (TOL-46 C 7,3 %, `rings-after-stopgap.log`) : la bande livrée est une source Solar System Scope à télécharger à la main (anti-robot). Les KTX2 de substitution ont ensuite été supprimés. Écart de fond : la barrière de l'orchestrateur (1877/1877, STATUS) suppose un poste ayant ces fichiers ; un clone ne peut pas être vert avec la seule commande unique de CA-01.
- **E2 (CA-01 et CA-46, FAIL)** : `pandora-app::u4_demo::u4_demo_plays_without_intervention` échoue à 60 s (« démonstration trop longue (image 3489, []) » : aucune commande émise par le directeur). Reproduit 4 fois : nextest global (2), seul en dev (60,07 s), seul en `--release` (60,06 s, `u4-demo-release.log`). `measurements/u4/README.md` annonçait 3 PASS en 28 s sur `dfd325f` (release, poste de l'owner). Cause non établie : le test ne journalise pas les notices reçues avant l'échec. Hypothèse à vérifier en premier par l'orchestrateur : dépendance à un fichier ignoré par git du poste principal (jeu complet `data/testmasses/full/`, KTX2, `data/saves/`) ; à départager en lançant le même test sur le poste principal puis en retirant ces fichiers.
- **E3 (CA-61, CA-86, CA-23/26 volets « jeu complet »)** : fichiers générés absents d'un clone : `data/testmasses/full/` (~31 000 requêtes Horizons, ≈ 14 h), `assets/textures/*.ktx2` (réseau + téléchargements manuels), `data/saves/demo-meteor-moon.pandora-save` (dépend du jeu complet). Aucun n'a pu être régénéré dans ce lot (réseau sortant bloqué, 14 h hors budget). `make_portable.py` échoue donc dès l'étape 2b : la forme distribuée (D37) ne peut pas être construite depuis un clone, et ENF-18 reste à vérifier sur le poste principal.
- **E4 (CA-07, FAIL)** : `measurements/agent-metrics-e1.1.csv` ne contient que la ligne P1.
- **E5 (CA-06, FAIL)** : pas de tableau de reprise dans le dépôt. Le fichier `docs/architecture/catalogue-reutilisation.md` n'est pas ce tableau. Reconstruction ci-dessous ; la revue fichier par fichier n'est pas retraçable (historique de lot écrasé dans le commit `e8b2db6` ; l'historique fin n'existe que sur `origin/feat/e1.1-systeme-solaire`). Écart de nom : `render/stars/{flux,sprites}.rs` et `render/atmosphere/{composite,lut_pass,luts,params,shaders}.rs` du prototype n'ont pas de fichier homonyme (fusionnés dans `photometry.rs`, `points/mod.rs`, `atmosphere/mod.rs`, probable, non vérifié).
- **E6 (CA-21, CA-24)** : cellules + 100 ans à T0 = 2026 et 2076 et + 10 ans à 2076 non mesurées (plage des éphémérides) ; relecture astrophysicist de CA-24 absente.
- **E7 (CA-01, défaut de spec)** : la durée « ≤ 5 min » ne dit pas si la compilation à froid est comprise ; mesuré : 3 min 38 s à chaud, 9 min 18 s avec recompilation après un premier build `--all-targets` (nextest recompile ~218 unités).
- **E8 (CA-02, réserve)** : `events/src/registry.rs` 42 % ; `sim/src/testmass/propagator_{sample,props,snapshot}.rs` 61 à 66 % (sous 80 % individuellement ; critère évalué par crate).
- **E9 (CA-61)** : banc B4 (seuil perceptuel de D34) toujours non mesuré (`docs/SUIVIS.md`, déjà connu).
- **E10 (CA-10)** : `measurements/t-e1/official/summary.md` conclut « FAIL » à 10⁷ m ; depuis D45 cette décade est consignée sans seuil : le résumé n'a pas été mis à jour. Mesures non rejouées (machine non au repos).

Dette connue de `docs/SUIVIS.md` non re-déclarée comme nouvelle : bruit de la barrière sous charge, marqueurs occultés cliquables (CA-65), etc.

## Tableau CA-06 (reconstruit par QA, commit `eaa12e0`)

Sources : arbre `proto/rs` de la balise `proto-departage-final` ; destinations : `crates/` (existence vérifiée). « Tests portés » : fichier de test homonyme présent dans le crate de destination. Revue : lot (P1, R0 à R3, Q0) et revue `reviewer` consignée dans STATUS / messages de lot, **non retraçable par fichier** (E5).

| Source (`proto/rs/crates/…`) | Devenir (spec § 4) | Destination | Tests portés |
|---|---|---|---|
| `sim/src/{ias15, ias15_core, coefficients, compensated_sum, forces, constants, det_math, fp_env, state_hash, step_polynomial, runner}.rs` | Porté (P1) | `crates/sim/src/` (mêmes noms) | `sim/tests/{conservation, fma_guard, horizons, kepler, mercury_precession, parallel_kernel, runner, ts_reference}.rs` présents ; `common/mod.rs` conservé |
| `sim/src/scene.rs` | non listé au § 4 | pas de fichier homonyme dans `crates/sim/src` (`crates/sim-cli/src/scene_file.rs`, probable) | — |
| `procgen/src/{generator, hash, order}.rs` | Porté (P1) | `crates/procgen/src/` | `procgen/tests/reference_values.rs` |
| `sim-cli/src/{args, main, procgen_cmd, run_cmd}.rs`, `build.rs` | Porté (P1, P7) | `crates/sim-cli/src/` | `sim-cli/tests/{procgen_cli, run_cli}.rs` |
| `coords/src/universe_pos.rs`, `lib.rs` | Porté (R0) | `crates/coords/src/` | tests dans le crate (2 tests CA-50) |
| `render/src/{depth, timestamps, validation, device, pass, blit}.rs` | Porté (R0) | `crates/render/src/` (mêmes noms) | `render/tests/{gpu_headless, hal_trap_ca29, shaders_valid, timestamps_alignment}.rs` |
| `render/src/frame_graph.rs` | Porté puis revu (R0, T-E1) | `crates/render/src/frame_graph.rs` | `gpu_headless.rs` |
| `render/src/hal_trap.rs` | Porté tel quel (R0) | `crates/render/src/hal_trap.rs` | `hal_trap_ca29.rs` |
| `render/src/planet/*` | Réécrit (T-E1, R1) | `crates/render/src/planet/` (footprint, library, texture, view…) | `planet/{gpu_tests, guard_tests, r1_gpu_tests}.rs` |
| `render/src/atmosphere/*` | Porté puis validé B6 (R2) | `crates/render/src/atmosphere/{mod, reference}.rs` | `render/tests/b6_atmosphere.rs` (TOL-43) |
| `render/src/tonemap/mod.rs` | Réécrit (R2) | `crates/render/src/tonemap/mod.rs` | tests R2 |
| `render/src/stars/{color, flux, sprites}.rs`, `catalog.rs` | Porté / réécrit (R3) | `crates/render/src/stars/color.rs`, `photometry.rs`, `points/mod.rs`, `crates/data/src/stars.rs` | `ca62_photometry`, `ca63_star_directions` |
| `render/src/galaxy/mod.rs` | Abandonné (D35) | absent (voulu) ; `ca64_no_fake_galaxy` | — |
| `app/src/orientation.rs`, `metrics.rs` | Porté (R0) | `crates/app/src/` | tests du crate |
| `app/src/{main, ui, camera, body_source, sim_clock, cli, window}.rs` | Réécrit (R0, P4, U1, U2) | `crates/app/src/{main, cli, shell, driver…}`, `crates/ui`, `crates/coords/src/camera.rs`, `crates/navigation` | `ca70_*`, `ca73_*` |
| `app/src/scenario/{path, jitter, zfight, drawcalls, stars}.rs` | Porté à l'identique (R0) | `crates/lab/src/scenarios/` | tests unitaires des scénarios (`jitter`, `zfight`) |
| `app/src/scenario/shots.rs` | Remplacé (R2) | absent ; `render/tests/ca60_shots.rs` | `ca60_*` |
| Masses-tests, événements, impacts (TS) | Réécrits (P3, P5, P6) | `crates/sim/src/testmass/`, `crates/events`, `crates/world` | `ts_reference.rs`, tests P3/P5/P6 |
| `rust-toolchain.toml`, `clippy.toml`, `deny.toml`, `rustfmt.toml` | Repris (L0) | racine | `pandora-lab::{deny_check, static_rules}` |
| Harnais `proto/tools` | Porté (Q0) | `tools/harness/` | `python -m unittest discover -s tools -t tools` : 246 OK |

## Fichiers du dossier

`build-first.log`, `nextest-full.log`, `nextest-full-nofailfast.log`, `u4-demo-dev-rerun.log`, `u4-demo-release.log`, `rings-after-stopgap.log`, `clippy1.log`, `clippy2.log`, `fmt.log`, `deny.log`, `coverage-run.log`, `coverage-summary.txt`, `coverage.json`, `ca75-connections.csv`, `ca75-std{out,err}.log`, `textures-download.log`, `textures-build.log`, `make-portable{,-allow-missing}.log`, `tools-unittest.log`. Journaux nextest réduits : lignes PASS et compilation retirées.
