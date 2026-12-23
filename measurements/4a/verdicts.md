# Lot 4a : recette hors performance d'E1.2 (brouillon des verdicts, qa-engineer)

Date : 2026-12-17. Commit candidat : `66062a7` (branche `feat/e1.2-cadrage`). Spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (70 CA).
Machine : poste de dev de l'owner (Ryzen 5 5500, RX 6700, Windows 11 Pro), **non mis au repos** (poste de jeu de l'owner, aucun autre
build lancé par moi pendant les mesures). Toolchain : rustc 1.99.0, cargo-nextest 0.9.148, cargo-llvm-cov 0.9.1, Python 3.12.
Clone propre : `D:\Projects\Pandora-recette` (`git clone` local puis `checkout 66062a7`), **supprimé en fin de lot** (aucune jonction ni lien :
`dir /AL /S` vide avant suppression ; `data/testmasses/full/` (103 fichiers), `assets/textures/` (42), `data/saves/demo-meteor-moon.pandora-save`
et `.cache/textures/BUILD.json` COPIÉS ; le SPK `sb441-n16.bsp` lu en place par `PANDORA_SB441_N16`, sans copie).
Env : `CARGO_BUILD_JOBS=6 PANDORA_REQUIRE_TEXTURES=1 PANDORA_REQUIRE_DEMO=1`. Chemins relatifs à `D:\Projects\Pandora\measurements\4a\`.

Verdicts : PASS, FAIL, à 4b, à 4c, à 4d, à l'owner (ou à 4e / 4f quand le CA est porté par un lot ultérieur). « (T) » = volet test seul.

## 1. Durées de CA-160 (§ 4.1 de la spec)

| Mesure | Commande | Durée | Seuil | Verdict | Journal |
|---|---|---|---|---|---|
| (a) à chaud, compilation | `cargo nextest run --workspace --locked --no-run` (arbre déjà compilé) | 24,9 s | n/a | consigné | `ca160a-norun.log` |
| (a) à chaud, tests | `cargo nextest run --workspace --locked` : 2648 passés, 87 ignorés, code 0 | **23 min 14,7 s** (tests 1389 s) | ≤ 5 min | **FAIL** | `ca160a-warm-nextest.log` |
| (b) à froid, compilation | `--no-run`, `target/` absent, `cargo fetch --locked` fait avant | **11 min 12,1 s** | consigné | consigné | `ca160b-compile.log` |
| (b) à froid, tests | `--no-fail-fast` : 2648 passés, code 0 | **20 min 59,5 s** (tests 1253 s) | consigné | consigné | `ca161-nextest-nofailfast.log` |
| (b) à froid, total | compilation + tests | **32 min 11,6 s** | ≤ 15 min `[proposition PO]` | **FAIL** | idem |
| clippy 1 (`--workspace --all-targets -D warnings`) | code 0, 0 avertissement | 1 min 4,6 s | 0 | PASS | `clippy1.log` |
| clippy 2 (8 crates déterministes, `-F clippy::disallowed_methods`) | code 0 | 25,8 s | 0 | PASS | `clippy2.log` |
| `cargo fmt --check` | code 0 | 10,2 s | 0 | PASS | `fmt.log` |

Pour mémoire, E1.1 : 3 min 38 s à chaud, 9 min 18 s à froid, 1921 tests. Aucun test rejoué par nextest (0 `FLAKY`, 0 `TRY 2`) dans les deux exécutions.
Somme des durées de tests 5413 s pour 1253 s de mur ; 11 tests > 60 s (pire : `pandora-world::e12_1f_pending_cover the_two_contacts_are_deterministic_and_replay`
345 s en exécution à chaud, `e12_1f_massive_ellipsoid the_massive_impact_is_deterministic_and_replays` 228 s, `p6f_determinism ca23_p6_ten_years_with_every_event_type_rewind_and_cancel_is_bit_identical` 192 s).
Les 23 tests de `.config/nextest.toml` (`threads-required = "num-cpus"`) tournent seuls et allongent le mur. Poste non au repos : durées indicatives, mais l'écart avec les seuils (×4,6 à chaud, ×2,1 à froid) n'est pas de l'ordre du bruit.

## 2. Tableau des 70 CA

### 8.1 Entrée et socle (CA-90 à CA-99)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-90 | PASS (preuve lot 0d, non rejouée) | M, R | `measurements/b0/runs/official/b0-1-steps.md`, `b0-1-ablation.md` (commit `505303a`, 2026-11-25) ; avis astrophysicist dans `measurements/b0/README.md` |
| CA-91 | PASS (preuve lot 0d) | M | `b0/runs/official/b0-2-throughput.md` : 1,205 an/s à 1 fil, 3,180 à 6 fils. J2 / J4 non portés par le prototype : débit final = CA-150 (à 4c) |
| CA-92 | PASS (preuve lot 0d) | M | `b0/runs/official/b0-3-scheme.md` (TOL-66). Alerte TOL-63 d'Obéron (C7) : reprise par CA-103 (à 4b) |
| CA-93 | PASS | T | Rejoué : `pandora-sim::e12_1c_scene` (1, 2, 3, 6 fils ; 100 ans `#[ignore]` PASS, 150 s et 58 s), `pandora-world::e12_1d_ca105` ; B0 : `b0-4-det.md` (`ca161-nextest-nofailfast.log`, `ignored-group1.log`) |
| CA-94 | PASS (preuve lot 0d) | M, T | `b0/runs/official/b0-5-tmcost.md` (×1,078 / ×1,123 contre 1,2), `b0-5-tol53.md` (pire 5,08 m contre 40 m). Campagne de 30 min non rejouée |
| CA-95 | PASS ; débit **consigné** | M | `b0/runs/official/b0-6-dissolve.md` : saut 0,5 ulp, débit après dissolution 0,162 an/s |
| CA-96 | PASS (B0) ; remesure produit à 4c | M | `b0-7-read.md` : 0,261 ms boucle serrée (seuil 0,45) ; cadence hôte 0,552 ms = information (décision owner, README B0) ; 405 Mio contre 512. Le test `ca96_view_publish_median_with_26_bodies` est `#[ignore]` et non officiel (SUIVIS : « à remesurer PC au repos ») : non rejoué ici |
| CA-97 | PASS | R | `ca97-git-history.txt` : verdict D120 `f594c47` (11-25 19:59) ; seul code des lunes avant lui = lot 2a `aaba45e` (admis, D114) ; 0c `881bc23` à 21:53 ; lots 1 à 3 en décembre. D120 dans `docs/00-cadrage/decisions-owner.md` |
| CA-98 | **FAIL** (R) ; T PASS | T, R | T : 518 tests Python dont ceux de `tools/agent_metrics` (`tools-unittest.log`). R : `measurements/agent-metrics-e1.2.csv` contient **2 lignes** (`e1.2-cadrage`, `e1.2-0a`) pour 0a à 3h ≈ 28 lots. `python tools/agent_metrics/cli.py update --dry-run` (`ca98-dryrun.csv`, `.err`) ne produit que 6 lignes (branches de lot supprimées après fusion ; avertissement « lot e1.2-2c : aucun enregistrement sur feat/e1.2-2c »). À régénérer lot par lot par l'orchestrateur (`--lot --branch --from --to`) ; 4a à 4f ne peuvent avoir leur ligne qu'après leur clôture |
| CA-99 | PASS | R | `docs/physics/` : TOL-60 à TOL-79 présentes (`tolerances.md`), TOL-80 (`orientation-corps.md`) ; revue close `f70b3b6` / `0b9aa52` (2026-11-25) ; `STATUS` « CA-99 close ». Non relue en profondeur par 4a (R déjà faite par le lot) |

