# Statut du projet

_Mis à jour : 2026-11-15 (U3 et R3 en cours)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` (poussée sur `origin`, non
fusionnée). Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D78 dernière). Preuves par lot : messages de commit et `measurements/`.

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

**U3** (événements depuis l'interface ; `plan-u3.md`, 3,6 j `ui-dev` + 0,4 j `physics-dev`) et **R3** (ciel Gaia ;
`plan-r3.md`, 2,9 j `render-dev`) en parallèle (D74 à D78, ADR-0025, ADR-0026). Faits : U3a à U3d (couture, vue du journal, clés, formulaires, branchement), R3a et R3b (catalogue 482 408 étoiles,
recette 2 après revue `astrophysicist` ; chargeur). En cours : U3e (journal, `ui-dev`) et R3c (passe GPU des étoiles,
`render-dev`). Restent U3f, U3g, R3d, R3e, puis revues. Barrière 1583/1583.

Derniers lots clos :
- **U2** (interface ; CA-30 volet UI, CA-53, CA-73, CA-74), 2026-11-14. D72 (ADR-0024), D73 (1 an/s max). Barrière
  1489/1489. ENF-01 avec l'interface : manœuvre 60 s à 1 an/s, 171 fps, p99 11,6 ms (manœuvre U1 § 6.3 jouée ici).
  Preuves : `measurements/u2/README.md`. Écarts : `plan-u2.md` § 10.
- **U1** (caméra produit ; CA-70, CA-71 volet T), 2026-11-14. D66 à D69. Preuves : `measurements/u1/`.
- **P6**, **P8**, **Q4** : 2026-11-12 et 13, poussés (preuves dans `measurements/`).
- Commits `wip` de U1 et U2 déjà poussés : squash à la fusion dans `main`.

## Prochains lots

- Restent : R3 (ciel Gaia, `render-dev` ; aucune étoile dans le produit aujourd'hui, les points blancs sont les
  masses-tests ; parallaxe des étoiles proches à décider), U3 (formulaires d'événements, rapport d'impact), U4, W1,
  Q2, Q3, D1.
- Suivis : `docs/SUIVIS.md` (CA-80, CA-61, reports U1 et U2).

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
