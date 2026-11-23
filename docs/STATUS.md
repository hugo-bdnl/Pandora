# Statut du projet

_Mis à jour : 2026-11-23 (E1.1 validée, barrière verte ; feu vert de clôture attendu)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, fusionnée dans `main` le 2026-11-15 (`e8b2db6`), puis U4 le
2026-11-18. Branche de travail : `feat/e1.1-suite`. Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions
owner : `docs/00-cadrage/decisions-owner.md` (D97 dernière). Preuves par lot : messages de commit et `measurements/`.

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

A0, A1, Q0, L0, R0 ; P1 à P8 ; T-E1 à T-E4b ; R1, R2 ; Q4 ; CA-26 ; U1, U2.
- **U3** (événements depuis l'interface), 2026-11-15, D75-D76.
- **R3** (vrai ciel Gaia DR3 + Hipparcos), 2026-11-15, D77-D81, ADR-0025, ADR-0026.
- **U4** (partie instantanée, scénario rejouable, démo météore), 2026-11-18, D82-D87, ADR-0027.
- **W1** (registre des licences et écran de crédits, contrôle ENF-14), 2026-11-18.
- **Q2** (recette hors performance), 2026-11-18, D88-D90.
- **D93** (lecture du monde par lot parallèle, colonne `sim_stale`), 2026-11-19.
- **D94 / D95** (ADR-0028 et amendement 1 : vue de publication hors du verrou du monde, plan de lecture, écriture
  directe, fil `pandora-sampler`, pipeline d'une image), 2026-11-20. Revue `reviewer` fusionnable, 5 mineurs corrigés.
  Répétition : CA-84 1,744 ms (p99 2,6), `sim_stale` 0 %, 165 i/s, 1,000 an/s. Preuves : `measurements/d93/`.
- **Q3** campagne officielle n° 3 sur `6110994` (`measurements/q3/official-n3-6110994/`) : CA-80, 81, 82, 84 (produit
  1,609 ms), 85, 76, 72, 03 PASS ; CA-83 consigné. ALERT tranchées dans `attribution.md` (frames longues hors physique ;
  B du `lab path` portée à 0,369 ms, hausse R2 justifiée D30b).
- **D1** (démos owner), 2026-11-23 : CA-75, CA-86, CA-61 PASS ; CA-71 PASS sur déclaration (D96). `measurements/d1/`.
- **Rapport de validation** E1.1 (`docs/specs/003-e1.1-systeme-solaire-natif.validation.md`) : 56 CA, 0 non tenu ; CA-83
  consigné (D97). Barrière finale 1921/1921, clippy ×2, fmt, outils 372 (`measurements/cloture/`).

## En cours

- Commits `wip:` de D94 à écraser à la clôture.

## Prochains lots

- Clôture E1.1, fusion dans `main` (feu vert owner, commit écrasé).

## En attente owner

Feu vert de clôture d'E1.1 : écrasement des commits `wip:` de D94, fusion dans `main`, vidéo D1 jointe à une release.

## Suivis

`docs/SUIVIS.md`, une ligne par point. Notables : CA-83 non mesurable (crochet produit), 5 ans/s plafonné à 1,8 an/s
par la physique, message de fin de plage faux (`main.ftl:88`), deux tests intermittents à surveiller.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md` et `data/sources.json` : l'orchestrateur.
- Revue : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si physique, constante ou tolérance change.
- Tests : agents par crate ; barrière complète par l'orchestrateur avant commit (`--no-fail-fast`, sortie gardée).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : l'orchestrateur pousse la branche de travail ; fusion sur feu vert owner.
