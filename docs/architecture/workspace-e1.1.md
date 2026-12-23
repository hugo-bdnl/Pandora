# Workspace Rust d'E1.1 : arborescence, propriétaires, dépendances, dossier portable

_Version : 2026-11-15, révision 4 (livraison d'U3 et de R3 : W-7, W-8, W-a, W-b, fichiers ajoutés, d'après le code
`4fd26e8`) ; 2026-10-21, révision 3 (écarts de L0 et de R0 consignés au § 2 bis ; révision 2 : revue adverse M1 à M11, m1 à m9). Auteur : solution-architect (lot A0, spec 003). Statut : proposition, à relire par l'orchestrateur._
_Applique : [ADR-0010](../adr/0010-plateforme-native-rust-wgpu.md) (règles 1 à 7), ADR-0004, ADR-0005, ADR-0009,
[ADR-0011 à ADR-0018](../adr/README.md) (Proposés) ; [spec 003](../specs/003-e1.1-systeme-solaire-natif.md) § 4, § 6 ; D37._
_Contrat d'API par crate : [contrat-api-e1.1.md](contrat-api-e1.1.md)._

## 1. Principes

1. **Cœur sans GPU** (règle 1) : `coords`, `sim`, `procgen`, `model`, `events`, `content`, `data`, `scenario`, `world`,
   `navigation`, `i18n` ne dépendent ni de `wgpu`, ni de `winit`, ni d'`egui`. Contrôle automatique en L0 :
   `cargo tree -p <crate> -e normal` ne contient aucun de ces trois noms (test du harnais).
2. **Le rendu ne voit pas la physique** : `render` dépend de `coords` seul parmi nos crates. Effet sur E2 (CA-12) : une
   modification de l'intégrateur recompile `sim`, `content`, `world`, `sim-cli`, `app`, `lab`, jamais `render`, `ui`,
   `navigation`, `i18n`, `data`, `model` (aucun de ces crates ne dépend de `sim` ni de `world`).
3. **Noyau / contenu** (ENF-09, ENF-25) : le *mécanisme* (registres, ordonnanceur, journal, snapshots, régions) est
   dans `model`, `events`, `world` ; le *contenu* (catégories d'objets, types d'événements, lois d'impact) est dans
   `content`. Ajouter une catégorie ou un événement = un fichier dans `content` + une ligne dans
   `content::builtin()` : 0 ligne de noyau (preuve par diff, CA-40, CA-54).
4. **Un crate, un propriétaire par tâche** (règle 7) : tableau § 3. L0 crée **tous** les crates, modules et fichiers
   listés, avec les signatures du contrat et des corps `unimplemented!()`, plus un test vide par module.
5. **Fichiers racine** : `Cargo.toml` (workspace), `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml`,
   `rustfmt.toml`, `.cargo/config.toml` ; propriétaires au § 3. Toutes les dépendances connues d'E1.1 sont déclarées
   en L0 (§ 4) ; une dépendance nouvelle passe par l'orchestrateur (catalogue D30, ADR si majeure). Toujours `--locked`.
6. **Build livré sans profilage** : `tracy-client` est une dépendance optionnelle derrière la fonctionnalité
   `profiling` de `pandora-app` et `pandora-render` ; aucun `Cargo.toml` ne l'active (seulement `--features profiling`
   en ligne de commande), pour que l'unification des fonctionnalités ne l'introduise jamais dans le build livré
   (ADR-0017).

## 2. Arborescence

