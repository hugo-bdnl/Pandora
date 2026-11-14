# Statut du projet

_Mis à jour : 2026-11-14 (lot U1 clos, U2 ouvert)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` (poussée sur `origin`, non
fusionnée). Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D73 dernière). Preuves par lot : messages de commit et `measurements/`.

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

A0, A1, Q0, L0, R0 ; P1 (N-corps, CA-23) ; P2, P2b (14 corps, éphémérides 1976-2076, masses-tests f64, ADR-0019) ; P7
(modèle d'objets) ; T-E1 à T-E4b (CA-10 à CA-14) ; P3 + R1 (masses-tests à pas découplé, rendu texturé) ; P4 (temps,
horloge, snapshots) ; R2 (atmosphère, HDR, anneaux ; **CA-60 clos**) ; P4b (constructeur unique, `Jump` reconstructible,
ADR-0020) ; P5a (événements sur masses-tests, annulation, ADR-0021 et 0022) ; **CA-26 clos** sur le jeu complet (D59, D60) ; P5b (événements sur corps massifs, TOL-49 à 53, D61) ;
P5c (lois de rayon et étoiles, EF-17 à EF-19, TOL-27 et 28) ; P5d (`set-fidelity`, hôte, notices ; CA-51 volet événement) ;
P6 ; P8 ; Q4.
Jeu complet des masses-tests extrait (10 000 objets, hors git, manifeste `tools/data/manifests/testmasses-full.json`).

## En cours

**U2** (interface : panneau, badges, temps, i18n, crédits ; CA-30 UI, CA-53, CA-73, CA-74), ouvert le 2026-11-14 : plan
`docs/architecture/plan-u2.md` (quatre vagues, 3,5 j `ui-dev` + 0,5 j `physics-dev`, accepté). D72 (ADR-0024),
D73 (1 an/s max). **Vague 1 close** (U2a catalogue et clés i18n, U2b sélection au clic ; barrière 1414/1414). **Vague 2 faite** (U2c panneau, badges, recherche ; U2d branchement `app` ; barrière 1449/1449), revue sans bloquant, constats 1 à 4 corrigés. **Vague 3** : U2p fait (ADR-0024) ; U2e fait (interface assemblée, crédits Markdown ; barrière 1472/1472 ; captures `measurements/u2/`). Correctifs visuels en cours, puis U2f (mesures) et revue finale.

Derniers lots clos :
- **U1** (caméra produit ; CA-70, CA-71 volet T), 2026-11-14. D66 à D69. Barrière 1392/1392. Preuves :
  `measurements/u1/`. § 6.3 (manœuvre ENF-01) reporté à la clôture de U2 ; squash à la fusion.
- **P6** (contacts, impacts, fusions, Roche ; CA-43 à CA-45), 2026-11-12, poussé. Preuves : `measurements/p6/`.
- **P8** (export / import de scénario ; EF-31, EF-32, CA-72, CA-54), 2026-11-13, poussé. D64, D65. Preuves :
  `measurements/p8/README.md`.
- **Q4** (banc physique long ; **CA-21, CA-22, CA-24 tenus**), 2026-11-13, poussé. Relu par
  l'`astrophysicist`. D70 (CA-21 exigé dans la plage du produit), D71 (scripts REBOUND dans `tools/oracle/`).
  Barrière 1293/1293. Preuves : `measurements/q4/README.md`.

## Prochains lots

- Chaîne physique terminée (P1 à P8). Restent : R3 (ciel Gaia, `render-dev`), U2 à U4
  (`ui-dev`), W1, Q2, Q3, D1.
  Produit non démarrable tant que `Catalog::new` et `Ui::new` (U2) restent des bouchons (U1g).
- U2, CA-80, CA-61 : voir `docs/SUIVIS.md`.

## En attente owner

Aucune décision bloquante.

## Suivis

Dette et reports par lot : `docs/SUIVIS.md` (une ligne par point, à lire avant d'ouvrir le lot concerné).

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- Revue (owner, 2026-11-10) : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si `docs/physics/`, une
  constante ou une tolérance change ; seconde passe uniquement sur le correctif d'un bloquant. Relevé de tokens par agent
  (D12, CA-40) abandonné.
- Tests : agents avec `cargo nextest run -p <crate> --locked` ; barrière complète une fois par l'orchestrateur avant commit.
- Fin de session avec travail non vérifié : commit `wip:` sur la branche, squash à la clôture du lot.
- 2 agents en parallèle max ; `/clear` seulement sans agent en cours.
- Git : l'orchestrateur pousse la branche de travail ; la fusion reste soumise au feu vert de l'owner.
- Plugins : rust-analyzer-lsp, context7 ; clangd-lsp inopérant.
- Mémoire (16 Go) : `rust-analyzer` arrêté dans VS Code pendant le travail des agents, `CARGO_BUILD_JOBS=6`, un seul
  agent qui compile l'application à la fois.

## Historique

Prototype web `feat/perf-prototype` ; départage rs / cpp `feat/proto-departage` (`proto-departage-final`).
