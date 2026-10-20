# Statut du projet

_Mis à jour : 2026-10-20_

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
4. Spec 002 (`docs/specs/002-prototype-departage-natif.md`) : lots S0–S2 communs, L0/P1–P3/G1–G5 par variante
   (-rs, -cpp), Q1–Q4 mesure et rapport ; CA éliminatoires CA-01 à CA-40. Plafond 3 semaines, code jetable sur
   `feat/proto-departage`, non fusionné dans `main`. Sorties de build sur `D:/pandora-build` (`proto/local.json`).
   **Faits et commités** : S0–S2, Q1, L0, P1, G1, G2 (deux variantes) ; P2 + P3 rs (`b1c4b78`, runner CA-15
   `1d393b5`) et cpp (`3f94822`) ; G2-fix + G3 rs (`f8c0eac`, `a6780bf`) et cpp (`62e7b84`). Tous revus, chaque
   commit vérifié par l'orchestrateur (tests relancés, captures regardées).
   **Points ouverts** :
   - **CA-14 (éliminatoire) non démontré** : accélération 6 fils 2,5 à 3,1 mesurée sous charge ; mesure machine
     au repos en Q3 ; si < 3, paralléliser davantage le pas.
   - `agent-metrics.csv` à compléter : P3 (rs, cpp), G3 (rs, cpp). Dépassements : G3-rs 4 appels de correction,
     G3-cpp 3 (2 prévus). Biais : chaque variante a reçu des alertes issues de la revue de l'autre (G3), et G3-cpp
     a été restauré d'un `stash@{0}` du 16/10 (stash conservé, à supprimer à la clôture du prototype).
   - Limites consignées (`shortcut:`) : flux des petits disques hors axe ; `LinearSource` cinématique jusqu'à G5.
   - Test rs `frame_graph_renders_with_timestamps_and_no_validation_message` instable (1 échec non reproduit).
   - Décisions orchestrateur : gain lumières de nuit 0,2 (réglage d'affichage) ; caméra jitter 2 m (spec l. 216) ;
     Q3 publie des médianes GPU par décade d'altitude ; Soleil cpp recoloré blanc chaud (texture orange).
   - Risque G4 : exposition fixe 1,0, étoiles et galaxie invisibles si G4 ne fixe pas son échelle.
   - À montrer à l'owner aux captures finales : Lune de `shot-3` petite et sombre (physiquement juste).
   **G4 commité** : rs `c49ad2c` (CA-27 harnais PASS 0,117 px, 279 tests), cpp `d2da417` (PASS 0,129 px, 125 tests).
   Revues complètes (Opus) puis ciblées (Sonnet) vertes. Règle commune : LOD galaxie ≈ 4 sprites/px² par région,
   galaxie lointaine sans bord franc. Mineurs consignés : rs saut de luminosité au passage au sprite unique
   (flux de l'objet 0) ; cpp rayon calculé sur le pic moyen, `plan_lod` sans test, étoiles non atténuées à travers
   le limbe vu d'orbite, include relatif `app` → `render/src`.
   **À traiter avant Q3** : rs seulement : colonnes `gpu_*_ms` de `frames.csv` décalées d'~4 frames vs
   `cam_altitude_m` (défaut G1 ; absent en cpp) → à corriger en G5-rs. Q1 ne lit pas `stars-offaxis.csv` (cpp).
   `agent-metrics.csv` : lignes P3-cpp, G3-rs, G3-cpp manquantes (à reconstituer depuis `agent-log/` avant Q4) ;
   G4 ajouté (colonnes builds à extraire des journaux).
   **G5 commité** : rs `475e50d` (286 tests ; décalage `frames.csv` corrigé, 2 frames en vol comme cpp), cpp
   `41b9d3a` (132 tests). Revues Opus vertes après corrections. Conventions communes : warp par défaut par scénario
   (`path`, `jitter`, `free` à 1 an/s, autres à 0), `run.json.physics`, définition CA-28 (amendement spec § 4.3 du
   2026-10-20). Mesures perf G5 non fiables (owner en jeu sur la machine) : tout chiffre de perf vient de Q3.
   Pour Q4 : écart `path` cpp ≫ rs dû à des choix G3 (passe planètes rs ~1 ms à toutes altitudes contre scissor
   par corps en cpp ; CPU par frame rs plus élevé). Mineur : test rs `a_dead_physics_thread_reports_its_real_error`
   peut sortir sans vérifier (démarrage en échec).
   **GT-rs commité** `32ba0c4` : CA-29 vert (meshShader et sparseBinding = vulkaninfo, dispatch ash relu par wgpu,
   validation 0) ; limites : true/false non discriminé (RX 6700, deux à true), dispatch sur device wgpu privé.
   **Harnais Q2 prêt** `ac35a45` (123 tests) ; `agent-metrics.csv` complété (trous restants à trancher en Q4 :
   jetons et durée G3 et P3-cpp, plantages/ASan partout, itér. 1er vert P1–G2).
   **Q2 faite** (`267ae1b`, tableaux `proto/results/acceptance-{rs,cpp}/q2.md`) : aucun FAIL de code après
   corrections cpp `41985d9` (test gitCommit faux sur arbre propre ; `cpu_frame_ms` cpp aligné sur rs, CA-28 :
   0 dépassement sur 9289 frames). À revérifier au début de Q3 par le harnais. ALERT rs : 1 arrêt sur 6 de
   `drawcalls` release par le chien de garde (échéance murale, cause inconnue, sans stderr) : à surveiller en Q3.
   Limites : CA-23 et CA-29 non discriminants (pas de contrôle négatif). Harnais corrigé (126 tests).
   **Owner, CA-26 (éliminatoire, D)** : captures `proto/results/q2-captures-owner/{rs,cpp}/`. Points : Soleil = point
   en shot 4, galaxie factice en losange (shot 5), shot 6 point compact, cadrages des shots 2–3 différents entre
   variantes (rs : océan, sans continent visible ; cpp : textures floues), gain étoiles +14,3 mag non appliqué au Soleil.
   **CA-26 validé par l'owner (D35)**, réserves en Q4.
   **Q3 faite** (`46ca237`, `proto/results/campaign-2026-10-20/q3.md`) : aucun FAIL. CA-14 rs 3,91 / cpp 3,57 (hachage
   unique, identique rs/cpp) ; CA-13 `bench` 1,57× / 1,73× (TS du jour 0,538 an/s ; `r1` TS 60,8 an/s, 4× la réf. du
   12/10 mesurée sous charge) ; `path` 588 / 3106 fps ; `cpu_submit_ms` 3,42 / 1,39 ms ; démarrage 0,67 / 1,15 s ;
   build incrémental 31,2 / 4,4 s (ALERT rs > 15 s). À expliquer en Q4 : `drawcalls` rs plafonné à 165 fps (fréquence
   écran) malgré `immediate` ; binaires de campagne « -dirty » (commentaire `ias15`, confirmation sur binaires propres
   cohérente à 6 %) ; chien de garde rs 1/16 (ALERT ouverte). Plan d'alimentation passé en « Haute performance »
   pendant la campagne puis rétabli (vérifié : « Utilisation normale »).
   **Q4 faite** (`27f4d98`, `proto/results/q4-rapport-final.md`) : égalité indicative rs 80 / cpp 84 ; CA-40 FAIL
   (relevé agents incomplet). Écart à la règle d'équité 3 consigné (orchestrateur a corrigé cpp dans `41985d9`).
   **Décision owner D36 : Rust + wgpu.** ADR-0010 commité (`9ca1498`) ; spec 003 E1.1 commitée (`ab7a3cd`) ; décisions D37 (dossier portable), D38 (exposition auto physique), D39 (Terre à 400 km), D40 (clôture : docs dans `main`, prototype étiqueté) ; OD-4 : pas de Voie lactée avant E3 avec
   tâches d'entrée : rendu planètes par corps, build incrémental ≤ 15 s, chien de garde, `drawcalls` à 165 fps.
   Clôture du prototype : supprimer `stash@{0}` ; fusion ou push de la branche seulement sur go de l'owner.
5. Puis : choix final du langage (owner) et ADR de plateforme.
6. Au démarrage du dev : mod de suivi de consommation de tokens par agent (D12).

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

## En attente

- Aucune décision owner bloquante.