```text
Pandora/                                   (dépôt)
├─ Cargo.toml  Cargo.lock  rust-toolchain.toml  clippy.toml  deny.toml  rustfmt.toml
├─ .cargo/config.toml                      (aucun rustflags : D1/D2 de la spec 002)
├─ crates/
│  ├─ coords/      pandora-coords      lib   UniversePos (cellule i64³ 2⁴⁰ m + décalage f64³)
│  ├─ sim/         pandora-sim         lib   IAS15, forces, det_math, fp_env, hachage, masses-tests (ADR-0009), Kepler
│  ├─ procgen/     pandora-procgen     lib   générateur déterministe (ENF-23), test seulement en E1.1
│  ├─ model/       pandora-model       lib   objets, catégories, grandeurs, provenance, régions, fidélité (ADR-0011 à 0013)
│  ├─ events/      pandora-events      lib   registre, ordonnanceur, journal, changements primitifs (ADR-0005)
│  ├─ content/     pandora-content     lib   catégories et événements livrés, lois d'impact, builtin()
│  ├─ data/        pandora-data        lib   localisation des données, chargement validé (ADR-0004)
│  ├─ scenario/    pandora-scenario    lib   format de scénario, import / export (ADR-0014)
│  ├─ world/       pandora-world       lib   façade World, régions, temps, snapshots (ADR-0015), fil de simulation
│  ├─ sim-cli/     pandora-sim-cli     bin `pandora-sim`  (run, bench, procgen, hash)
│  ├─ render/      pandora-render      lib   wgpu ; un sous-dossier par passe ; hal_trap.rs (seul `unsafe`)
│  ├─ navigation/  pandora-navigation  lib   caméra produit : orbite, suivi, libre, vol, sélection (CPU)
│  ├─ i18n/        pandora-i18n        lib   Fluent, locales/en, locales/fr (ADR-0016)
│  ├─ ui/          pandora-ui          lib   panneaux egui, commandes UI
│  ├─ win-dialog/  pandora-win-dialog  lib   MessageBoxW (EF-34b) ; enveloppe FFI D33, seul `unsafe` hors trappe
│  ├─ app/         pandora-app         lib + bin `pandora`      (produit)
│  └─ lab/         pandora-lab         bin `pandora-lab`        scénarios de mesure (ADR-0017)
├─ data/                                   données physiques versionnées (source de vérité, lecture seule à l'exécution)
│  ├─ sources.json                         table des sources (ENF-12, ADR-0012) ; rédacteur unique : orchestrateur
│  ├─ bodies/bodies.json                   14 corps EF-02 : GM, rayon, catégorie, source
│  ├─ ephemeris/<année>.json               grille journalière Horizons 1976 à 2076 (ADR-0004, ADR-0018)
│  ├─ testmasses/                          10⁴ masses-tests, format et époques fixés par A1 / P2 (K5) ; index JSON + <année>.bin :
│  │                                       échantillon versionné, jeu complet dans full/ ignoré par git (ADR-0019)
│  ├─ stars/                               stars.bin (482 408 étoiles, 27 Mo, versionné) + stars.json (requêtes, comptes, SHA-256) : ADR-0025 (R3)
│  └─ scenarios/demo-meteor-moon.pandora.json   démo EF-30 (U4)
├─ assets/
│  ├─ LICENSES.md                          lu à l'exécution par l'écran de crédits (EF-34)
│  └─ textures/                            KTX2 / BC (D34)
├─ tools/                                  Python 3.12 (D29)
│  ├─ harness/                             harnais de mesure porté de proto/tools (Q0)
│  ├─ data/                                extraction Horizons au build (ADR-0004), génération des fichiers data/ (P2) ;
│  │                                       stars.py + starformat.py, sous-commandes `stars` et `stars-dump` de cli.py (R3)
│  └─ package/                             construction du dossier portable (§ 5)
└─ docs/
```

Fichiers et modules par crate (L0 les crée tous) :

