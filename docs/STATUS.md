# Statut du projet

_Mis à jour : 2026-11-04 (lot P4b)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` depuis `main` (poussée sur `origin` le 2026-11-04, non fusionnée).
Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`.

## Cap

- Pandora devient un simulateur d'univers natif type SpaceEngine + événements et conséquences, création de
  planètes et d'étoiles, environnements, vie et civilisations (U-01 à U-11, C-01 à C-05 :
  `docs/00-cadrage/brief-v2-univers.md`).
- D22 pivot natif (web abandonné) ; D23 moteur maison ; D36 Rust + wgpu (ADR-0010) ; D24 ordre : (1) système
  solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie.
- D25 « spawn » = emplacement d'apparition. D26 60 fps défaut, « ultra » ≥ 30 fps. D27 création hors lois
  autorisée, marquée « hors domaine ».
- 0 €, assets libres, code privé, pas de deadline, qualité avant délai (D10). Machine de référence : PC owner (D18,
  Ryzen 5 5500, RX 6700, écran 165 Hz).

## Fait (E1.1, commité)

- A0 (ADR 0011-0018, D41), A1 (Soleil, étoiles Gaia/Hipparcos, TOL-38 à 40), Q0 (harnais `tools/`), L0 (squelette).
- P1 moteur N-corps : CA-20, CA-28, **CA-23 PASS** (6/1 = 3,71, D7 identique 1/2/3/6 fils).
- P2 + P2b données : 14 corps, éphémérides 1976-2076, échantillon 18 masses-tests en binaire f64 (ADR-0019, D47).
- P7 modèle d'objets (CA-50 à 54 noyau).
- T-E1 **CA-10 PASS** (D45) et **CA-11 PASS** ; T-E2 **CA-12 / CA-01 PASS** ; T-E3 **CA-13 clos** (D44) ;
  T-E4b **CA-14 PASS** (D46, acquisition tardive, ≈ 200 fps) ; CA-67 clos ; R0 rendu de base.
- **P3 + R1** (commit unique, 2026-11-03 : fichiers de `crates/app` partagés, vérifiés ensemble) :
  - P3 : `NBodyRegion` + masses-tests à pas découplé (ADR-0009), CA-26 sur l'échantillon (TOL-35 ≤ 1,1 m / 100 ans),
    index v3 avec paramètres A (1P, 2P, Apophis exigés). Revues : complète Opus, physique, deux passes Sonnet.
  - R1 : 14 corps texturés KTX2 BC7 hors git (D48, D49, `tools/textures/`), anneaux, points des masses-tests,
    marqueurs en passe overlay, orientation IAU Vesta/Cérès (pck00011). Revue complète Opus + passe Sonnet.
  - Preuves : nextest 687/687, clippy ×2, fmt, tools 199 OK. Captures `measurements/r1/shots/` (hors git).

## Reprise sur un autre PC (2026-11-05)

- `git fetch && git switch feat/e1.1-systeme-solaire && git pull`. Prérequis : `cargo install cargo-nextest cargo-deny --locked`, Python 3.12.
- **Hors git, à refaire localement** : textures (`tools/textures/README.md` : `download --record` puis `build` → `assets/textures/*.ktx2` ; sans elles les tests GPU texturés sont ignorés, et CA-60 exige les mêmes KTX2 pour un écart nul) ; jeu complet des masses-tests (`data/testmasses/full/`, ADR-0019) et `.cache/sb441-n16.bsp` (contrôle à 27 corps) ; l'échantillon versionné suffit aux tests.
- **Jeu complet, cache `.cache/horizons/` et SPK sur le PC principal** : les copier plutôt que relancer l'extraction (un cache vide obtiendrait 2P `K273/26`, le manifeste ne correspondrait plus).
- Les références CA-60 ont été mesurées sur RX 6700 : sur un autre GPU ou pilote, un échec de `ca60_image_diff` n'est pas forcément une régression (re-référencer seulement après revue des images).
- **Prochaine étape proposée** : P5 (physics-dev).

## En cours / prochaines étapes

