# Statut du projet

_Mis à jour : 2026-12-24 (lot 5 clos, lot 6 en cours)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : spec acceptée, phase **Recette**, lot 6 (`docs/00-cadrage/perimetre.md` § E2.1).
Décisions : `docs/00-cadrage/decisions-owner.md` (D174 dernière).

## Cap

Vision v3 (D123 à D134) : l'utilisateur joue les dieux, la physique calcule, une IA décide pour les civilisations.
Livrables dans l'ordre E1 à E10 (`perimetre.md`). 60 fps par défaut, ≥ 30 fps « ultra » (D26).
Dépôt public, MIT OR Apache-2.0. 0 € en développement, qualité avant délai.
Machine de référence : PC owner (Ryzen 5 5500, RX 6700).

## Fait

- **E1.1** système solaire natif : `docs/specs/003-e1.1-systeme-solaire-natif.validation.md`, release `e1.1`.
- **E1.2** lunes, aplatissement, ombres et éclipses : spec `docs/specs/004-e1.2-lunes-ombres-eclipses.md`, rapport
  `004-e1.2-lunes-ombres-eclipses.validation.md` (70 CA : 64 PASS dont 3 sur décision, 3 consignés, 3 écarts acceptés), ADR-0029,
  physique `lunes-et-aplatissement.md`, `ombres-eclipses.md`, `orientation-corps.md`. Barrière finale 2719/2719.
- **Campagne de performance 4c n° 3** sur `56056d4` : aucun recul, réserve R3 levée (`measurements/4c/official-n3-56056d4/LECTURE.md`).
- Vidéo de recette : release `e1.2-video-0.1.1`. Version jouable : `D:\Projects\Pandora-jeu\Pandora-0.1.1\pandora.exe` (hors dépôt).

## En cours

**E2.1**, branche `feat/e2.1-0` (réunit tout), spec `docs/specs/005-e2.1-createur.md`. Lots 0 à 5 faits, relus et essayés dans le
produit (D166 à D174). Barrière complète 3046/3046.
**Lot 6 Recette** : rapport `005-e2.1-createur.validation.md`, outils `tools/e21f/`, protocole `measurements/e21-final/PROTOCOLE.md`
(`qa-engineer`). Risques : fil de rendu (1,98 ms pour 2,0) et démarrage (4,97 s pour 5).

## Prochaines étapes

1. Répétition de la campagne, puis commit gelé : niveau lent et campagne officielle (autorisée, D171).
2. Couverture, captures et vidéo (CA-195, à valider par l'owner), rapport final.
3. Feu vert owner, puis fusion dans `main` et poussée. E2.3 gagne l'impact vu de l'espace (D173, EF-61).

## En attente owner

Fusion et poussée d'E2.1, une fois la recette faite. Owner absent (D171) ; PC au repos jusqu'au 2026-12-28 au moins.

## Suivis

`docs/SUIVIS.md`, une ligne par point. À retenir : fenêtre blanche au lancement ; impact de la démo du côté sombre de la Lune ; baisse de
débit du PC à expliquer (D145) ; Obéron (D143) ; test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- L'owner aime qu'on lui explique les concepts compliqués quand on les aborde (2026-12-24) : court, clair, exact.
- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue, barrières et délégation : `.claude/agents/orchestrator.md` (owner, 2026-12-15).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`. Tests chronométrés : exécutés seuls.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; fusion et poussée sur feu vert owner.