| Crate | Fichiers `src/` (hors `lib.rs`) | Origine (spec 003 § 4) |
|---|---|---|
| `coords` | `universe_pos.rs`, `camera.rs` (`CameraView`) | Porté + nouveau (R0) |
| `sim` | `coefficients.rs`, `compensated_sum.rs`, `constants.rs`, `det_math.rs`, `fp_env.rs`, `forces.rs`, `ias15.rs`, `ias15_core.rs`, `integrator.rs` (trait ENF-10), `state.rs` (ex-`scene.rs`, sans lecture de fichier), `state_hash.rs`, `step_polynomial.rs`, `runner.rs`, `kepler.rs`, `collision.rs`, `testmass/{mod,ring,blocks,propagator}.rs` | Porté + P3, P6, P7 |
| `procgen` | `generator.rs`, `hash.rs`, `order.rs` | Porté |
| `model` | `ids.rs` (dont `Selection`, `MessageKey`, `FileDigest`), `quantity.rs`, `provenance.rs`, `object.rs`, `store.rs`, `category.rs`, `region.rs`, `source.rs`, `state_vector.rs` (dont `SelectedState`) | Nouveau (P7) |
| `events` | `envelope.rs`, `change.rs`, `registry.rs`, `scheduler.rs`, `log.rs`, `report.rs` | Réécrit d'après la référence TS (P5) |
| `content` | `categories/{star,planet,dwarf_planet,moon,asteroid,test_mass,spawned}.rs`, `events/{modify,remove,spawn,impact,set_fidelity}.rs`, `impact/{energy,crater,regime,roche}.rs`, `stellar.rs` (EF-18), `builtin.rs` | Nouveau (P5, P6, P7) |
| `data` | `root.rs`, `sources.rs`, `bodies.rs`, `ephemeris.rs`, `testmasses.rs` (+ `testmasses/binary.rs`, ADR-0019), `initial.rs`, `calendar.rs`, `stars.rs` (R3) + `stars/{binary,colour}.rs` (R3 : décodage ADR-0025, table Pecaut & Mamajek) | Nouveau (P2, R3) |
| `scenario` | `format.rs`, `parse.rs`, `write.rs`, `migrate.rs`, `validate.rs` | Nouveau (P8) |
| `world` | `world.rs`, `region/{mod,nbody,analytic,frozen}.rs`, `time.rs`, `snapshots.rs`, `frame_state.rs`, `host.rs` | Nouveau (P3, P4, P7) |
| `sim-cli` | `main.rs`, `args.rs`, `run_cmd.rs`, `bench_cmd.rs`, `procgen_cmd.rs` | Porté (P1) |
| `render` | `device.rs`, `validation.rs`, `timestamps.rs`, `depth.rs`, `frame_graph.rs`, `pass.rs`, `submit.rs` (enregistrement, soumission, présentation), `profiling.rs` (zones Tracy), `blit.rs`, `assets.rs`, `frame.rs` (types d'entrée), `planet/`, `rings/`, `points/` (masses-tests), `markers/`, `atmosphere/`, `tonemap/` (exposition, bloom), `stars/`, `hal_trap.rs` ; `shaders/<passe>/` | Porté / réécrit (R0 à R3) |
| `navigation` | `rig.rs`, `orbit.rs`, `free.rs`, `fly_to.rs`, `pick.rs` (U2, A-8), `limits.rs` (D39) ; U1 : `input.rs`, `zoom_pan.rs`, `search.rs` | Réécrit (U1, U2) |
| `i18n` | `catalog.rs`, `keys.rs` ; `locales/en/main.ftl`, `locales/fr/main.ftl` (réalité : § 2 bis ; U2 ajoute `keys/{time,bodies}.rs` et `locales/{en,fr}/{errors-time,bodies}.ftl`, W-3) | Nouveau (U2) |
| `ui` | `ui.rs`, `command.rs`, `panels/{inspector,time,events,search,credits,impact_report,view}.rs` (`view` : modes de caméra et d'échelle), `format.rs` (nombres, unités, badges) ; **U2 : `names.rs` (noms affichés, entrées de recherche), `panels/notices.rs` (bandeau, confirmation D57)** (W-3) ; **U3 : `events_view.rs` (types A-21), `event_index.rs` (index du journal), `panels/event_form/{mod,draw,draw_body,fidelity,input,modify,number,refusal,remove,spawn,when}.rs`, `panels/events/journal.rs`, `panels/impact_report/model.rs`** (W-7) | Réécrit (U2 à U4) |
| `win-dialog` | `lib.rs` seul | Nouveau (R0) |
| `app` | `main.rs`, `lib.rs`, `cli.rs`, `shell.rs` (démarrage, fenêtre, boucle), `paths.rs` (§ 5), `bridge.rs` (FrameState → RenderFrame), `dispatch.rs` (UiCommand → host, caméra, échelle), `metrics.rs`, `orientation.rs` (IAU), `driver.rs` (trait ADR-0017), `phase_log.rs` (CA-13) ; U1 : `nav_input.rs`, `product_camera.rs` (W-1) ; **U2 : `product_ui.rs` (conversion UTC, cache de l'état sélectionné, progression)** (W-3) ; **U3 : `product_events.rs` (vue du journal, limites, préréglages, date)** (W-7) ; **R3 : `sky.rs` (catalogue vers `set_stars`, une fois)** (W-a) | Porté / réécrit (R0, T-E3, T-E4, R1) |
| `lab` | `main.rs`, `scenarios/{path,jitter,zfight,drawcalls,stars}.rs` ; `fixtures/scene-r1.json` | Porté à l'identique (R0) |

## 2 bis. Écarts de L0 et de R0 par rapport au tableau ci-dessus (constatés dans le code le 2026-10-21)

Aucun ne change une dépendance ni un propriétaire ; le tableau du § 2 reste la liste d'intention, ce paragraphe la
réalité.

- **`error.rs`** : seuls `model`, `events`, `data`, `scenario` et `world` ont un `src/error.rs`. Ailleurs l'erreur du
  crate vit dans le fichier du domaine : `coords::PositionError` dans `universe_pos.rs`, `sim::SimError` dans
  `state.rs`, `world::TimeError` dans `time.rs` (en plus de `world/src/error.rs`), `render::RenderError` dans
  `device.rs`. Tous exposent `message_key()` ; `message_args()` est vérifié pour `RenderError` (test dans `device.rs`).
- **i18n : un fichier `.ftl` par producteur** (et non `main.ftl` seul). `crates/i18n/locales/{en,fr}/` contient
  `main.ftl`, `errors-{coords,render,sim,model,events,data,scenario,world}.ftl` et `impact.ftl`, tous inclus par
  `include_str!` dans `catalog.rs`. Les clés suivent : `keys.rs` est devenu un dossier `src/keys/` avec `mod.rs` (qui
  concatène les `ALL` en constante : `keys::ALL`) et un module par producteur (`coords, data, events, impact, model,
  render, scenario, sim, ui, world`). Exemple : `errors-render.ftl` porte `render-no-adapter`, `render-driver-too-old`,
  `render-surface`, `render-device`, déclarées dans `keys/render.rs` (`NO_ADAPTER`, `DRIVER_TOO_OLD`, `SURFACE`,
  `DEVICE`, `ALL`). Règle : un producteur ajoute sa clé dans son module `keys/<producteur>.rs` et son `.ftl`, sans
  éditer ceux des autres (un seul propriétaire par fichier). `app/src/messages.rs` inclut directement
  `errors-render.ftl` (en et fr) pour les boîtes de dialogue de démarrage, avant que `Catalog` existe.
- **Sous-commandes de `sim-cli`** : `Command` (clap, `args.rs`) en déclare neuf, chacune dans `src/<nom>_cmd.rs` avec
  `Args` et `run(args) -> ExitCode` : `run`, `bench`, `procgen`, `hash`, `testmass`, `time`, `events`, `impact`,
  `scenario`. Le tableau du § 2 n'en listait que quatre (`run`, `bench`, `procgen`, `hash`) et trois fichiers.
  Les cinq autres sont les « sous-commandes des lots P suivants » du § 3 (propriétaire inchangé : physics-dev).
- **`DeviceState`** : `render::device::DeviceState { pub gpu: GpuContext, pub swapchain: Swapchain }` regroupe
  l'instance, l'adaptateur, le device, la file, la surface et le mode de présentation obtenu. Aucun tableau ne le
  citait ; il est dans `device.rs` (R0, puis T-E4). `Renderer` le possède et `submit.rs` l'utilise.
- **Autres fichiers présents en R0, absents du § 2** : `app` : `build.rs` (commit courant embarqué, `PANDORA_GIT_COMMIT`),
  `messages.rs`, `png.rs`, `product.rs` ; `lab` : `bodies.rs` (scène `r1`, écart provisoire documenté dans le contrat) ;
  `render` : `geometry.rs`, dossier `hal_trap/` (`probe.comp`, `probe.spv`), dossier `tests/` (`gpu_headless.rs`,
  `hal_trap_ca29.rs`, `shaders_valid.rs`, `timestamps_alignment.rs`), `shaders/blit/` et `shaders/geometry/`. Ils
  appartiennent au propriétaire du crate (render-dev, lot R0).

## 3. Propriétaires

Un seul agent écrit dans un fichier pendant une tâche, et deux lots parallèles n'écrivent jamais dans le même fichier
(règle 7 d'ADR-0010, spec 003 § 6.2). La colonne « Lots » liste, dans l'ordre, les seuls lots autorisés à écrire ;
un fichier non attribué à un lot reste au lot de création (L0 ou R0). Après le dernier lot listé, toute modification
est une demande à l'orchestrateur, qui l'attribue à un lot.

Les renvois **(W-1)** à **(W-4)**, **(W-7)**, **(W-8)**, **(W-a)** et **(W-b)** des §§ 2 à 4 désignent les
amendements des plans [U1](plan-u1.md) (W-1, W-2), [U2](plan-u2.md) (W-3, W-4), [U3](plan-u3.md) (W-7, W-8) et
[R3](plan-r3.md) (W-a, W-b), § 3.3 de chaque plan, insérés à la clôture du lot ; ils sont distincts des points
ouverts W-1 à W-6 du § 6.

| Crate / dossier | Propriétaire | Lots (ordre) et fichiers | Lecture seule pour |
|---|---|---|---|
| fichiers racine | render-dev | L0 (tout) ; T-E2 : `[profile.*]` de `Cargo.toml` et éditeur de liens dans `.cargo/config.toml` (sans option de génération flottante) | tous |
| `coords` | render-dev | R0 | P7, R*, U1 |
| `sim` | physics-dev | P1 ; P3 (`testmass/`) ; P6 (`collision.rs`) ; P7 (`kepler.rs`) | `lab` |
| `procgen` | physics-dev | P1, P7 | — |
| `model` | physics-dev | P7 ; **U2p (`provenance.rs`, `tests/store_and_provenance.rs`, ADR-0024)** (W-4) ; **U3p (`state_vector.rs` : `SelectedState::local`, A-24)** (W-8) | U* |
| `events` | physics-dev | P5 | U3 |
| `content` | physics-dev | **U2p (`events/modify.rs` : `rule: None`, W-4)** ; P7 (`categories/`, `events/set_fidelity.rs`) ; P5 (`events/{modify,remove}.rs`) ; P6 (`events/{spawn,impact}.rs`, `impact/`, `stellar.rs`) ; `builtin.rs`, `categories/mod.rs`, `events/mod.rs` : P7 puis P5 puis P6 (chaîne séquentielle), une ligne d'enregistrement ajoutée par catégorie ou par type | — |
| `data` (sauf `stars.rs`) + `tools/data/` + `data/{bodies,ephemeris,testmasses}/` | physics-dev | P2 | — |
| `data/src/stars.rs`, `data/src/stars/{binary,colour}.rs`, `data/tests/stars_catalogue.rs` et ses fixtures `stars-reference.{bin,expected.json}`, `data/stars/`, `tools/data/{stars,starformat}.py`, `tools/data/tests/test_stars.py` | render-dev | R3 (W-a) ; **à la livraison aussi `data/Cargo.toml` (`libm`, W-b), `tools/data/cli.py` (sous-commandes `stars`, `stars-dump`) et `tools/data/README.md`, fichiers de P2, et `data/scenarios/demo-meteor-moon.pandora.json` (empreinte de `sources.json` recalculée)** | — |
| `data/sources.json`, `assets/LICENSES.md` | orchestrateur, **rédacteur unique** : premier contenu de `sources.json` écrit avant le démarrage de P2 depuis les sources d'A1 ; ensuite les lots proposent leurs entrées dans leur retour ; W1 met en forme `LICENSES.md` | — | tous |
| `scenario` | physics-dev | P8 | — |
| `world` | physics-dev | P7 (`world.rs`, `region/{mod,analytic,frozen}.rs`, `frame_state.rs`) ; P3 (`region/nbody.rs`) ; P4 (`time.rs`, `snapshots.rs`, `host.rs`) ; P5, P6, P8 (`world.rs`) ; **U2p (`world_events.rs`, `world_massive.rs` ; ADR-0024) et, à la livraison d'U2, `error.rs`, `host.rs`, `time_travel.rs` (`JumpDropsChanges { loss, target_tdb_s }`, D57)** (W-4) ; **U3p (`host.rs`, `world_events.rs`, `world.rs`, `lib.rs` : `EventsView`, `HostHandle::events`, clé `world-jump-changes-dropped`, A-23 à A-25 ; tests `u3p_events_view.rs` et `p5a_event_journal.rs`)** (W-8) | — |
| `sim-cli` | physics-dev | P1 (+ sous-commandes des lots P suivants) | — |
| `render` | render-dev | R0 (tout, dont `submit.rs` et `profiling.rs` : zones Tracy « notre code » / « wgpu » / « pilote » posées vides autour de l'enregistrement, de la soumission et de la présentation) ; T-E1 (`planet/`, `frame_graph.rs` : remplit les zones depuis ses fichiers, sans éditer `submit.rs`) ; T-E4 (`device.rs`) ; R1 (`planet/`, `rings/`, `points/`, `markers/`, `frame.rs`) ; R2 (`atmosphere/`, `tonemap/`) ; R3 (`stars/{mod,color,propagation}.rs`, `shaders/stars/` ; **à la livraison aussi `device.rs` (`HDR_FORMAT`, `FLOAT32_BLENDABLE`, ADR-0026), `frame.rs` (`StarDraw`, `RenderFrame::t_tdb_s`), `frame_graph.rs`, `pass.rs`, `photometry.rs`, `submit.rs` (`set_stars(origin, …)`), `tonemap/mod.rs` et `shaders/tonemap/bloom.wgsl` (première réduction par `textureLoad`), les tests GPU de `planet/` et de `tests/` (littéraux `RenderFrame`, relectures f32), `tests/{ca63_star_directions,r3_perf,r3_real_sky_cost,r3_stars}.rs`, `Cargo.toml` (dev : `pandora-data`, W-a)**) ; **à la livraison d'U2 : `markers/mod.rs` (`is_occluded`) et `planet/r1_gpu_tests.rs`, écrits par le lot U2 (revue finale), attribution constatée après coup** | — |
| `win-dialog` | render-dev | R0 | — |
| `app` | render-dev | L0, R0 (tout) ; T-E3 (`phase_log.rs`) ; T-E4 (`metrics.rs`) ; R1 (`bridge.rs`) ; **U1, ui-dev (`nav_input.rs` et `product_camera.rs` nouveaux, `product.rs`, deux lignes `pub mod` de `lib.rs`)** (W-1) ; **U2, ui-dev (`dispatch.rs`, `product.rs`, `product_ui.rs` nouveau, une ligne `pub mod` de `lib.rs` ; à la livraison aussi `shell.rs` : taille et position de la fenêtre, et `tests/host_state_exact.rs` nouveau)** (W-3) ; **U3, ui-dev (vague 0, U3a seul : `product.rs`, `product_events.rs` nouveau, une ligne `pub mod` de `lib.rs`, `dispatch.rs` ; ensuite `product_events.rs`, `dispatch.rs`, `product_ui.rs` ; tests `u3_contract.rs`, `u3_host_events.rs`, `u3f_report_render.rs`, `u3g_ca45_ui.rs`, `u3g_events_cache.rs`, `u3g_meteor_moon.rs`, `tests/support/mod.rs`)** (W-7) ; **R3, render-dev (`sky.rs` nouveau, une ligne `pub mod` de `lib.rs`, `shell.rs` : appel de `sky::install`, `t_tdb_s` du `RenderFrame`, puis `PANDORA_MEASURE_SIZE` en R3e ; tests `r3_sky.rs`, `ca64_no_fake_galaxy.rs`)** (W-a) | Q0 |
| `lab` | render-dev | L0, R0 | Q0 |
| `navigation` | ui-dev | U1 (tout ; `input.rs`, `zoom_pan.rs`, `search.rs` nouveaux) ; **U2 (`pick.rs`, appel dans `rig.rs`)** (W-2) | — |
| `i18n`, `ui` | ui-dev | **U1g (bouchon D69 : `i18n/src/catalog.rs`, `ui/src/ui.rs`, remplacé par U2)** ; U2, U3, U4. **U2 (W-3)** : `i18n` enregistre aussi les clés de `world` et `app` (`keys/world.rs`, `locales/*/errors-world.ftl`) et crée `keys/{time,bodies}.rs`, `locales/*/{errors-time,bodies}.ftl` ; `ui` crée `names.rs`, `panels/notices.rs`, `tests/{support,kit}/mod.rs`. **U3 (W-7)** : `i18n` remplit `keys/{events,impact}.rs`, ajoute ses clés à `keys/{ui,world}.rs` et aux `locales/*/{errors-events,impact,main,errors-world}.ftl`, crée `tests/u3_event_keys.rs` ; `ui` crée les fichiers U3 du § 2, `tests/support/events.rs` et les tests `u3*`, `ca40_journal`, `ca44_report`, modifie `ui.rs`, `lib.rs`, `command.rs`, `format.rs` (A-26), `panels/{events,impact_report,inspector,notices,time}.rs`. Les constructions de `SelectedState` des tests (`ui/tests/support/mod.rs`, `ui/tests/ca53_badges.rs`, module de test de `app/src/product_ui.rs`) ont reçu la ligne `local` d'U3p (W-8) | — |
| `data/scenarios/` | ui-dev | U4 | — |
| `assets/textures/` | render-dev | R1, R2 | — |
| `tools/harness/`, `tools/package/` | qa-engineer | Q0 (+ `package` avant Q2) | — |

Règles de couture entre chaînes parallèles (chaîne R et chaîne U se recoupent après R1) :

- `app` est câblé **entièrement** en R0 sur les stubs du contrat : `render::probe_adapter` puis `win_dialog::show`,
  `world::host::spawn`, `navigation::CameraRig::update`, `ui::Ui::frame`, `phase_log` et `metrics` (appels posés en
  R0, corps remplis en T-E3 et T-E4), et `dispatch.rs` traite **toutes** les variantes de `ui::UiCommand` définies
  en L0. Les lots U ne modifient pas `app`, **sauf U1 pour la traduction des entrées et le branchement de la caméra**
  (W-1 : `nav_input.rs`, `product_camera.rs`, `product.rs`, `lib.rs`) **et U2 pour les commandes du temps et la vue
  de l'interface** (W-3 : `dispatch.rs`, `product.rs`, `product_ui.rs`, `lib.rs`, puis `shell.rs`) **et U3 pour les
  événements** (W-7 : couture en vague 0, U3a seul dans `product.rs` et `lib.rs` ; ensuite `product_events.rs`,
  `dispatch.rs`, `product_ui.rs`) ; une variante nouvelle de `UiCommand` est une demande à l'orchestrateur
  (`JumpUtcConfirmed`, A-4, acceptée le 2026-11-14 ; `SubmitNow`, A-20, acceptée le 2026-11-15).
- Couture U3 / R3 (tenue, vérifiée par `git log 51ac485..4fd26e8`) : `product.rs` n'a été modifié que par U3a ; après
  sa fusion, `lib.rs`, `shell.rs` et `bridge.rs` passaient à R3, qui n'a touché que `lib.rs` (une ligne) et `shell.rs` ;
  `bridge.rs` n'a pas été modifié. R3 n'a touché ni `ui` ni `i18n`.
- Fichiers racine en U3 et R3 : `.config/nextest.toml` (tests temps réel `ef19_…`, `a_created_body_appears_in_the_journal_and_can_be_cancelled`, `u3g_meteor_on_the_moon_from_the_form_to_the_report` isolés) ; `Cargo.lock` (arêtes `data → libm`, `render → data` en dev, aucun crate externe nouveau) ; `lab/tests/workspace_graph.rs` (W-a, W-b).
- Fichiers racine en U2 (W-3) : `Cargo.toml` et `Cargo.lock` par U2e (dépendances d'`ui`) ; `.config/nextest.toml`
  (test temps réel `at_one_second_per_second_the_selected_state_is_exact` isolé) et `lab/tests/workspace_graph.rs`
  (dépendances d'`ui`) par le lot U2.
- Les lots P publient vers le rendu par `world::FrameState` uniquement (contrat figé en L0) ; `bridge.rs` (R1) le
  traduit en `render::RenderFrame`.

## 4. Dépendances autorisées

Internes (ligne → peut dépendre de) ; toute arête absente est interdite (vérifiée par `cargo tree` en L0) :

| Crate | Crates internes autorisés | Externes (déclarés en L0) |
|---|---|---|
| `coords` | — | `glam` (fonctionnalité `serde`), `serde` |
| `sim` | — | `libm`, `rayon`, `sha2` |
| `procgen` | — | `sha2` |
| `model` | `coords` | `serde` (fonctionnalité `rc`, pour `Arc<…>`) |
| `events` | `model` | `serde`, `serde_json` |
| `content` | `model`, `events`, `sim` (pour `det_math`, `kepler`) | `serde`, `serde_json` |
| `data` | `model`, `coords` | `serde`, `serde_json`, `sha2`, `libm` (R3, W-b : sinus et cosinus de `StarRecord::direction_icrf_at`, D3) |
| `scenario` | `model`, `events`, `coords` (`ViewState.camera` est un `UniversePos` ; `FileDigest` est dans `model`) | `serde`, `serde_json`, `sha2` |
| `world` | `sim`, `model`, `events`, `data`, `scenario`, `coords` ; `procgen`, `content` en dev-dependencies (tests ENF-22, ENF-23) | `glam`, `rayon`, `sha2`, `serde_json` |
| `sim-cli` | `sim`, `procgen`, `world`, `content`, `data`, `scenario` | `clap`, `serde_json`, `sha2` |
| `render` | `coords` ; dev : `data` (R3, W-a : catalogue réel pour CA-63 et les captures ; jamais une dépendance normale) | `wgpu`, `winit` (type de fenêtre), `glam`, `bytemuck`, `ash` (trappe), `ktx2`, `pollster`, `log`, `egui`, `egui-wgpu` ; optionnel : `tracy-client` (`profiling`) ; dev : `naga`, `png` (décodage des références CA-60, déjà dans le graphe via egui ; 2026-11-04) |
| `win-dialog` | — | `windows-sys` 0.52 (fonctionnalités `Win32_Foundation`, `Win32_UI_WindowsAndMessaging`) |
| `navigation` | `coords`, `model` | `glam` |
| `i18n` | — | `fluent-bundle`, `unic-langid` |
| `ui` | `model`, `events`, `data`, `navigation`, `i18n` | `egui`, `serde_json`, `egui_commonmark` 0.25 (`default-features = false`, `pulldown_cmark` ; crédits EF-34, U2, W-3) ; dev : `egui_kittest` =0.36.2 (`default-features = false` ; tests d'interface sans fenêtre ni GPU, U2, W-3) |
| `app` | tous sauf `sim-cli`, `lab` (`procgen` depuis E2.1, surfaces générées, EF-54) | `winit`, `egui-winit`, `clap`, `log`, `serde_json` ; optionnel : `tracy-client` (`profiling`) |
| `lab` | `app` (ré-exporte `FrameState`, `ObjectSample`, `ObjectId`, `CategoryId`, `RenderHint`), `render`, `coords`, `sim` (`runner`, `State`) | `clap`, `serde_json`, `glam` |

Externes nouveaux par rapport au prototype, à vérifier par L0 (version, licence avec `cargo deny`) : `fluent-bundle`,
`unic-langid` (ADR-0016), `ktx2` (Apache-2.0 selon le catalogue, D34), `tracy-client` (0.19.0 du 2026-08-25,
MIT / Apache-2.0 selon crates.io, consulté le 2026-10-20). `windows-sys` 0.52.0 est déjà dans l'arbre du prototype
(dépendance de `winit` 0.30.13, qui active `Win32_UI_WindowsAndMessaging` en 0.30.12 ; même liste en 0.30.13 **NON
VÉRIFIÉ**) : pas de crate nouveau. Le décodage zstd éventuel des KTX2 est choisi par R1 (demande à l'orchestrateur).

`#![forbid(unsafe_code)]` dans tous les crates sauf : `render` (`#![deny(unsafe_code)]`, `#[allow]` sur le seul module
`hal_trap`) et `win-dialog` (enveloppe FFI au sens de D33, un appel `MessageBoxW`). Cette seconde exception étend la
liste de la règle 5 d'ADR-0010 : elle exige la validation du `reviewer` en R0 (CA-03).

## 5. Dossier portable (D37) et emplacements à l'exécution

```text
Pandora-<version>/                 (zip ; lancé par double clic sur pandora.exe)
├─ pandora.exe                     (seul binaire livré ; ni pandora-lab ni pandora-sim)
├─ data/                           copie de data/ du dépôt, lecture seule
├─ assets/                         copie d'assets/ (textures, LICENSES.md)
└─ user/                           créé au premier lancement
   ├─ scenarios/                   sauvegardes EF-31 (*.pandora.json)
   └─ logs/                        journal de phase (CA-13), sorties --metrics par défaut
```

Résolution de la racine (`app::paths`, testée) :

1. `--root <dir>` si fourni ;
2. sinon le dossier de l'exécutable s'il contient `data/sources.json` (forme portable) ;
3. sinon ses ancêtres, 4 niveaux au plus (forme `cargo run` : `target/<profil>/` → racine du dépôt) ;
4. sinon : boîte de dialogue FR/EN `win_dialog::show` « données introuvables » (l'exécutable n'a pas de console) et sortie propre (code non nul).

`user/` est créé à côté de l'exécutable ; s'il n'est pas inscriptible, repli sur `%LOCALAPPDATA%\Pandora\user`
avec un message. Aucune écriture dans `data/` ni `assets/`. Écriture des fichiers utilisateur atomique (fichier
temporaire puis renommage).

Construction : `tools/package/make_portable.py` (qa-engineer) compile `pandora` en release `--locked` **sans**
`--features profiling` (et vérifie par `cargo tree -e features -p pandora-app` l'absence de `tracy-client`), copie
`data/` et `assets/`, vérifie que chaque fichier copié a une entrée dans `assets/LICENSES.md` (CA-04), produit le zip.
ENF-03 et ENF-18 (CA-81, CA-86) se mesurent sur ce dossier.

## 6. Points ouverts

| # | Point | Proposition | Qui |
|---|---|---|---|
| W-1 | Lot propriétaire de `tools/package/` absent de la spec 003 (nécessaire à CA-81, CA-86) | Rattacher à Q0 ou ajouter un lot Q1 de 0,5 j avant Q2 | orchestrateur, product-owner |
| W-2 | Gros assets dans git (Terre ≥ 21 600 px en BC7 ≈ 311 Mo, D39) | Ne pas versionner les KTX2 générés : script `tools/` + empreintes SHA-256 versionnés, originaux téléchargés une fois ; à trancher en R1 | render-dev, orchestrateur |
| W-3 | `assets/LICENSES.md` et `data/sources.json` alimentés par plusieurs lots parallèles (P2, R1, R3, A1) | Tranché (m9) : rédacteur unique = orchestrateur au commit de chaque lot ; W1 met en forme `LICENSES.md` | orchestrateur |
| W-4 | CA-12 et le second binaire `pandora-lab` | Mesurer `cargo build -p pandora-app --bin pandora` ; `lab` hors de la mesure | qa-engineer (Q0), render-dev (T-E2) |
| W-5 | EF-34b : `RenderError::DriverTooOld` n'est jamais produit (`device.rs` : déclaré, clé `render-driver-too-old`, testé en isolation seulement), faute de version minimale de pilote Vulkan fixée. Une boîte de dialogue « pilote trop ancien » est donc inatteignable ; seul « adaptateur incompatible » l'est. | Fixer le minimum (par fabricant, depuis `AdapterInfo::{vendor_id, driver, driver_info}`) à partir de la machine de référence et des fonctionnalités exigées (timestamps), puis produire l'erreur dans `probe_adapter` ; sinon retirer la variante. À consigner avant CA-66 (non-régression EF-34b). | orchestrateur (valeur), render-dev (code) |
| W-6 | **Résolu en T-E1** : `bodies.rs` utilise `sim::runner` (start, set_target_tdb_s, sample_into), bornage réel reporté ([contrat-api-e1.1.md](contrat-api-e1.1.md), § `pandora-app` et `pandora-lab`) | Mesures `path`/`jitter` antérieures à T-E1 « non comparables à CA-20 » | render-dev (T-E1) |
