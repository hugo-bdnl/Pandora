# Statut du projet

_Mis à jour : 2026-11-03_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` depuis `main` (non poussée).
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

## En cours / prochaines étapes

- **En cours (2026-11-03)** : **P4** (physics-dev : temps EF-05 à EF-08, CA-29, CA-30) et **fin R1** (render-dev : textures depuis les originaux, anneaux 8K, capture Saturne, tableau CA-61). Lot rendu/UI suivant : R2 (ordre du tableau de la spec).

1. **Extraction complète des masses-tests** : relancée le 2026-11-03 en processus détaché (PID 16852, journaux
   `.cache/testmasses-full.log` et `.err.log`) ; si interrompue, relancer :
   `python -u tools/data/cli.py testmasses > .cache/testmasses-full.log 2>&1` (reprend du cache). Ensuite
   `python tools/data/cli.py testmasses --offline` (index v3), `verify --rust`, commit de
   `tools/data/manifests/testmasses-full.json`.
2. **Textures** : 14 KTX2 construits depuis les originaux (≈ 748 Mo, mips compris ; Soleil, Jupiter, Saturne en 4 096 px :
   les « 8k_ » SSS font 4K ; Uranus, Neptune 2K = exceptions D48). Anneaux : étendue NSSDC 72 633–140 886 km conservée,
   profil linéaire gardé (écart 1,5-2 %, Cassini élargie par l'artiste ; tranché orchestrateur). `LICENSES.md` à jour.
   **En cours (render-dev)** : convention de longitude (étiquettes PDS : Cérès et Pluton 0-360°, méridien 0 au bord
   gauche ; Vesta -180-180°) : paramètre de décalage par texture, reconstruction. Puis passe Sonnet et commit (après
   P4 vert : le workspace ne compile pas pendant P4). Anneaux sombres (albédo SSS × alpha) : à traiter en R2.
   **CA-61 reste ouvert** : banc B4 (métrique perceptuelle, ex. FLIP, licence non vérifiée, seuil à proposer à l'owner)
   inexistant ; à présenter en décision owner avant la clôture d'E1.1 (Q2).
3. Après textures : remesure CA-10 officielle au repos.
4. Mod de suivi de consommation de tokens par agent (D12).

## Reports et suivis

- Clic sur marqueur (EF-11 / CA-65) : U2 (`pick_marker` non câblé).
- render-dev, avant Q3 : écrire `"testMassSet": "Full"|"Sample"` à la racine de run.json.
- solution-architect : ADR-0009 règle 6 à restreindre aux événements sur corps massifs.
- P6 : masse-test entrant dans le Soleil non signalée. Construction des `Object` masses-tests : à trancher avant P4/P5.
- P4 : l'hôte refuse `Jump`/`Rewind` hors plage ; `Rewind(t)` = « aller à t ».
- R1 mineurs : anneaux en couleur « straight » filtrée (liseré possible) ; empreinte KTX2 non revérifiée au chargement.
- W-5 : `RenderError::DriverTooOld` jamais produit : version de pilote minimum à fixer.
- Tests instables sous charge : `runner_final_state_is_bit_identical_...` (délai 20 s),
  `gpu_samples_describe_their_own_frame` (1/6). `wait_indefinitely` encore dans `render/tests/gpu_headless.rs`.
- P7 : `message_key` Event/Data/Import/Time `unimplemented!()` ; clés i18n P7 (ui-dev) ; `data/sources.json` :
  gravity-2021-r0, reid-brunthaler-2004 ; écart ADR-0011 (catégorie factice CA-54 testée dans `world`).
- Avant E3 : propagation f, g en variables universelles. Mettre à jour `workspace-e1.1.md` (écarts L0).
- Points ouverts physique : O-3 (diamètre–H–albédo, densité impacteurs), O-5 (rencontres Jupiter), banc ENF-06.
- Hérités : CA-40 relevé agents complet (`agent-metrics.csv`) ; harnais `q4.py::run_q4`, `measure_incremental`.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- CA-12 mesure `cargo build -p pandora-app --bin pandora`. CA-63 : G ≤ 10 gardé, clôture à la mesure ENF-01 (R3).
- Consommation (owner, 2026-10-19) : 2 agents en parallèle max ; reviewer Sonnet pour les passes ciblées, Opus pour
  la revue complète ; `/clear` seulement sans agent en cours.
- Plugins : rust-analyzer-lsp, context7 ; clangd-lsp inopérant (pas de `clangd.exe` dans le PATH).

## Historique

- Prototype web : `feat/perf-prototype` (`ab5f12b`). Prototype de départage rs / cpp : `feat/proto-departage`,
  étiquette `proto-departage-final` (rapport `proto/results/q4-rapport-final.md`).
- Décisions owner : D35-D40 (2026-10-20), D41-D43 (10-21), D44-D46 (10-27), D47-D49 (10-28) ; 2026-11-03 : extraction
  relancée seulement après commit P3.

## En attente owner

- Aucune décision bloquante.
