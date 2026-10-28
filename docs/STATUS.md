# Statut du projet

_Mis à jour : 2026-10-27_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` depuis `main`. A0, A1, L0, Q0 faits ; R0 commité.

## Cap

- Pandora devient un simulateur d'univers natif type SpaceEngine + événements et conséquences, création de
  planètes et d'étoiles, environnements, vie et civilisations. Objectifs U-01 à U-11 et contraintes C-01 à
  C-05 : `docs/00-cadrage/brief-v2-univers.md`.
- D22 : pivot complet ; web abandonné (D01, D02, D03 remplacées, D19 caduque). Prototype web et campagne 2
  arrêtés. Conservés : `docs/physics/` (constantes, IAS15, 1PN, impacts, tolérances, validation),
  conception des événements (ADR-0005 sur le fond), décisions D04–D18 non contredites.
- D23 : moteur maison natif ; comparaison Rust + wgpu vs C++ / Vulkan (étude + prototype) avant ADR.
- D24 : ordre : (1) système solaire natif + événements, (2) création planètes / étoiles, (3) galaxie
  procédurale + exploration, (4) surfaces et environnements, (5) vie et civilisations. Architecture
  pensée pour l'univers dès l'étape 1 (coordonnées hiérarchiques, simulation multi-niveaux, procédural
  déterministe, réel vs généré distingué).
- D25 : « spawn » = emplacement d'apparition d'un objet créé.
- D26 : 60 fps en qualité par défaut, « ultra » ≥ 30 fps. D27 : création hors lois autorisée, marquée « hors domaine ».
- Inchangé : 0 €, assets libres, code privé, pas de deadline, qualité avant délai (D10). Machine de
  référence : PC de l'owner (D18).

## Historique utile (avant pivot)

- Branche `feat/perf-prototype` (dernier commit `ab5f12b`) : prototype web TypeScript, porte physique
  90/90, IAS15 + masses-tests en pas découplés (ADR-0009). Réutilisable comme référence d'algorithmes et
  jeux de tests physiques à porter.

## Fait (avant E1.1)

- Recadrage v2 (`docs/00-cadrage/`), étude de plateforme (`docs/architecture/etude-plateforme-native.md`).
- Prototype de départage rs / cpp (spec 002) clos : Q2 à Q4 sans FAIL de code ; égalité indicative 80 / 84 ;
  rapport `proto/results/q4-rapport-final.md`. Code sur `feat/proto-departage`, étiquette `proto-departage-final`
  (poussée) ; prototype web sur `feat/perf-prototype` (poussée). `main` à jour des documents (D40).
- Décisions owner du 2026-10-20 : D35 (CA-26), D36 (Rust + wgpu, ADR-0010), D37 (dossier portable), D38 (exposition
  automatique physique), D39 (Terre à 400 km), D40 (clôture du prototype).

## En cours

- **P1 commité** (revue complète Opus + passe ciblée Sonnet + revue physique astrophysicist acceptées) : nextest 418/418, CA-20 et CA-28 tenus, hachage D7 identique 1/2/3/6 fils. **CA-23 PASS** (2026-10-27, au repos, `271fbb7`) : accélération 6/1 = 3,71 (médianes 22,23 s / 5,99 s, rounds 3,65 à 3,91), hachage D7 identique 1/2/3/6 fils ; Ryzen 5 5500 (6 c / 12 t), marge ≈ 24 %, dépendant de la machine (`measurements/ca23/`). Règles du primaire 1PN (corps 0) consignées dans `docs/physics/modele-dynamique.md` pour P3, P6, P7, EF-20, EF-31. Après T-E3 : exemption D5 de `sim-cli/src/bench_cmd.rs` dans `lab/tests/static_rules.rs` ; T-E1 adapte `bodies.rs` à `runner::start` + `set_target_tdb_s` + `sample_into`. Mineurs reportés : égalité stricte scène/fixture T0 et appariement par identifiant dans `horizons.rs`.
- **T-E3 commité** (CA-13 clos par D44) : rapport `measurements/t-e3/rapport-ca13.md`, 50/50 runs sans arrêt, chien de garde en `abort` direct, `phase.log` par run ; revue complète Opus + passe ciblée Sonnet acceptées ; nextest 419/419. Reportés (mineurs) : `wait_indefinitely` encore dans `render/tests/gpu_headless.rs`, dossiers `tests/` hors de la règle statique, constante `WATCHDOG_EXIT_CODE_WINDOWS` non vérifiée par un test, test `gpu_samples_describe_their_own_frame` instable 1 fois sur 6 (suite R0). `target-te3/` (3,5 Go) supprimable.
- Projet déplacé sur `D:\Projects\Pandora` (fait, rebuild et tests OK, `.vscode/settings.json` corrigé).
- R0 commité après revue complète (Opus) et revue ciblée des corrections (Sonnet), nextest 294/294. `win-dialog`
  (2ᵉ `unsafe`, D33) validé ; lignes `i18n` acceptées (à signaler à ui-dev). Contrat et workspace en rév. 3
  (points ouverts W-5, W-6). Mesures dans `measurements/r0/` (résumés versionnés, brut local).
- CA-67 clos : 3 runs debug `--validation` sur `de740cd` (arbre propre), harnais `ca67` tout PASS ; jitter 0,0000 px,
  zfight 0 px bleu (origine et 10²⁶ m), 0 erreur / 0 avertissement de validation.
- Test instable sous charge : `sim::runner runner_final_state_is_bit_identical_to_a_free_integrator_after_the_same_steps` (`wait_until`, délai 20 s) a échoué pendant une compilation parallèle ; seul : 0,1 s. Délai à revoir.
- Suivi P4 : l'hôte doit refuser `Jump`/`Rewind` hors plage et `Rewind(t)` = « aller à t » (hypothèse de `product.rs`).
- fps : 4 runs identiques (RX 6700, 1920×1080, 0 frame sautée) : path 166 fps immediate / 138 fifo, jitter 87,
  zfight 68 (relecture GPU synchrone). Variation confirmée sur jitter (6154 puis 11297 frames en 60 s, même config) ; fréquence écran à confirmer (144 Hz ?).
- À suivre : `RenderError::DriverTooOld` jamais produit (W-5) : version de pilote minimum à fixer par l'orchestrateur
  avant R1, sur proposition de render-dev.

## Fait (E1.1)

- T-E2 et CA-12 / CA-01 PASS (2026-10-27, au repos, clone neuf `52cdec1`) : rebuild incrémental médianes 2,8 s (commentaire) / 3,0 s (instruction) sur 3 séries, seuil 15 s ; nextest à froid 140 s ×3 (seuil 300 s), clippy et fmt propres ; aucun réglage de profil (`rust-lld` en réserve, ≈ −0,3 s). `measurements/t-e2/`.

- EF-09b et CA-70 alignés sur D39 ; spec 003 acceptée (`ee5dd85`).
- A0 : arborescence (16 crates + `win-dialog`), contrat d'API, ADR-0011 à 0018 (`a77b1f9`), acceptés (D41).
- A1 : Soleil (R0 GRAVITY 2021, M_V 4,81), étoiles Gaia DR3 G ≤ 10 + Hipparcos (bande V, J2016,0), 10⁴
  masses-tests, TOL-38 à TOL-40, `dt_max` dans l'état de reprise (`fa4da8b`).
- Q0 : harnais `tools/` et dossier portable, 86 tests (`9529451`).
- L0 : squelette 17 crates, tests de graphe, règles D1–D7, garde FMA (`ac4f38e`).
- Décisions owner du 2026-10-21 : D41 (ADR 0011–0018), D42 (T0 1976–2076), D43 (époques masses-tests, ≈ 86 Mo).

## Prochaines étapes

- **En cours (2026-10-28, en parallèle)** : **P3** livré (physics-dev : `NBodyRegion` + masses-tests à pas découplé ADR-0009 ; CA-26 démontré sur l'échantillon : TOL-35 ≤ 1,1 m sur 100 ans, EF-03 bit-identique, D7 identique 1/2/4/7 fils, fermeture § 3.4 ≤ 0,80 km ; 10⁴ masses-tests 0,31 s/an à k = 6 ; nextest 664/664 ; non commité) : revue complète faite (prêt ; 2 majeurs latents : snapshot/hard_sync après événement sur masse-test, `locals` absent du snapshot) : corrections en cours, puis revue physique. Construction des `Object` masses-tests : non attribuée (R1 n'en a pas besoin ; à trancher avant P4/P5). et **R1** (render-dev, étape 2 livrée : matériaux IAU, tuiles, anneaux, points, marqueurs, échelle, bridge, `solar_system_origin()`, `testMassSet` ; en cours : textures D48/D49, marqueurs hors passe planètes, BC ; 14 corps texturés, anneaux, masses-tests affichées, marqueurs EF-11, bascule d'échelle EF-12, CA-61/CA-65 ; d'abord un plan des textures pour décision owner sur sources, licences et stockage de la texture Terre ≈ 311 Mo ; aussi `product.rs` → `solar_system_origin()` et `testMassSet` dans run.json).

1. **T-E1 commité** (revue complète Opus + passe ciblée Sonnet acceptées ; nextest 517/517 ; indicatif : passe planètes 0,036-0,040 ms à 10⁷ m, ≤ 0,006 ms ≥ 10¹² m, CPU actif ≈ 0,17-0,3 ms, attribution CA-11 frame par frame 97,1 % ; W-6 résolu, `clamped` réel). Mesure officielle au repos (2026-10-27, `measurements/t-e1/official/`) : **CA-11 PASS** (CPU actif médiane 0,153-0,156 ms, p99 0,226-0,262 ms, base B 0,156 ms ; Tracy 97,1 % attribué, 5 frames / 19 975 < 90 %) ; **CA-10 PASS après D45** (seuil sur ≥ 10⁸ m ; décade 10⁷ consignée) (0,0556-0,0558 ms sur 3 runs pour 0,05 ; 10⁸ : 0,037 ; ≥ 10¹² : 0,0064 ; la mesure indicative sous-estimait de 40 %). Analyse render-dev (`measurements/t-e1/notes.md`, fin) : à 10⁷ m ≈ 0,052 ms = horodatages 0,0065 + coût fixe d'une passe ouverte 0,014 + latence d'un dessin 0,0075 + pixels de la Terre 0,018 ; `LoadOp::Clear` aggrave (0,064) ; 0,045 inatteignable sans changer la mesure. Tranché : CA-10 sur [10⁷ ; 10²⁶[ ; « pilote » = present seul ; trou ≈ 3 % (pont `bridge` et bilan de `shell.rs` sans zone, à zoner en R1) ; marge 10⁷ ≈ 20 % : levier `LoadOp::Clear` à décider avant R1 ; précision f32 près de la surface à surveiller en R1; **P7 commité** (CA-50 à CA-54 volet noyau ; revue complète Opus, revue physique astrophysicist et passe ciblée Sonnet acceptées ; TOL-41 relative et TOL-42 dans `tolerances.md` ; Kepler encadré par bissection ; GM d'orbite = GM primaire + GM objet ; MRU au barycentre fixé à la construction ; 216/216 sur model/world/sim/procgen/i18n). Avant E3 : propagation f, g en variables universelles. **T-E4 commité** (revue complète Opus ; nextest 520/520) : écran 165 Hz (`displayRefreshHz`, lu par `analyze`), mode demandé/obtenu, repli journalisé dès la création du Renderer (testé avec `--present mailbox` : surface = Immediate, Fifo, FifoRelaxed). **CA-14 FAIL** (`drawcalls` immediate : médiane 150-173 fps, moyenne 144-164, seuil 181,5) : cause attribuée = CPU de soumission ≈ 4,8 ms (81 %) + attente d'acquisition swapchain ≈ 0,85 ms moyenne (25 % des frames > 1 ms, recouvrable par du travail CPU) ; latence 1-4, mailbox (indisponible), fifo, plein écran sans bordure (+3 fps) testés ; plein écran exclusif échoue à l'init (device perdu). **T-E4b** (D46, acquisition tardive : scène enregistrée avant `get_current_texture`, une seule soumission) : **CA-14 PASS** au repos, `drawcalls` immediate 197,5-202,9 fps médian (base entrelacée 167-188), attente 0,78 → 0,36 ms, CPU inchangé ; CA-10/CA-11 sans régression (`path` CPU actif +0,03 ms, sous 1,2 × B) ; soumettre la scène avant l'acquisition est plus lent (pilote AMD) ; `measurements/t-e4b/summary.md` ; commité après revue complète Opus. Pour R1 : chemin de frame sautée de `Renderer::render` non couvert de bout en bout ; une frame sautée paie l'enregistrement complet de la scène (acquérir d'abord après un saut) ; `run.json` sans horodatage de départ. Piste : −0,3 ms CPU dans `geometry.rs` (R1).
   Suivis P7 : P3 remplace `solar_nbody_region` (convention « local = rang dans `RegionBuild.bodies` ») et `app/product.rs` doit passer `model::galactic::solar_system_origin()` au lieu de `UniversePos::ORIGIN` (origine = Sgr A*, ADR-0013) ; P2 : primaire en tête de `InitialConditions.objects` (clé explicite à trancher) ; ui-dev : clés i18n P7 dans `keys/{model,world}.rs` ; `message_key` Event/Data/Import/Time encore `unimplemented!()` ; `data/sources.json` : gravity-2021-r0, reid-brunthaler-2004. U2 : message `world-out-of-range` trompeur pour un retour en arrière. Écart ADR-0011 : catégorie factice CA-54 testée dans `world` (ADR : `content`).
   Mettre à jour `workspace-e1.1.md` (écarts L0 : `error.rs`, i18n un `.ftl` par producteur, sous-commandes `sim-cli`, `DeviceState`).
2. **P2 commité** (revue complète Opus, revue physique astrophysicist, passe ciblée Sonnet acceptées ; nextest 560/560, tools 120) : `data/bodies/bodies.json` (14 corps, GM header.440, sources 8-11), `data/ephemeris/` 1976-2076 quotidien (63 Mo, JSON versionné, ADR-0004), échantillon de 18 masses-tests en JSON (recette § 3.6 en jambes avant/arrière : Apophis 0 m en jambe avant, ≤ 31 m en arrière), O-2 fermé, O-4 mesuré. **P2b commité** (ADR-0019, revue complète Opus : 200 000 mutations sans panique ; nextest 582/582, tools 156) : échantillon binaire (287 Ko, identique au bit près), chargeur validé (années 1976-2076 canoniques, double SHA-256, plafond 32 Mio), repli `Sample` `#[must_use]`, renommage full.tmp → full sûr (full.old restauré), `verify --rust`. **Extraction complète** : `python -u tools/data/cli.py testmasses > .cache/testmasses-full.log 2>&1` (≈ 31 000 requêtes, ≈ 14 h), puis `python tools/data/cli.py verify --rust`, puis commit de `tools/data/manifests/testmasses-full.json`. **Lancée le 2026-10-28** en arrière-plan (journal `.cache/testmasses-full.log` ; relancer la même commande après interruption). Fait (qa) : `make_portable` refuse un jeu complet absent ou différent du manifeste et ne copie que `full/` ; le harnais exige `testMassSet == "Full"` pour ENF-01 (`analyze ca80`) et ENF-03 (`startup --run-json`). **À faire côté app** (render-dev, avant Q3) : écrire `"testMassSet": "Full"|"Sample"` à la racine de run.json. Reste : fermeture § 3.4 (P3), O-3, O-5 ; banc ENF-06 : références Horizons avec la même recette ou +0,3 km sur TOL-05 à + 1 an ; `tools/package` (qa) et bandeau i18n (ui-dev) pour ADR-0019. Produit : panique rattrapée « lot U2 » au démarrage (accepté jusqu'à U2).
   jpl-horizons, jpl-sbdb, nasa-bmng).
