# Statut du projet

_Mis à jour : 2026-10-15_

## Phase

**Pivot univers : recadrage + étude technique native** (décisions owner D22 à D25 du 2026-10-15).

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

## Prochaines étapes

1. Fait : recadrage v2 par product-owner (`3086741`) : étapes E1 (E1.1, E1.2) à E5, statut de chaque EF/ENF,
   risques R17–R26. Q-A, Q-B tranchées (D26, D27) ; Q-C (budget disque) avant spec E3, Q-D (niveau de vie) avant E5.
2. Fait : étude de plateforme (`52990ba`, `docs/architecture/etude-plateforme-native.md`) : Rust + wgpu 85/100,
   Rust + ash 84, C++ + Vulkan 76 ; recommandation Rust + wgpu (accès Vulkan direct au besoin), à confirmer
   par prototype de départage (~2 semaines, critères § 5.3). Tranché par l'orchestrateur : pondération A
   (agents 20 %), couche Rust = wgpu + accès Vulkan direct, déterminisme exigé même binaire / même machine
   (règles gardant toute machine x86-64 possible). Le futur ADR remplacera partiellement ADR-0003 (reverse-Z,
   coordonnées hiérarchiques i64 + f64).
3. Fait : D28 (prototype Rust + wgpu et C++ 20 + Vulkan en parallèle), D29 (outillage). Installés et vérifiés le
   2026-10-15 : Vulkan SDK 1.4.363.0, RenderDoc 1.46, Tracy 0.14.1, cargo-nextest 0.9.148, vcpkg et clang-cl
   (VS Build Tools 2026), Rust 1.99.
4. Fait : spec 002 (`docs/specs/002-prototype-departage-natif.md`) : lots S0–S2 communs, L0/P1–P3/G1–G5 par
   variante (-rs, -cpp), Q1–Q4 mesure et rapport ; CA éliminatoires CA-01 à CA-40. Orchestrateur : plafond
   3 semaines calendaires, code jetable sur branche `feat/proto-departage`, non fusionné dans `main`.
   Faits : S0 (`def5a17`), S2 (`153f51b`, HYG mag ≤ 9,5, PNG régénérables non versionnés), S1 (`4f86b12`, check
   scènes PASS, MANIFEST vérifié ; débit TS bruité → re-mesure en Q3). L0-rs (`b1184ad`) et L0-cpp (`687136d`)
   faits, revus (chacun 0 bloquant / 2 majeurs / 4 mineurs, métriques dans `proto/results/agent-metrics.csv`).
   Corrections L0 faites (`250c6dc` rs, `f688f3a` cpp), vérifiées. Sorties de build sur `D:/pandora-build`
   (`proto/local.json` non versionné, `logged.py` exporte PANDORA_BUILD_ROOT) ; C: n'a que ~5 Go libres.
   P1 faits (`4f91bea` rs, `6464c3d` cpp), revus (rs 0/0/1, cpp 0/0/2) ; CA-17 vérifié par l'orchestrateur
   (4 cas, hachages identiques). Interruption quota API le 2026-10-15 (5 agents, les deux variantes), reprise.
   G1 (`c133841` rs, `1e5d35c` cpp) et P2 (`da1ca24` rs, `f31a3e9` cpp) faits, revus. P2 : les deux variantes
   reproduisent bit à bit la référence TS (vérifié par l'orchestrateur) ; physique jugée valide par l'astrophysicist
   (TOL-19 précisé dans validation.md). Correction G1 + G2 faites (`12cea66` rs, `c016e6c` cpp) : CA-22 vert,
   CA-23 0 px, CA-24 0 px dans les deux. Défauts harmonisés entre variantes dans `agent-metrics.csv`.
   Q1 + alignement § 4.4 faits (`39ff47e`). Deux interruptions de quota API (5 agents), reprises.
   Revues G2 faites (rs 0/2/9, cpp 0/0/8) ; spec § 4.5 (jitter/zfight probants). Décisions owner D30/D30b
   (optimisation, qualité non négociable). En cours : correction P2 + P3 (rs, cpp) ; correction G2 + G3 (rs, cpp) ;
   Catalogue de réutilisation fait (`704eaac`) ; décisions owner D31–D34. P3-rs fait (`b1c4b78`), revu : 0 bloquant,
   1 majeur (accélération 6 fils < 3 × mesurée sur machine chargée), 4 mineurs ; spec § 4.6 (référence CA-14,
   `--threads` ≤ 256, D6 sur tout fil). Défauts P3-rs non encore saisis dans `agent-metrics.csv` (attendre P3-cpp).
   **Pause 2026-10-18 (demande owner : nouveau terminal, plugins, /doctor).** Agents arrêtés. Travail partiel non
   vérifié sauvegardé sur la branche `wip/proto-departage-2026-10-18` (`0ed7dea`) : correction P2 + P3-cpp,
   correction G2 + G3-rs, correction G2 + G3-cpp. Reprise : `git merge --squash` ou cherry-pick de ce commit sur
   `feat/proto-departage` (non commité tel quel), puis nouveaux agents physics-dev / render-dev avec les briefs P3-cpp
   et G2-fix + G3 (rs, cpp) : spec 002 § 4.4 à § 4.6, défauts listés dans le dernier rapport de chaque revue
   (P2-cpp, G2-rs, G2-cpp, P3-rs). Les agents doivent relire l'état partiel avant de continuer. Interruptions de
   quota API répétées : 5 agents en parallèle épuisent la limite ; envisager 2 à 3.
5. Puis : choix final du langage (owner) et ADR de plateforme.
6. Au démarrage du dev : mod de suivi de consommation de tokens par agent (D12).

## Outillage Claude Code (2026-10-18)

- Plugins projet installés (`.claude/settings.json`) : rust-analyzer-lsp, clangd-lsp, context7.
  clangd-lsp inopérant tant que `clangd.exe` (VS Build Tools, `VC/Tools/Llvm/x64/bin`) n'est pas dans le PATH
  et qu'aucun `compile_commands.json` n'est généré (`CMAKE_EXPORT_COMPILE_COMMANDS`).
- Plugins tiers en test, installés au niveau projet : caveman, find-skills, ponytail, claude-mem (audités,
  `Bash(claude plugin *)` autorisé dans `settings.local.json`). Effet à vérifier en nouvelle session. Points de vigilance : caveman et ponytail injectent leur style dans
  chaque sous-agent ; claude-mem lance un service local (port 37777), consomme du quota (Haiku) et a une
  télémétrie anonyme active par défaut.

## En attente

- Aucune décision owner bloquante.