- **Lot P5 découpé** (physics-dev) : P5a noyau événements sur masses-tests ; P5b corps massifs (modèle livré : `docs/physics/evenements-corps-massifs.md`, TOL-49 à 53, D56 à D58 ; orchestrateur : refus sous 1 kg, refus d'un recouvrement avant P6 ; à lever avant la fixture T9 : ε de REBOUND 5.2.2 ; sondes astrophysicist à verser dans `tools/physics-lab/`) ; P5c lois de rayon et étoiles (EF-17 à EF-19 restent dans P5, en-tête de `stellar.rs` à corriger) ; P5d `set-fidelity`, hôte, app. ADR-0021 et ADR-0022 acceptés (D53 à D55). `Jump` sur système modifié : avertissement et confirmation, repart de Horizons (D57, clé `world-jump-drops-runtime-objects`). P5a commité : nextest 853/853 (14 ignorés), clippy ×2, fmt ; revues Opus, astrophysicist, Sonnet ×2 : plus de bloquant. Cancel sur `full/`, plage 1976-2076 : 100 ans 24,4 s à 6 fils, 59,5 s à 1 fil, pire 1,43 an/s (`measurements/p5/cancel-campagne-1976`). `HostCommand::Submit` reste indisponible avant la détection de contacts de P6. Omissions de `publish` remontées par notice dédupliquée (`log::warn!` non câblé : `pandora-world` ne dépend pas de `log`, décision orchestrateur : la notice suffit). À faire pour P5b : recouvrement sphère contre sphère ; ouverts pour P5d : objet retiré absent des images antérieures, classe `Region` ; clés i18n P5a à enregistrer (U2).
- **CA-26 clos sur `full/` (2026-11-04, D59, D60)** : référence à 27 corps, 3 228 768 propagations, 1 écart signalé (137052, paire JD 2458301,5 à 2458666,5, 1,33 km pour 1,23 km, cause non établie) ; produit contre référence : médiane 0,0167 km, p99 0,353, p99,9 1,530, max 64,10 km. À + 1 an depuis T0 dérivé : p99 2,03 et p99,9 7,2 km au-dessus des seuils d'information `TOL-40b`, non bloquant, annoncé dans `docs/physics/precision-annoncee.md`. Produit à 14 corps, bit-identique ; recalage réservé au contrôle. R3 fait (6 objets, `DIRECT_BACK_LEG`). Commande : `cargo nextest run -p pandora-world --locked --release --run-ignored only -E 'test(closure_holds)'`. À reprendre à CA-80 : les 13 perturbateurs (≥ 1,2 an/s avec ENF-01). Suivi : `TOL-39` (b) à appliquer sur l'écart brut (test et seuil, décision orchestrateur) ; test unitaire de `is_signalled`. `Jump` sur `full/` : construction 0,31 s, saut pire 0,37 s. Défaut à mesurer à CA-80 : `time.rs:377` borne l'instant présenté à la plage, pas au dernier instant publié (32 % d'images au pire sous CPU saturé). 150 objets re-résolus par JPL : jeu figé, mise à jour par lot.
- Tests sensibles à la charge : exécutés seuls (`.config/nextest.toml`).
- Amélioration future (D55) : promotion d'une masse-test en corps massif à partir de 10¹⁶ kg.