3. Mod de suivi de consommation de tokens par agent (D12).

## Règles d'équipe tranchées par l'orchestrateur (E1.1)

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- CA-12 mesure `cargo build -p pandora-app --bin pandora` (sans `lab`).
- Texture Terre (≈ 311 Mo KTX2) : versionnement à trancher en R1. Blue Marble NG utilisable (média NASA, crédit
  « NASA Earth Observatory » + Stöckli et al. 2005 ; statut hors États-Unis non vérifié) ; tuiles 500 m pour la
  netteté à 400 km. À consigner dans `assets/LICENSES.md` à l'ajout.
- CA-63 : G ≤ 10 gardé ; clôture conditionnée à la mesure ENF-01 en R3 (levier G ≤ 9).

## Consignes à transmettre aux lots suivants

- T-E1 (render-dev, après P1) : remplacer `lab/src/bodies.rs` (orbites circulaires, W-6) par `sim::runner` (tranché par l'orchestrateur, conforme à W-6).
- P1 : placer l'ancre `// qa-touch` dans une fonction réellement appelée de `crates/sim/src/ias15.rs`
  (mesure CA-12 « instruction modifiée », harnais Q0).
- Harnais Q0 : accepter `mailbox` comme mode de présentation (R0 le permet).

## Points ouverts physique (A1)

- O-1 réglé (Bennu exclu, sources non JPL# exclues). O-2 syntaxe `CAP` comètes (P2), O-3 diamètre–H–albédo et
  densité des impacteurs non sourcés, O-4 limites API Horizons, O-5 rencontres Jupiter > 0,05 au (fermeture au build).
- Scripts de mesure A1 restés hors dépôt : à reprendre dans `tools/physics-lab/` si besoin.

## Points ouverts hérités du prototype

- Passe planètes rs ≈ 0,7 ms à toutes altitudes (T-E1) ; build incrémental 31 s (T-E2) ; arrêt chien de garde 1/16
  (T-E3) ; `drawcalls` plafonné à 165 fps en `immediate` (T-E4).
- CA-40 non tenu au prototype : relevé agents à rendre complet dès E1.1 (`agent-metrics.csv`).
- Harnais : `q4.py::run_q4` ne lit pas la structure `steps/` de Q3 ; `measure_incremental` laisse des binaires « -dirty ».

## Outillage Claude Code (2026-10-18)

- Plugins projet installés (`.claude/settings.json`) : rust-analyzer-lsp, clangd-lsp, context7.
  clangd-lsp inopérant tant que `clangd.exe` (VS Build Tools, `VC/Tools/Llvm/x64/bin`) n'est pas dans le PATH
  et qu'aucun `compile_commands.json` n'est généré (`CMAKE_EXPORT_COMPILE_COMMANDS`).
- Plugins tiers : find-skills, ponytail actifs ; caveman désactivé (2026-10-19) ; claude-mem désactivé.
  ponytail injecte son style dans chaque sous-agent (les briefs rappellent que la spec et D30b priment).

## Règles de consommation (owner, 2026-10-19)

- 2 agents en parallèle au maximum.
- reviewer : `model: sonnet` pour les revues ciblées (passes de correction) ; Opus pour la revue complète d'un lot.
- Nouvelle session (`/clear`) seulement quand aucun agent n'a de travail en cours : lot commité, STATUS à jour.

- Décisions owner du 2026-10-28 : D48 (textures : Blue Marble NG 21 600 px tuilée, Black Marble 2016, NASA SVS Moon Kit 8K, USGS Pluton/Cérès/Vesta en gris teinté, Solar System Scope 8K CC BY 4.0 ; exceptions CA-61 Uranus/Neptune 2K, Pallas unie) ; D49 (textures hors git, générées par script, manifeste versionné, copiées dans le dossier portable). Tranché par l'orchestrateur : BC activé dans device.rs, marqueurs hors de la passe planètes (CA-10), agrandissement ×20 (×50 : Terre et Lune se chevauchent).
- Décision owner du 2026-10-28 : D47 (masses-tests en binaire f64, générées hors git dans un cache local puis copiées dans le dossier portable ; échantillon versionné pour les tests ; ADR en rédaction par solution-architect).
- Décisions owner du 2026-10-27 : D45 (CA-10 évalué sur les décades ≥ 10⁸ m dès T-E1, 10⁷ consigné : spec mise à jour) ; D46 (CA-14 : acquisition tardive de la swapchain, lot T-E4b render-dev, puis remesure). D44, CA-13 clos sur 0 arrêt / 50 (cause E3 non reproduite, 0 / 99 au total), phase.log et chien de garde en surveillance ; pas de nouvelle série après commit.

## En attente

- Aucune décision owner bloquante.
