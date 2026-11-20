# Statut du projet

_Mis à jour : 2026-11-20 (D94 et D95 faits, revus ; campagne officielle n° 3 à lancer par l'owner)_

## Phase

**E1.1 : système solaire natif (Rust + wgpu)**, fusionnée dans `main` le 2026-11-15 (`e8b2db6`), puis U4 le
2026-11-18. Branche de travail : `feat/e1.1-suite`. Spec : `docs/specs/003-e1.1-systeme-solaire-natif.md`. Décisions
owner : `docs/00-cadrage/decisions-owner.md` (D95 dernière). Preuves par lot : messages de commit et `measurements/`.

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
- Q3 campagne n° 2 (`measurements/q3/official-n2-f4a984d/`) ; j12 corrigé (course du test).
- Barrière 1921/1921, clippy ×2, fmt, outils 372.

## En cours

- **Q3** : campagne officielle n° 3 complète sur le commit final, à lancer par l'owner (machine au repos, ~40 min).
  Commits `wip:` de D94 à écraser à la clôture.
- **CA-61** : banc B4 tenu (D92), contrôle à l'œil en D1. CA-86 démo depuis le portable en D1.

## Prochains lots

- Analyse de la campagne n° 3 ; B du `lab path` à remettre à jour (D30b, ALERT 0,422 contre 0,156 ms en n° 2).
- D1 : démos owner (CA-71 vol, CA-75 réseau coupé, CA-86 portable, contrôle des textures, captures EF-13).
- Clôture E1.1, fusion dans `main` (feu vert owner, commit écrasé).

## En attente owner

Lancer la campagne n° 3.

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
