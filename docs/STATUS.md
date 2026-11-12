# Statut du projet

_Mis à jour : 2026-11-12 (lot P6 clos, CA-43 à CA-45)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, branche `feat/e1.1-systeme-solaire` (poussée sur `origin`, non
fusionnée). Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions owner : `docs/00-cadrage/decisions-owner.md`
(D65 dernière). Preuves par lot : messages de commit et `measurements/`.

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

**P6 (contacts, apparition, impacts et fusions ; CA-43 à CA-45)** ouvert le 2026-11-11, plan `docs/architecture/plan-p6.md`
(cinq vagues), ADR-0023 accepté (D63), masse inconnue = absorption (D62), avis de physique A1 à A5 intégré (`TOL-54`).
- Vague 1 close et poussée : P6a (lois d'impact, rapport), P6b (détection des contacts dans `sim`).
- Vagues 2 et 3 closes (commitées, non poussées) : P6c1 (région : survenues, résolution, ajout massif), P6d1
  (`spawn-body`, visée), P6c2 (monde : impact d'origine simulation, fusion, absorption, levée d'O-2), P6e1 (entrées de
  Roche dans `sim`). Trois revues, défauts majeurs corrigés ; barrière 1169/1169. Contact Terre–Lune réel après Soleil
  × 1,75 et × 2 : `TOL-53` restreint aux phases sans contact massif.
- Vague 4 close (commitée, non poussée) : P6d2 (visée branchée dans le monde, tirs EF-23 et EF-24, `TOL-24` tenu à
  14 corps) et P6e2 (`tidal-warning`). Revue : un bloquant et deux majeurs sur P6e2 corrigés et recontrôlés ;
  barrière 1202/1202. Essai Fable 5.2 sur P6e2 : pas de gain constaté, configuration des agents inchangée.
- Vague 5 close (commitée, non poussée) : P6f (sous-commande `events`, démo EF-30 rejouée, `measurements/p6/`).
  **CA-23 volet P6 tenu** (jeu complet, 1/2/3/6 fils, CLI = monde, `Rewind` et `Cancel` compris). **CA-45 clos** :
  protocole à 60 Hz (à 1 ms la présentation affame le simulateur), mesure de référence par l'owner machine au repos,
  médianes 0,103 s et 0,137 s pour 0,5 s. Revue finale : aucun bloquant, un majeur et quatre mineurs corrigés ;
  barrière 1216/1216.
- **Lot P6 clos** le 2026-11-12, branche poussée (feu vert owner).

**P8 (export / import de scénario ; CA-72, CA-54 volet P8)** ouvert le 2026-11-13, plan
`docs/architecture/plan-p8.md` (quatre vagues, 2,5 j estimés contre 1,5 j dans la spec). D64 : le chargement reprend
à la date enregistrée ; D65 : format v1 complété, ADR-0014 et ADR-0019 amendés.
- Vague 1 en cours (`physics-dev`, un worktree par agent) : P8a (crate `scenario`, `EventLog::from_envelopes`) ;
  P8b0 (empreintes gardées par le monde) rendu, à intégrer avec P8a. Aucun point bloquant.
- Ensuite : vague 2 (P8b export / import du monde, P8e fuzzer), vague 3 (P8c CLI, P8d hôte), vague 4 (P8f démo,
  preuves, mesures), une revue, clôture.

## Suite de P5 puis prochains lots

- P8 (scénarios), Q4 (banc long), U1 à U3.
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