### 8.2 Physique des lunes (CA-100 à CA-109)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-100 | PASS | T, R | `pandora-data::{ca100_ca101 (9), ca25 (15), subsystems_real (3)}` ; données régénérables : tests `tools/data` verts (518 Python) |
| CA-101 | PASS | T | `pandora-data::ca100_ca101`, `pandora-world::d93_publish_state` (8) ; 3 T0 inclus par ces tests (non réexaminés) |
| CA-102 | à 4b (T +1 an PASS) | M, T | `pandora-world::e12_1d_ca102_104` (3 tests, +1 an) PASS ; bancs +1 / +10 / +100 ans : 4b |
| CA-103 | à 4b (T +1 an PASS) | M, T | idem (`ca_103_moons_planetocentric_at_one_year`) |
| CA-104 | à 4b | M, T | seul un substitut de position existe (`ca_104_position_proxy_of_the_eclipse_events`) ; algorithme de détection et instants : 4b |
| CA-105 | PASS | T | `e12_1c_scene` (7 + 2 `#[ignore]` 100 ans), `e12_1d_ca105` (3 + 1 `#[ignore]` 100 ans, 982 s), `e12_1d_ca105_events` (10 ans, 1 dissolution, 2 exécutions, 116 s) : tous PASS (`ignored-group1.log`) |
| CA-106 | PASS | T | `e12_1d_ca106` (4), `e12_1d_dissolve` (4), `e12_1d_tol68` (4), `e12_1e_member_events` (13), `e12_1f_remove` (7), `e12_3h_moons` (14) |
| CA-107 | PASS | T | Titan : 20 confirmés, 0 refusé, pire écart 0,853 s (TOL-24 10 s) ; Io : 20 confirmés, 0 refusé (**refus consignés : 0**), pire 0,316 s ; série d'un an `#[ignore]` PASS (`ca107-counts.log`, `ignored-group1.log`) |
| CA-108 | PASS | T, R | `e12_1f_ca108` (6) ; revue du diff : `git diff aea07f0..66062a7 -- crates/events` vide (`ca108-review.txt`) |
| CA-109 | PASS | T | `pandora-lab::b0_tol72` (15), `pandora-world::e12_1d_pb_threads` (1) et tests EF-03 de `world` |

