# Statut du projet

_Mis à jour : 2026-11-24 (2a prêt à fusionner ; banc B0 : campagne officielle faite, débit à 1 fil optimisé, mesure officielle à refaire)_

## Phase

**E1.2 : lunes, aplatissement, ombres et éclipses**, en conception. Branche : `feat/e1.2-cadrage`. Cadrage fait le
2026-11-23 : `docs/00-cadrage/perimetre.md` § E1.2 (lots 0 à 4, clôture C0 à C7), exigences EF-02, EF-04, EF-04b,
EF-45, EF-46, ENF-06 (`exigences.md`), succès S1.5 (`vision.md`), risques R12, R27 à R31. Architecture : ADR-0029
(lunes en sous-systèmes planétocentriques), acceptée sous condition du banc B0 (D109). E1.1 close (D98, `aea07f0`,
release `e1.1`). Spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (68 CA, acceptée). Physique :
`docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`, TOL-60 à TOL-79. Décisions owner :
`docs/00-cadrage/decisions-owner.md` (D119 dernière).

## Cap

Simulateur d'univers natif type SpaceEngine avec événements et conséquences (brief v2, D22 à D25). Ordre : (1) système
solaire + événements, (2) création planètes / étoiles, (3) galaxie procédurale, (4) surfaces, (5) vie. 60 fps par défaut,
≥ 30 fps « ultra » (D26). 0 €, assets libres, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

- **E1.1** close (D98) : rapport `docs/specs/003-e1.1-systeme-solaire-natif.validation.md`, barrière finale 1921/1921.
- **Cadrage E1.2** (2026-11-23) : D99 11 lunes (12 avec Miranda, D112) ; D100 sous-systèmes ; D101 éclipses M2 + Lune cuivrée ; D102 banc de
  coût d'abord ; D103 précision en temps (±1 min, ±2 min à 10 ans) ; D104 aplatissement partout ; D105 zones non
  cartographiées neutres ; D106 5 captures + vidéo ; D107 EF-45 ; D108 refus des fichiers E1.1 ; D109 ADR-0029 ;
  D110 révision de D61 ; D111 masses-tests ≤ ×1,2 ; D112 Miranda sous réserve de B0 ; D113 J2 terrestre sur les
  masses-tests ; D114 rendu des ombres pendant B0 ; D116 pas d'ombres en mode agrandi ; D117 sous-budget ombres 2,6 ms ; D118 pas intérieur des masses-tests sous `R_PB` ; D119 raccord C² seul, erreur de modèle publiée. Points mineurs m1 à m13 consignés (orchestrateur).
- **0a** relevé agents automatique (`tools/agent_metrics`, CA-98), 2026-11-23 : 2 revues, 458 tests ; ligne `DEFAUTS :`
  imposée au `reviewer` (D115). Relevé : `python tools/agent_metrics/cli.py update`. Lots parallèles : un worktree chacun.
- **Spec 004** acceptée (68 CA, CA-90 à CA-166) et **physique d'E1.2** rédigée (`astrophysicist`), 2026-11-23.

## En cours

- **2a** ombres Terre–Lune : terminé et squashé (`aaba45e`, branche `feat/e1.2-lot2a`), barrière verte ; en attente de fusion.
- **0d** banc B0 (branche `feat/e1.2-0d`, worktree `.claude/worktrees/agent-aeaf15a6640851620`, dernier `5e00f29`) :
  raccord C², TOL-53 PASS, D119, TOL-72 instantané PASS (marge ≥ 1,12). **Campagne officielle** (`measurements/b0/runs/official/`,
  2026-11-24) : B0-3, B0-4, B0-6 (saut), B0-7 PASS ; B0-5 ×1,09 / ×1,15 (D111 tenu) ; **B0-2 FAIL à 1 fil (0,954 an/s)**,
  PASS à 6 fils (2,373). Optimisation faite (`5e00f29`, cache de marée par pas) : 1,18 an/s à 1 fil en dev,
  hachages B0-4 identiques (revérifiés). Reste : mesure officielle B0-2 refaite (PC au repos), revue `reviewer`, verdicts D109 et D112 à l'owner,
  barrière, squash. Si l'optimisation ne suffit pas : retour owner avec les mesures (EF-04 (8)).
## Prochains lots

- Lot 0 : relevé agents automatique (CA-07, D89) ; banc B0 d'ADR-0029 ; données des lunes (Horizons `500@b`).
  En parallèle (D114) : lot 2a-2b, ombres Terre–Lune et Saturne–anneaux (`render-dev`).
- Lots 1 à 4 : chaîne physique, chaîne de rendu (en parallèle), interface, recette.

## En attente owner

Rien.

## Suivis

`docs/SUIVIS.md`, une ligne par point ; 9 suivis E1.1 absorbés par E1.2 (m9), points différés en section « E1.2 ».
Hors E1.2 : 5 ans/s plafonné à 1,8 an/s par la physique, test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si physique, constante ou tolérance change.
- Tests : agents par crate ; barrière complète par l'orchestrateur avant commit (`--no-fail-fast`, sortie gardée).
  Tests chronométrés en temps réel : exécutés seuls (`.config/nextest.toml`).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; l'orchestrateur pousse la branche ; fusion sur feu vert owner.