- **P4 commité (2026-11-04)** : temps UTC→TDB, horloge, snapshots, I1 à I5 ; nextest 723/723 sans R2, 745/745 avec ; revue physique (TOL-30 pire écart 8,50 µs / 3 699 dates) et passe Sonnet : 0 bloquant.
- **R2 commité (2026-11-04)**, 3 passes render-dev, revues Opus complète, Sonnet ciblée, astrophysicist ×2. Preuves : nextest 771/771, clippy ×2, fmt, tools OK ; perf limbe 400 km 1080p 406 fps (1 % bas 255), +0,9 % GPU pour D50 (`measurements/r2/perf/`) ; B6 TOL-43 à 45 ; anneaux TOL-46 (résidus C 2,9 %, A 1,3 %, B ≤ 22 %, 0,8 % à 4,5°) et TOL-47. Décision orchestrateur : `mean_luma` des anneaux pris sur la bande BC7 livrée (celle que le GPU échantillonne), pas sur la copie WebP (+3,3 % en C). `AcquireStall` non fatal (journalise et reconfigure après 20 s). Garde du sol non atténué : compteur + `log::error!` (non lu par le produit). Gel de r2-run1 : cause ouverte, à rejouer en produit. **Captures CA-60 validées par l'owner (D51)** ; test de différence d'image `crates/render/tests/ca60_image_diff.rs` livré : **CA-60 clos** (bruit mesuré nul sur 9 rendus par capture, RX 6700 ; seuils MAE ≤ 0,01, p99 ≤ 2 niveaux, ≤ 5e-6 des pixels à plus de 8 niveaux ; détecte ±0,3 EV, atmosphère ou bloom coupés, caméra décalée de 1 px, teinte des anneaux décalée de 1 à 2 %) ; références versionnées (exception `.gitignore`) ; marge entre pilotes ou GPU non mesurée : re-référencer si faux échecs. `HIGHLIGHT_DISPLAY = 1,0` (centile d'exposition) à valider avec les captures. Reportés R3 : pré-exposition adaptative (CA-62 c strict en 8 bits), Soleil ponctuel non atténué derrière le limbe, dépassement transitoire après saut d'EV, phase des anneaux > 6° (Dones 1993 à relire), liseré bleuté des anneaux, nuages et spéculaire océan, aplatissement de Saturne, Soleil à 5772 K.
- **P4b commité (2026-11-04)** : constructeur de production unique (`crates/world/src/solar_build.rs`), partagé par `ProductSource::new` et `jump_to` ; masses-tests dans le monde, `Jump` les reconstruit (refus I5 seulement sans index) et annonce la progression. Preuves : nextest 788/788 (9 ignorés), clippy ×2, fmt. Revues : Opus complète, astrophysicist, Sonnet ciblée : 0 bloquant. Exactitude contre Horizons (fixture figée, 17 objets, 91 cas, 27 dates) : TOL-38 pire 0,171 km / 1 km ; TOL-39 pire 31,9 km / 93,9 km (1P). Échantillon seulement : jeu complet non prouvé. `TOL-48` ajouté (intra-jour, sens avant, 1 km, mesuré 0,58 km). `Object` masses-tests tranché : objet toujours `Real`, état `Real` ou `Derived`.
- **Produit non démarrable** : `content::builtin()` `unimplemented!` (P5/P6).
- **ADR-0020 accepté (D52)** : époque de départ dans `Derived.inputs` (`DerivedInput::SourceState`). Code livré (`DerivedInput`, `SelectedState.state_anchor_tdb_s`), nextest 794/794 (9 ignorés). U2 construit le libellé depuis `SourceState` et `state_anchor_tdb_s`, jamais `World::anchor_tdb_s()` (qui vaut T0).
- Pour U2 : notice utilisateur des dates refusées avant 1972 (`dispatch.rs`, reste dû de CA-30/EF-07) ; clés i18n P4 (`world-rewind-before-anchor`, `world-rewind-to-future`, `world-jump-with-test-masses`, `world-command-unavailable`, `time-invalid-date`, `time-before-leap-table`, `time-invalid-warp`) à enregistrer dans `i18n/src/keys/` et les `.ftl`.
- Suivis P4 pour U2 : refuser (ou documenter) un `Rewind` vers ]date présentée ; instant du monde] (l'affichage avance alors jusqu'à 32 j) ; panneau d'objet vide une image quand le verrou du monde est pris (`host.state_of`, pas de repli sur le cache) ; `world-out-of-range` : afficher la borne UTC (2076-12-30 23:58:50,816 UTC).

