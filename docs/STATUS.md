# Statut du projet

_Mis à jour : 2026-11-10 (lots P5b, P5c et P5d clos)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` (poussée sur `origin`, non
fusionnée). Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D61 dernière). Preuves par lot : messages de commit et `measurements/`.

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

A0, A1, Q0, L0, R0 ; P1 (N-corps, CA-23) ; P2, P2b (14 corps, éphémérides 1976-2076, masses-tests f64, ADR-0019) ; P7
(modèle d'objets) ; T-E1 à T-E4b (CA-10 à CA-14) ; P3 + R1 (masses-tests à pas découplé, rendu texturé) ; P4 (temps,
horloge, snapshots) ; R2 (atmosphère, HDR, anneaux ; **CA-60 clos**) ; P4b (constructeur unique, `Jump` reconstructible,
ADR-0020) ; P5a (événements sur masses-tests, annulation, ADR-0021 et 0022) ; **CA-26 clos** sur le jeu complet (D59, D60) ; P5b (événements sur corps massifs, TOL-49 à 53, D61) ;
P5c (lois de rayon et étoiles, EF-17 à EF-19, TOL-27 et 28) ; P5d (`set-fidelity`, hôte, notices ; CA-51 volet événement).
Jeu complet des masses-tests extrait (10 000 objets, hors git, manifeste `tools/data/manifests/testmasses-full.json`).

## En cours

**P6 (contacts, apparition, impacts et fusions ; CA-43 à CA-45)** ouvert le 2026-11-11. Étape en cours : plan de lot
par `solution-architect` (`docs/architecture/plan-p6.md`), puis tests d'abord et implémentation par `physics-dev`.
Aucun point bloquant. P5 complet (P5b, P5c, P5d clos et poussés, `31a2a47`).

## Suite de P5 puis prochains lots

- P6 : points connus à couvrir : masse-test entrant dans le Soleil non signalée ; refuser une fusion EF-25 sans GM ;
  lever le refus O-2 (recouvrement) ; mesure CA-45. Ensuite P8 (scénarios), Q4 (banc long), U1 à U3.
  Produit non démarrable tant que `Catalog::new` (U2), `CameraRig::new` (U1) et `Ui::new` (U2) sont `unimplemented!`.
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

## Historique

Prototype web `feat/perf-prototype` ; départage rs / cpp `feat/proto-departage` (`proto-departage-final`).
