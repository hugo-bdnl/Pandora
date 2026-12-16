# Statut du projet

_Mis à jour : 2026-12-16 (lot 3 d'E1.2 terminé, à présenter à l'owner)_

## Phase

**E1.2 : lunes, aplatissement, ombres et éclipses**, lots 0 à 3 faits, reste le lot 4 (recette). Branche d'étape :
`feat/e1.2-cadrage` (poussée) ; lot 3 sur `feat/e1.2-3` (non poussée). Cadrage : `docs/00-cadrage/perimetre.md` § E1.2 ;
spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (69 CA) ; architecture : ADR-0029 ; physique :
`docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`, `orientation-corps.md`, TOL-60 à TOL-80 ; décisions :
`docs/00-cadrage/decisions-owner.md` (D136 dernière).

## Cap

Vision v3 (D123 à D134) : l'utilisateur joue les dieux, la physique calcule, une IA décide pour les civilisations.
Livrables dans l'ordre E1 à E10 (`perimetre.md`). 60 fps par défaut, ≥ 30 fps « ultra » (D26).
Dépôt public, MIT OR Apache-2.0. 0 € en développement, qualité avant délai.
Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait (commité)

- **E1.1** close (D98, release `e1.1`) : `docs/specs/003-e1.1-systeme-solaire-natif.validation.md`.
- **Cadrage E1.2**, spec 004, physique, vision v3 ; audit du dépôt (`6817481`).
- **0a** relevé agents (`tools/agent_metrics`) ; **B0** banc de coût (D120).
- **1a** à **1h** physique des lunes, J2/J4, événements, formats v2, formes de collision (`6662c6e` à `169f0a5`).
- **2b** à **2e** rendu : aplatissement, ombres, textures des lunes, temps de lumière (`65bfc06` à `da5f05a`).
- **3**, sur `feat/e1.2-3` : 3a panneau, 3b notifications, 3c recherche et marqueurs, 3d fin de plage, 3e « non
  cartographié », 3g axes et rotation des corps (D136), 3f refus des fichiers d'avant les lunes et démo régénérée ; plus
  deux correctifs : atmosphère de la Terre aplatie, écran blanc près des lunes peu éclairées.

## En cours

Rien ; lot 3 à présenter.

## Prochaines étapes

1. Fusion du lot 3 dans `feat/e1.2-cadrage` (accord owner).
2. Build de développement figé après la première image (utiliser `--release` d'ici là).
3. EF-45 étendu si l'owner l'accepte, puis **lot 4** (recette).

## En attente owner

- Fusionner et pousser le lot 3 ?
- Signaler aussi la libération de la Lune terrestre et des lunes multiples (EF-45, `SUIVIS.md`) ? Recommandé, avant la
  recette.
- Accord avant de remplacer les images de référence touchées par les axes corrigés (`measurements/r2/`).
- Plus tard : campagne de mesure officielle ENF-05 (débit à 26 corps), PC au repos.

## Suivis

`docs/SUIVIS.md`, une ligne par point. Hors E1.2 : `target/` à nettoyer périodiquement ; 5 ans/s plafonné à 1,8 an/s par
la physique ; test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue, barrières et délégation : `.claude/agents/orchestrator.md` (owner, 2026-12-15).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`. Tests chronométrés : exécutés seuls.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; fusion et poussée sur feu vert owner.
