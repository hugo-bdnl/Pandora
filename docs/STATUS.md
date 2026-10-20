# Statut du projet

_Mis à jour : 2026-10-20_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` depuis `main`. Démarrage.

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

- A0 (solution-architect) : arborescence, contrat d'API, ADR 0011+ (ENF-22/24/25, EF-08, EF-31, i18n, P-4), avis P-1.
- A1 (astrophysicist) : position galactique et magnitude absolue du Soleil, Gaia DR3 + complément, 10⁴ masses-tests
  et politique d'époques (K5), licence Blue Marble 21 600 px.

## Fait (E1.1)

- EF-09b et CA-70 alignés sur D39 ; spec 003 acceptée (`ee5dd85`).

## Prochaines étapes

1. Vérifier A0 / A1, décisions owner éventuelles, commit des documents.
2. L0, Q0, R0, puis T-E1 à T-E4.
3. Au démarrage du dev : mod de suivi de consommation de tokens par agent (D12).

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

## En attente

- Aucune décision owner bloquante.