### 8.3 Aplatissement, J2 et conservation (CA-110 à CA-115)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-110 | PASS | T | `pandora-sim::e12_1b_zonal` (10), `pandora-data::e12_1b_oblate` (4) |
| CA-111 | PASS | T | `pandora-world::e12_1b_world` (7), `pandora-sim::e12_3g_pole` (6) |
| CA-112 | PASS | T (GPU) | `pandora-render::e12_2b_saturn_shape` (3), `e12_2c_planet_shape` (6), sur la machine de référence |
| CA-113 | PASS | T | `e12_1f_ca113` (3), `e12_1f_ca113_members` (3), `e12_1f_massive_ellipsoid` (3), `e12_1h_planets_ellipsoid` (11), `sim::e12_1f_member_contact` (6) |
| CA-114 | à 4b (volet (a) T PASS) ; (c) présentation à 4e | T, M, R | (a) `sim::e12_1b_testmass` (6), `e12_1b_zonal` PASS. (b) TOL-38 à TOL-40b, TOL-48 avec J2 actif : non rejoués (`PANDORA_J2_EARTH=1` n'est pas posé par la commande standard) : 4b. (c) `ca114c_near_earth_objects_with_and_without_the_earth_j2` (`#[ignore]`) PASS en 40 s **mais réécrit les 2 fichiers suivis** `measurements/e12-1b/ca114c-geocroiseurs.{csv,md}` (D5) ; le tableau versionné n'est plus celui du candidat (p90 à +1 an : 1,332e-4 → 1,339e-4 m ; p90 à +10 ans : 9,433e-1 → 9,398e-1 m) : `ca114c-regenerated/` |
| CA-115 | PASS | T | `pandora-sim::e12_1c_scene` (conservation 100 ans isolé, forcé 10 ans) |

### 8.4 Ombres, éclipses, orientation (CA-120 à CA-128)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-120 | PASS | T (GPU) | `render::shadows_eclipse` (10), `e12_2b_ring_shadow` (4), tests de lib `shadows::{disc, ellipsoid, gpu_tests, ellipsoid_gpu_tests}` (inclus dans les 2648) |
| CA-121 | PASS | T, R | `render::e12_2c_pairs` (7), `e12_2b_ring_shadow` (4), `shadows::ring_gpu_tests` ; revue : seul le Soleil et les clés de test sont exclus des occultants, par définition (`ca121-review.txt`) |
| CA-122 | PASS ; réserve | T | `world::e12_1e_light_time` (5, contrôle négatif « CONTROLE-NEGATIF »), `e12_1e_alloc`, `app::e12_2e_light_time` (3, contrôle négatif). **Réserve** : le branchement `ProductSource::light_time` / ligne `light_time` de `shell::redraw` n'a toujours pas de test (SUIVIS lot 2e → 4a, fenêtre et GPU requis) : non vérifié |
| CA-123 | à 4d (et 4e) | D, T | captures D106 : lot 4d |
| CA-124 | PASS | T (GPU) | `render::shadows_eclipse`, `e12_2c_pairs` |
| CA-125 | PASS | T (GPU) | `render::shadows_eclipse` |
| CA-126 | PASS | R, T | `app::e12_3c_no_eclipse_preset` (2) ; grep « éclipse » dans UI et catalogues : 0 occurrence (`ca126-review.txt`) |
| CA-127 | à 4c | M | `measurements/2a/`, `e12-2b/`, `e12-2c/` existent (lots) ; remesure et consignation en campagne |
| CA-128 | PASS (T) ; captures du produit non archivées : à 4d | T, R | `sim::e12_3g_pole` (6), `data::e12_3g_orientations` (4), `world::e12_3g_orientation` (13), `render::e12_3g_one_pole` (3), `app::e12_3g_consumers` (6, contrôle négatif identité). Aucune capture produit Terre / Saturne / Uranus trouvée dans `measurements/` ; images de référence du lab (`measurements/r2/`) en attente d'accord owner (STATUS) |

### 8.5 Interface et notifications (CA-130 à CA-139, CA-147)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-130 | PASS | T, R | `i18n::ef33_catalog` (16, dont l'interdit de « masse du système »), `ui::e12_3a_planet_mass` (9), `ui::ca73_inspector` (9) ; 0 code de choix par `horizons_id` 1 à 9 (`ca130-review.txt`) |
| CA-131 | PASS | T | `ui::e12_3a_planet_mass` |
| CA-132 | PASS | T | `app::e12_3c_moons` (7), `e12_3c_pick` (8) |
| CA-133 | PASS | T | `app::e12_3c_labels` (5), `e12_3c_pick`, `ui::e12_3c_labels` (7) |
| CA-134 | PASS | T | `app::e12_3b_moon_host` (1, ≤ 1 s), `ui::e12_3b_moon_notices` (10), `world::e12_1e_member_events` (13, Charon 0,99 v_esc) |
| CA-135 | PASS | T | `ui::e12_3b_moon_notices` |
| CA-147 | PASS | T | `app::e12_3h_moon_host` (1), `e12_3h_moon_notices` (3), `world::e12_3h_moons` (14) |
| CA-136 | PASS | T, R | `app::e12_3e_unmapped` (18), `ui::e12_3e_map_row` (7), `render::e12_3e_coverage` (2), Python `textures.test_coverage` (13 cartes décodées, `tools-unittest.log`) ; `assets/LICENSES.md` relu (exceptions listées). Voir D4 : le test Python échoue sans `.cache/textures/BUILD.json` |
| CA-137 | PASS | T, R | `render::e12_2d_moons` (conformité) ; contrôle négatif : texture `io` absente avec `PANDORA_REQUIRE_TEXTURES=1` → test rouge « textures absentes … io » (`ca137-negative-control-missing-texture.log`) ; `lab::enf14_licences` PASS |
| CA-138 | PASS | T | `app::e12_3d_range_end` (5), `ui::e12_3d_range_end` (2) |
| CA-139 | PASS | T | `navigation::e12_3d_sweep` (2) |

### 8.6 Fichiers, démo, vidéo (CA-140 à CA-146)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-140 | PASS | T | `scenario::e12_1g_pre_moons` (5), `world::e12_1g_pre_moons_files` (3), `app::e12_3f_pre_moons_ui` (2), `i18n::e12_3f_pre_moons_keys` (3) |
| CA-141 | PASS | T | idem |
| CA-142 | PASS (T, M) ; réserve D3 | T, M | `world::e12_1g_game_formats` (3) : partie typique **7 952 065 octets** (≤ 32 Mo), chargement **0,15 s** (≤ 2 s), 10 036 objets, rechargement après dissolution au même hachage D7 ; R29 : `region::nbody_replay_tests` (`ca142-e12-1g-game-formats.log`). Le test `j12_full_set_game_size_and_load_time` (E1.1, `#[ignore]`) est en **échec** (D3) |
| CA-143 | PASS | T | Fuzz 600 s chacun, graine 3, au commit candidat : scénario seul `f2s` (2979 entrées, 763 acceptées, chargement max 771 ms, présentateur 0,27 ms) ; partie seule `f2g` (12 818 entrées, 1 798 acceptées, chargement max 7 714 ms < 10 s, présentateur 38,9 ms) ; 0 violation (`fuzz/*.md`). Réserve : chargement max d'une partie 7,7 s pour une borne de 10 s (SUIVIS lot 1g) |
| CA-144 | PASS | T, R | `app::e12_3f_demo_plays` (1), `world::e12_3f_demo_files` (2), `app::u4_demo` e6 sur le jeu complet PASS ; la démo régénérée par `make_portable` est identique octet pour octet au fichier du dépôt (SHA-256 `01a1ec19…d7ae`, `demo-save-sha-*.txt`) |
| CA-145 | à l'owner (4e) | D | vidéo, release, SHA-256 |
| CA-146 | PASS (T) ; démo depuis le dossier portable à l'owner (4e) | T, D | suite verte (CA-161) ; `tools/package/make_portable.py --version 0.0.0 --no-zip` code 0 sur le clone (3 min 55 s, 358 fichiers, `tracy-client` absent, licences d'assets OK, démo générée et rechargée), `pandora.exe` SHA-256 `8f1f451e…c792` ; lancé 60 s : `PANDORA_FIRST_FRAME`, stderr vide (`ca146-make-portable.log`, `ca75/`) |