1. **Extraction complète terminée (2026-11-04)** : 10 000 masses-tests, 101 années, 114 402 472 octets dans `data/testmasses/full/` (hors git), 19 exclusions, index v3 ; R3 appliqué ; `verify --rust` conforme au manifeste (`tools/data/manifests/testmasses-full.json`), échantillon sous-ensemble bit à bit. Suite de CA-26 : voir D59 ci-dessus.
2. **CA-61 reste ouvert** : banc B4 (métrique perceptuelle, ex. FLIP, licence non vérifiée, seuil à proposer à l'owner)
   inexistant ; décision owner avant Q2. Preuve visuelle Cérès / Pluton (vue dédiée) à ajouter aux captures.
3. Après textures : remesure CA-10 officielle au repos.
4. Mod de suivi de consommation de tokens par agent (D12).

## Reports et suivis

- Avant E3 (galaxie), ADR à écrire par solution-architect : politique de chargement et de niveau de détail selon la caméra, séparée de la physique. Le rendu peut dépendre de la caméra ; la physique non, sauf par événement `set-fidelity` journalisé (ADR-0013, ENF-08). Le coût réel des masses-tests se mesure à CA-80 (question owner, 2026-11-04).

- Clic sur marqueur (EF-11 / CA-65) : U2 (`pick_marker` non câblé).
- render-dev, avant Q3 : écrire `"testMassSet": "Full"|"Sample"` à la racine de run.json.
- P6 : masse-test entrant dans le Soleil non signalée ; refuser une fusion EF-25 sans GM (seul 433 en a un dans l'échantillon).
- Avant P8 : `digests` non consommés (`World` les jette, phrase d'ADR-0019 fausse à ce jour), et éphémérides lues par la dérivation absentes de la liste.
- P5 : test CA-53 `set_state_on_a_derived_test_mass_keeps_the_epoch_and_undo_restores_it` (ADR-0020) ; figer `Derived` à `inputs` vides ; documenter `World::from_parts` (`grid_epoch_tdb_s` = T0 par défaut). U2 : `state_anchor_tdb_s` sans sens pour un objet `Created`.
- P5 : masse-test ajoutée à l'exécution perdue sans notice par `Jump` (refuser ou notifier). P5/P6 : test `TestMass.id() == TEST_MASS_CATEGORY` et construction avec `content::builtin()` (échec `MissingProperty` si propriété requise, `properties` vide).
- U2 : `non_gravitational` non affiché (EF-44). Comète 2P : `K273/24` en cache, `K273/26` chez JPL depuis le 2026-11-03 (22 à 71 678 km, médiane 2 986 km, O-2) : un clone sans cache diverge. Verser au besoin les sondes astrophysicist dans `tools/physics-lab/`.
- P4 : l'hôte refuse `Jump`/`Rewind` hors plage ; `Rewind(t)` = « aller à t ».
- R1 mineurs : anneaux en couleur « straight » filtrée (liseré possible) ; empreinte KTX2 non revérifiée au chargement.
- W-5 : `RenderError::DriverTooOld` jamais produit : version de pilote minimum à fixer.
- Tests instables sous charge : `runner_final_state_is_bit_identical_...` (délai 20 s),
  `gpu_samples_describe_their_own_frame` (1/6), `gpu_samples_stay_aligned_with_gaps_in_frame_indices` (vu une fois). `wait_indefinitely` encore dans `render/tests/gpu_headless.rs`.
- P7 : `message_key` Event/Data/Import/Time `unimplemented!()` ; clés i18n P7 (ui-dev) ; `data/sources.json` :
  gravity-2021-r0, reid-brunthaler-2004 ; écart ADR-0011 (catégorie factice CA-54 testée dans `world`).
- Avant E3 : propagation f, g en variables universelles. Mettre à jour `workspace-e1.1.md` (écarts L0).
- Points ouverts physique : O-3 (diamètre–H–albédo, densité impacteurs), O-5 (rencontres Jupiter), banc ENF-06.
- Hérités : CA-40 relevé agents complet (`agent-metrics.csv`) ; harnais `q4.py::run_q4`, `measure_incremental`.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- CA-12 mesure `cargo build -p pandora-app --bin pandora`. CA-63 : G ≤ 10 gardé, clôture à la mesure ENF-01 (R3).
- Git (owner, 2026-11-04) : l'orchestrateur pousse la branche de travail quand il en a besoin ; la fusion reste soumise au feu vert de l'owner.
- Consommation (owner, 2026-10-19) : 2 agents en parallèle max ; reviewer Sonnet pour les passes ciblées, Opus pour
  la revue complète ; `/clear` seulement sans agent en cours.
- Plugins : rust-analyzer-lsp, context7 ; clangd-lsp inopérant (pas de `clangd.exe` dans le PATH).

## Historique

- Prototype web : `feat/perf-prototype` (`ab5f12b`). Prototype de départage rs / cpp : `feat/proto-departage`,
  étiquette `proto-departage-final` (rapport `proto/results/q4-rapport-final.md`).
- Décisions owner : D50 à D60 (2026-11-04, éclairement du ciel A ; captures CA-60 validées ; ADR-0020 à 0022 ; événements massifs) ; D35-D40 (2026-10-20), D41-D43 (10-21), D44-D46 (10-27), D47-D49 (10-28) ; 2026-11-03 : extraction
  relancée seulement après commit P3.

## En attente owner

- Aucune décision bloquante.
