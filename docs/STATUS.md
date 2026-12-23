# Statut du projet

_Mis à jour : 2026-12-23 (cadrage d'E2.1 terminé, D147 à D162)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : spec acceptée, phase **Développement**, lot 0 (`docs/00-cadrage/perimetre.md` § E2.1).
Décisions : `docs/00-cadrage/decisions-owner.md` (D162 dernière).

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

**Lot 0 d'E2.1**, branche `feat/e2.1-0` : fichiers E1.2 figés, faits (CA-167) ; noyau massif parallèle dès 64 corps et CA-168 faits, relus, commités (`d2731cc` ; aucun gain à 36 corps) ; banc d'entrée CA-169 conclu, **seuils D151 tenus dans les deux scènes** (`measurements/e21-entree/official-n2-32fc241/LECTURE.md`). Spec : `docs/specs/005-e2.1-createur.md`.

## Prochaines étapes

1. Lot 1 d'E2.1, physique (`physics-dev`), dès la réponse de l'owner sur la fluidité.
2. Lot 2, lumière (`render-dev`) ; avant : droit de redistribuer la table de Pecaut et Mamajek (`docs/SUIVIS.md`).

## En attente owner

Mouvement affiché quand le calcul ne suit pas (planète très serrée) : ~15 mises à jour par seconde et reculs de la date. PC au repos jusqu'au 2026-12-28 au moins.

## Suivis

`docs/SUIVIS.md`, une ligne par point. À retenir : fenêtre blanche au lancement ; impact de la démo du côté sombre de la Lune ; baisse de
débit du PC à expliquer (D145) ; Obéron (D143) ; test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue, barrières et délégation : `.claude/agents/orchestrator.md` (owner, 2026-12-15).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`. Tests chronométrés : exécutés seuls.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; fusion et poussée sur feu vert owner.