### 8.7 Performance (CA-150 à CA-159) : tous à 4c

CA-150, CA-151, CA-152, CA-153, CA-154, CA-155 (consigné), CA-156, CA-157 (consigné), CA-158 (consigné), CA-159 : **à 4c**. Aucune mesure de performance prise par 4a (poste non au repos).

### 8.8 Socle et recette (CA-160 à CA-166)

| CA | Verdict | Méth. | Preuve et remarque |
|---|---|---|---|
| CA-160 | **FAIL** | T, M | § 1 : (a) 23 min 15 s contre 5 min ; (b) 32 min 12 s contre 15 min ; clippy ×2 et fmt PASS. Les seuils ne sont tenus ni à chaud ni à froid |
| CA-161 | **FAIL** (clause « `#[ignore]` rejoués ») ; barrière proprement dite PASS | T | Barrière `--no-fail-fast` : 2648/2648, code 0, clippy ×2, fmt, 518 tests Python OK (§ 3). Ignorés longs : 20/21 PASS + 4/4 fuzz (§ 4) ; **1 échec** : `j12_full_set_game_size_and_load_time` (D3). Intermittents : § 5 |
| CA-162 | voir § 6 | T, M, R, D | tableau CA par CA |
| CA-163 | PASS (par crate) ; réserves par fichier | M | § 7 : sim 94,47 %, events 91,80 %, coords 96,95 %, procgen 100 %, world 93,41 %, `sim/src/subsystem/` 91,63 %, J2 / J4 / pôles 97,58 %, `world/src/region/` 92,44 % |
| CA-164 | PASS | T, R | `cargo deny check licenses bans sources` : « bans ok, licenses ok, sources ok » (`deny.log`) ; `lab::static_rules` (12 : `unsafe` confiné, D1 à D5), `fma_discriminating`, `sim::fma_guard` (4), `workspace_graph` (6), `enf14_licences`, `tree_complete`, `deny_check` PASS ; clippy 2 (D3 `disallowed_methods`) propre sur les crates déterministes ; recherche des fonctions transcendantes, `mul_add`, `HashMap`, horloges, `unsafe` dans les 38 fichiers `.rs` ajoutés depuis E1.1 : 0 hors module de tests (`ca164-new-files.txt`, `ca164-grep-new-files.txt`) |
| CA-165 | à 4f / orchestrateur | R | diff de `SUIVIS.md` : rien fait par 4a (je n'ai pas modifié `docs/`) |
| CA-166 | à 4f | R | rapport de validation |

Décompte : 8.1 = 10, 8.2 = 10, 8.3 = 6, 8.4 = 9, 8.5 = 11, 8.6 = 7, 8.7 = 10, 8.8 = 7 : 70.
Bilan : PASS 47 (dont plusieurs avec réserve ou volet T seul : CA-96, 122, 128, 142, 146), FAIL 3 (CA-98, CA-160, CA-161), à 4b 4 (CA-102, 103, 104, 114), à 4c 11 (CA-127, CA-150 à CA-159), à 4d 1 (CA-123), à l'owner / 4e 1 (CA-145), à 4f 2 (CA-165, CA-166), CA-162 en tableau (§ 6) : 47 + 3 + 4 + 11 + 1 + 1 + 2 + 1 = 70.
(CA-128 et CA-146 comptés PASS sur leur volet T ; leur volet D / captures reste ouvert, voir ci-dessus.)

## 3. Barrière complète (CA-161)

| Étape | Résultat | Journal |
|---|---|---|
| `cargo nextest run --workspace --locked --no-fail-fast` | 2648 passés, 87 ignorés, 0 échec, 0 rejeu, code 0 | `ca161-nextest-nofailfast.log` |
| même commande sans `--no-fail-fast` (exécution à chaud, CA-160 a) | 2648 passés, code 0 | `ca160a-warm-nextest.log` |
| clippy ×2, fmt | code 0 | `clippy1.log`, `clippy2.log`, `fmt.log` |
| `python -m unittest discover -s tools -t tools` | 518 tests, OK (3 ignorés), 104 s. **Première exécution : 13 erreurs** (D4), `.cache/textures/BUILD.json` absent du clone ; relancée après copie de ce fichier | `tools-unittest.log`, `tools-unittest-run1-sans-build-json.log` |
| `cargo deny check licenses bans sources` | OK | `deny.log` |

## 4. Tests `#[ignore]` rejoués (profil `test`, opt-level 3, une fois)

87 tests ignorés (`ignored-list.txt`) : rejoués seulement les contrôles de correction « jeu complet », 100 ans, fuzz et Q4 ; les mesures de coût, de débit, de latence et les captures sont laissées à 4c / 4d.

| Groupe | Tests | Résultat | Journal |
|---|---|---|---|
| Jeu complet et 100 ans | 21 : `u4_demo_plays_on_the_full_set`, `testmasses_full` (chargeur), `e12_1c_scene` ×2 (100 ans), `p6f_events_cli` full set, `e12_1b_neo_table`, `e12_1f_ca107` (série d'un an), `p4b_closure_full` ×2, `p4b_jump_full`, `p4b_reference27` ×3, `p4b_testmass_accuracy` ×3, `p5b_physics_t16 t16_c_sweep_moon_300_all_phases`, `e12_1d_ca105` (100 ans, 982 s), `p8f_demo_file_matches…`, `p6f_determinism` full set, `j12…` | **20 PASS, 1 FAIL** (`j12`, D3) ; 22 min 24 s | `ignored-group1.log` |
| Fuzz CA-143 / CA-72 | `f2s_scenario_only_ten_minutes`, `f2g_game_only_ten_minutes`, `f2_u4_host_load_fuzz_ten_minutes`, `p8e_fuzz_import_ten_minutes` : 600 s chacun, graine 3 | 4/4 PASS, 0 violation (arbre « modifié » selon les rapports : D5) | `fuzz/` |
| Q4 (CA-21, CA-22, CA-24 côté Pandora) | `q4_horizons_long`, `q4_conservation_other_t0`, `q4_rebound_pandora_side` | 3 PASS, 29,5 s ; 210 cellules chiffrées, rapport écart / seuil max 0,388 (0 dépassement), 7 « HORS-PLAGE » ; conservation 8,1e-16 (Newton), 2,49e-9 (1PN) | `q4-ignored-sim.log` |
| Non rejoués (mesures) | coûts, débits, latences, CA-45, CA-96, `ca23_speedup_with_6_threads_is_at_least_3_on_bench`, captures `ca60_shots`, `e12_2*_captures`, `p4b_closure_diagnosis` (diagnostic) | à 4c / 4d | |

## 5. Tests intermittents (SUIVIS)

Aucun échec dans les deux exécutions complètes à froid et à chaud. Dans l'exécution **instrumentée** de la couverture (lente), 6 échecs, tous dans la liste connue : `d94_host_prefetch` (3), `d94_host_view the_presenter_reads_the_published_view_and_never_falls_back_to_the_stale_image`, `u4_host_load_fuzz f4_a_tiny_integrator_eps_does_not_hang_the_load`, `u4_replay_budget n3b_a_few_hundred_particles_in_a_tight_orbit_are_refused_fast` (`ca163-coverage-run.log`).
Rejeu isolé de la liste complète du SUIVIS (`u4_demo_plays_without_intervention`, `d94_host_prefetch`, `d94_host_view`, `p5a_event_journal p15b`, `the_clock_stays_frozen_during_a_long_cancel`, `r2_exposure the_tone_curve…`, `timestamps_alignment gpu_samples_describe_their_own_frame`, `f4_…`, `n3b_…`) : **21/21 PASS** (`intermittents-isoles.log`).

## 6. CA-162 : CA T et M de la spec 003 rejoués au commit candidat

| CA 003 | Verdict | Preuve |
|---|---|---|
| CA-01 | FAIL (voir CA-160) | § 1 |
| CA-02 | PASS (voir CA-163) | § 7 |
| CA-03, CA-04, CA-05 | PASS (voir CA-164) | `lab::static_rules`, `deny.log`, `fma_guard` |
| CA-06 | acquis E1.1, non rejoué (R, D90) | validation 003 |
| CA-07 | remplacé par CA-98 (FAIL) | |
| CA-10, CA-11 | à 4c (mesures GPU / CPU de `path`, reprises par CA-151 et CA-152) | |
| CA-12 | **PASS** rejoué | `ca12-build.log` : médiane de 5 = 3,9 s (commentaire) et 4,3 s (instruction), seuil 15 s ; arbre propre ; binaire sans « -dirty » (dossier cible neuf). Deux exécutions antérieures en FAIL sur « -dirty » / arbre propre : causes procédurales (D5, D6), `ca12-build-run1-arbre-sale.log`, `ca12-build-run2-cible-reutilisee.log` |
| CA-13 | T PASS (`static_rules::t_e3_gpu_waits_are_bounded`) ; 50 exécutions `drawcalls` release non rejouées : à 4c | |
| CA-14 | T PASS (tests Python du harnais) ; mesure de fps à 4c | |
| CA-20 | PASS | `sim::{conservation (3), horizons (3), kepler (6), mercury_precession (2), ts_reference (2), fma_guard (4)}` |
| CA-21 | PASS (périmètre E1.1, D70) | Q4 rejoué : 210 cellules, rapport max 0,388 ; E1.2 : CA-102 à 4b |
| CA-22 | PASS | 8,1e-16 contre 1e-12, 2,49e-9 contre 1e-8 (`q4-ignored-sim.log`) |
| CA-23 | T PASS ; M (accélération 6 / 1 fils ≥ 3) à 4c | `p6f_determinism` (4 dont full set), `sim-cli::p6f_events_cli` (7 + full set), `sim::parallel_kernel` (hachage 1, 2, 3, 6 fils) |
| CA-24 | acquis E1.1 (R) ; côté Pandora rejoué PASS | `q4_rebound_pandora_side` ; REBOUND hors dépôt non rejoué |
| CA-25 | PASS | `data::ca25` (15) |
| CA-26 | PASS | `sim::p3_testmass_kepler` (4), `p3_testmass_scheme` (8), `world::p3_nbody_region` (12), `p4b_*` ignorés jeu complet PASS |
| CA-28, CA-29 | PASS | `sim::second_integrator` (3), `world::p4_time` (26), `p7_ca53_provenance` (6) |
| CA-30 | PASS | `ui::ca30_time` (6), `world::p4_time`, `p5d_restore` (7) |
| CA-40 à CA-44 | PASS | `ui::{ca40_journal, u3c_forms, ca44_report}`, `world::{p5a_*, p5b_*, p5c_world, p6c_impacts, p6d_*, p6e_roche}`, `sim::p6d_aim`, `app::{u3_host_events, u3f_report_render}` |
| CA-45 | à 4c (reprise par CA-159) | |
| CA-46 | T PASS (`app::u4_demo` e5 + e6 jeu complet) ; D acquis E1.1, rejoué par CA-145 | |
| CA-50 à CA-54 | PASS | `world::{p7_ca50_multiscale (3), p7_ca51_fidelity (14), p7_ca52_procgen (4), p7_ca53_provenance, p7_ca54_extensible (4), p8f_ca54_scenario}`, `ui::ca53_badges (9)`, `procgen::reference_values (10)`, `sim-cli::procgen_cli (3)` |
| CA-60 | à 4d ; T PASS | `render::ca60_framing`, `ca60_image_diff` (7) verts avec les références actuelles |
| CA-61 | PASS (T) | textures (voir CA-137), Python `textures` ; banc B4 historique non rejoué |
| CA-62, CA-63, CA-64 | PASS | `render::ca62_photometry` (7), `ca63_star_directions` (1), `app::ca64_no_fake_galaxy` (2) |
| CA-65, CA-66 | PASS | `navigation::ca73_pick` (8), `world::p4b_product_path_golden`, `app shell::tests::ca66_*`, `win-dialog` (2) |
| CA-67 | PASS (T) | tests `lab scenarios::{jitter, zfight}` (contrôle négatif inclus) ; mesures GPU `measurements/r0/` historiques non rejouées |
| CA-70, CA-71, CA-73, CA-74 | PASS | `navigation::{ca70_free (7), ca70_tracking (8), ca71_search_then_fly (2)}`, `ui::{ca71_search (7), ca73_inspector (9), ca74_credits (3)}` ; D de CA-71 acquis (D96) |
| CA-72 | PASS | fuzz `p8e` et `f2` rejoués 600 s, 0 violation (`fuzz/`) |
| CA-75 | **PASS** rejoué | dossier portable du clone lancé 60 s, 89 relevés `Get-NetTCPConnection` / `Get-NetUDPEndpoint` : **0 TCP, 0 UDP** ; `PANDORA_FIRST_FRAME`, stderr vide (`ca75/`). Volet « réseau coupé » : acquis D1 (owner) |
| CA-76 | PASS ; réserve D3 | `world::u4_game_*` (28), `scenario::u4_save_*` (18), CA-142 (taille et durée) ; `j12` (E1.1) en échec |
| CA-80 à CA-85 | à 4c (remplacés par CA-150 à CA-158) | |
| CA-86 | T PASS (suite verte, `make_portable` code 0, 518 tests d'outils) ; D à 4e | `ca146-make-portable.log` |

## 7. Couverture (CA-163)

Outil : `cargo-llvm-cov 0.9.1`, le même que le rapport E1.1 (`measurements/q2/`) : déjà installé, rien installé.
Commande : `cargo llvm-cov nextest -p pandora-sim -p pandora-events -p pandora-coords -p pandora-procgen -p pandora-world --locked --no-fail-fast` (35 min 0 s, 1138 tests, 1132 passés ; 6 échecs de tests sensibles à la charge, § 5), puis `cargo llvm-cov report --json --summary-only` car l'échec de tests empêche l'écriture du rapport. Données : `coverage.json`, `coverage-summary.txt`. Les lignes de `sim` et `world` incluent celles couvertes par les tests de l'autre crate (le run groupe les deux) ; E1.1 mesurait sim avec 91,56 %.

| Périmètre | Lignes couvertes / total | % | Seuil |
|---|---|---|---|
| sim | 10731 / 11359 | 94,47 | 80 |
| events | 403 / 439 | 91,80 | 80 |
| coords | 254 / 262 | 96,95 | 80 |
| procgen | 137 / 137 | 100 | 80 |
| world (crate) | 12737 / 13636 | 93,41 | |
| `sim/src/subsystem/` | 1883 / 2055 | 91,63 | 80 |
| J2 / J4 / pôles (`forces_zonal*`, `iau_pole`, `ellipsoid`) | 767 / 786 | 97,58 | 80 |
| `world/src/region/` (hors `*_tests.rs`) | 5749 / 6219 | 92,44 | 80 |
| `world::region` sous-systèmes (`nbody_subsystems*`, `nbody_moons`, `nbody_hierarchy`, `nbody_member_edit`, `nbody_tidal`, `nbody_snapshot`) | 1853 / 2023 | 91,60 | 80 |

Fichiers individuels sous 80 % (si le seuil s'applique fichier par fichier, ils seraient en échec ; l'interprétation du texte de CA-163 revient à l'orchestrateur) : `sim/src/subsystem/block.rs` 60,7 % (74/122, fichier ajouté en E1.2), `world/src/region/nbody_subsystems_check.rs` 74,3 %, `world/src/region/mod.rs` 77,3 %, `sim/src/integrator.rs` 70,0 %, `sim/src/testmass/propagator_props.rs` 70,4 %, `events/src/registry.rs` 56,5 % (42 % en E1.1, réserve déjà connue).

## 8. Défauts et anomalies

| # | Sévérité | Constat | Reproduction |
|---|---|---|---|
| D1 | Majeur (spec) | CA-160 non tenu : 23 min 15 s à chaud, 32 min 12 s à froid (E1.1 : 3 min 38 s et 9 min 18 s) ; 2648 tests, 11 > 60 s | `cargo nextest run --workspace --locked` sur arbre compilé. Décision C7 / QO-5 requise (seuil, tests longs à déplacer en `#[ignore]` ou à raccourcir, ou amendement) |
| D2 | Majeur (spec) | CA-98 : relevé agents 2 lignes sur ≈ 28 lots | `python tools/agent_metrics/cli.py update --dry-run` |
| D3 | Moyen | `pandora-world::u4_game_resume_more j12_full_set_game_size_and_load_time` (ignoré) échoue : `assertion left == right failed: journal`, 47 sur 100 événements au premier passage, 95 au rejeu isolé (`u4_game_resume_more.rs:444`) ; compte variable, donc course entre la pause de l'hôte et la soumission de 100 événements `modify-body` sur la Lune (test, ou hôte à 26 corps). Passait à la clôture d'E1.1 | `cargo nextest run -p pandora-world --locked --run-ignored ignored-only -E 'test(j12_full_set_game_size_and_load_time)' --no-capture` (`ignored-group1.log`, `ignored-j12-rerun1.log`). Non diagnostiqué plus avant |
| D4 | Mineur | Sur un clone avec les KTX2 copiés mais sans `.cache/textures/BUILD.json` (non versionné), `python -m unittest discover -s tools -t tools` donne 13 erreurs `FileNotFoundError` (`textures.test_coverage.RealMapTests.test_decoded_ktx2_level_zero_is_neutral_outside_the_mask`) ; la commande de CLAUDE.md n'est donc pas verte sur un clone, comme E3 de la validation 003 (textures non régénérables) | `tools-unittest-run1-sans-build-json.log`. Le test devrait être ignoré ou dire quoi copier |
| D5 | Mineur | `ca114c_near_earth_objects_with_and_without_the_earth_j2` (ignoré) **réécrit des fichiers suivis** (`measurements/e12-1b/ca114c-geocroiseurs.{csv,md}`) et efface la section « Lecture » écrite à la main (SUIVIS lot 1b) ; il rend l'arbre « modifié » (les rapports de fuzz portent « arbre modifié » ; le harnais CA-12 donne FAIL « arbre propre » tant que `git checkout` n'est pas fait). Le tableau versionné diffère déjà de la sortie du candidat (≤ 1 % au p90) | `ca114c-regenerated/diff-md.txt` |
| D6 | Information | Harnais CA-12 : rejoué sur un dossier cible **déjà utilisé** pendant que l'arbre était sale, le contrôle « -dirty » reste FAIL ; sur dossier neuf : PASS. Procédure, pas défaut du produit | `ca12-build-run2-cible-reutilisee.log` |
| D7 | Information | `cargo llvm-cov nextest` ne produit pas de rapport si un test échoue sous instrumentation (6 tests sensibles à la charge) : prévoir `--ignore-run-fail` ou `cargo llvm-cov report` | § 7 |
| D8 | Information | Chargement maximal d'une partie en fuzz : 7,7 s (borne 10 s du chien de garde) | `fuzz/fuzz-host-load-game-only-ten-minutes-test.md` |

## 9. Non vérifié

- Branchement produit du temps de lumière (`ProductSource::light_time`, ligne `light_time` de `shell::redraw`) : sans test, fenêtre et GPU requis (SUIVIS lot 2e → 4a) ; seul le test d'`app::e12_2e_light_time` couvre la chaîne jusqu'à `ViewLight`.
- Captures du produit de la Terre, de Saturne et d'Uranus relues (CA-128) ; aucune capture produit archivée.
- CA-114 (b) : TOL-38 à TOL-40b et TOL-48 avec J2 actif (`PANDORA_J2_EARTH=1`) non rejoués.
- CA-90 à CA-96 : campagnes B0 officielles non rejouées (machine non au repos, ~30 min) ; preuves du lot 0d relues, fichiers présents.
- CA-99, CA-100 (R), CA-136 (R, revue des textures) : revues de lot reprises, non refaites en profondeur.
- CA-13 (50 exécutions), CA-14, CA-10, CA-11 : harnais GPU à 4c.
- Démo EF-30 jouée depuis le dossier portable (D) : lancement 60 s seulement, démo à 4e.
- Le nombre de lots de CA-98 (≈ 28) est estimé depuis le tableau de la spec.

## 10. Disque

Avant : D: 127 Go libres au départ du lot (756 Go, 84 %). Clone `D:\Projects\Pandora-recette` : `target/` 28 Go (dont `llvm-cov-target`), `target-ca12/` 1,8 Go, `dist-portable/` 1,4 Go, `data/` 287 Mo, `assets/` 1,1 Go, `.git` 257 Mo : **≈ 33 Go**, tout supprimé (`rm -rf`, sans jonction ; `data/testmasses/full` 103 fichiers, `assets/textures` 42 fichiers et `.cache/` du dépôt intacts). Après : 191 Go libres (75 %) ; la mesure du départ n'est pas comparable (d'autres suppressions ont eu lieu sur le disque pendant le lot). `measurements/4a/` : 1,5 Mo.
