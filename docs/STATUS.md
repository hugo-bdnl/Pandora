# Statut du projet

_Mis à jour : 2026-12-16 (lots 3a à 3e, atmosphère de la Terre et exposition faits, lot 3f en cours)_

## Phase

**E1.2 : lunes, aplatissement, ombres et éclipses**, en conception. Branche : `feat/e1.2-cadrage`. Cadrage fait le
2026-11-23 : `docs/00-cadrage/perimetre.md` § E1.2 (lots 0 à 4, clôture C0 à C7), exigences EF-02, EF-04, EF-04b,
EF-45, EF-46, ENF-06 (`exigences.md`), succès S1.5 (`vision.md`), risques R12, R27 à R31. Architecture : ADR-0029
(lunes en sous-systèmes planétocentriques), acceptée sans condition après le banc B0 (D120). E1.1 close (D98, `aea07f0`,
release `e1.1`). Spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (69 CA, acceptée). Physique :
`docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`, TOL-60 à TOL-80. Décisions owner :
`docs/00-cadrage/decisions-owner.md` (D136 dernière).

## Cap

Vision v3 (D123 à D134, `vision.md`) : simulateur d'univers natif où l'utilisateur joue les dieux ; la physique calcule,
une IA décide pour les civilisations et raconte. Ordre strict en livrables autonomes : E1 système solaire + événements,
E2 création, E3 galaxie, E4 surfaces, E5 biosphère, E6 évolution, E7 civilisations et IA, E8 géopolitique, E9 expansion,
E10 physique spéculative (`perimetre.md`). 60 fps par défaut, ≥ 30 fps « ultra » (D26). Dépôt public, MIT OR Apache-2.0.
0 € en développement, qualité avant délai. Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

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

- **Vision v3** adoptée (D134) et reportée dans le cadrage ; docs, agents et skills mis au jour ; branches et tags
  périmés supprimés (archives `archive/*`). README public poussé sur `main` ; candidature Claude for OSS envoyée le
  2026-12-08 (D132). Description longue du projet abandonnée (inutile).
- **Audit du dépôt** (2026-12-08) : constats 1 à 4 corrigés (`6817481`, fusionné et poussé ; `physics-dev`, revue et contre-revue
  `reviewer`, barrière 2398/2398). Plafond de 512 corps massifs par région (membres de
  sous-systèmes comptés), compteurs bornés, `Imported` après les `EventSkipped`, `rebuild` raté restaure `creations`.
  Garde-fous de test du budget de rejeu passés à 15 s (suivi R0). Constat 5 et omis : `SUIVIS.md`.
- Fusionnés et poussés : **1a** passage au corps (`6662c6e`) ; **1b** J2/J4 (`8cef880`) ; **1c** sous-systèmes niveau
  `sim` (`85a8449`) ; **1d** sous-systèmes dans `world::region` (`a3939fd`, 2026-12-01 ; Mars au barycentre 4,
  TOL-68 (b), ADR-0029 amendements 3 et 4) ; **1e** vue de publication avec les membres, temps de lumière,
  événement sur un membre (`9e9be6f`, ADR-0029 amendement 5) ; **1f** événements sur les lunes, contact sur l'ellipsoïde,
  Roche sur les membres (`e77e32a`, 2026-12-03, ADR-0029 amendement 6) ; **1g** formats v2, refus
  `pre-moons`, champ zonal stocké et haché, budget de rejeu 25 M (`f38276a`, 2026-12-03, ADR-0014 et 0027 amendés) ; **2b** Saturne aplatie au rendu, ombres
  Saturne ↔ anneaux (`65bfc06`, 2026-12-03) ; **2c** forme aplatie de toutes les planètes, ombres des paires avec les
  lunes (`cb919a0`, 2026-12-09 ; référence `measurements/r2/3_saturn_rings.png` revalidée par l'owner).
- **1h** formes de collision aplaties de Mercure, la Terre et Mars, aussi sans sous-système ; TOL-78 (a′) ≤ 3 cm
  (`astrophysicist`) ; test du rendu sur la forme de collision (`169f0a5`, barrière 2414/2414, fusionné et poussé).

- **2d** textures des 12 lunes et Pluton conforme, zones non cartographiées neutres (D105, D135) : fusionné et poussé le
  2026-12-15 (`effcd63`).
- **2e** temps de lumière dans le rendu des ombres (CA-122) : fusionné et poussé le 2026-12-15 (`da5f05a`) ; barrière
  complète 2437/2437 ; récepteur pris au centre validé (`ombres-eclipses.md` § 2). Le lot 2 est terminé.
- **3** interface (`ui-dev`, branche unique `feat/e1.2-3`, 3a à 3f à la suite, un commit, une revue et une barrière par
  sous-lot) : 3a (panneau EF-10), 3b (notifications EF-45) 3c (recherche, sélection, libellés de marqueurs) et 3d (fin de plage, balayage, CA-138, CA-139) faits ; atmosphère de la Terre alignée sur l'ellipsoïde (régression du 2c) corrigée ; 3e (étiquette « non cartographié », CA-136) fait ; exposition des surfaces peu éclairées corrigée (écran blanc près de Miranda) ; **3f en cours** (`physics-dev`). Fusion du lot 3 entier sur feu vert owner.

## Prochains lots

- 3f (régénère la démo), **3g orientation des corps** (D136, CA-128 ; modèle fait, `docs/physics/orientation-corps.md`) ; 4 (recette).

## Défauts du produit à corriger avant la recette

- Orientation des corps non appliquée (lot 3g, D136) ;
  build de développement figé après la première image (utiliser `--release`). Détail : `SUIVIS.md`.

## En attente owner

- Fin du lot 3 : signaler aussi la libération de la Lune terrestre et des lunes multiples (EF-45, `SUIVIS.md`) ? Recommandé,
  avant la recette.
- Plus tard : campagne de mesure officielle ENF-05 (débit à 26 corps), PC au repos.

## Suivis

`docs/SUIVIS.md`, une ligne par point ; 9 suivis E1.1 absorbés par E1.2 (m9), points différés en section « E1.2 ».
Hors E1.2 : `target/` à nettoyer périodiquement (76 Go le 2026-12-09) ; 5 ans/s plafonné à 1,8 an/s par la physique, test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue : une passe `reviewer` Opus par lot ; `astrophysicist` seulement si physique, constante ou tolérance change.
- Tests : agents par crate ; barrière de lot (crates touchées, dépendantes et `pandora-lab`) ou complète selon
  `.claude/agents/orchestrator.md` (owner, 2026-12-15) ; `--no-fail-fast`, sortie gardée.
  Tests chronométrés en temps réel : exécutés seuls (`.config/nextest.toml`).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; l'orchestrateur pousse la branche ; fusion sur feu vert owner.
