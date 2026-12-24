# Statut du projet

_Mis à jour : 2026-12-24 (E2.1 close, E2.2a lancée)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : close, fusionnée dans `main` et poussée (D175, D176). **E2.2a** (événements, visiteurs, avance longue) : spec 006 acceptée, développement.
Décisions : `docs/00-cadrage/decisions-owner.md` (D186 dernière).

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

**E2.1** : terminée, 44 CA sur 44 (`docs/specs/005-e2.1-createur.validation.md`, CA-195 sans vidéo, D175).
Campagne `measurements/e21-final/official/LECTURE.md`. Version jouable `D:\Projects\Pandora-jeu\Pandora-0.2.0\pandora.exe` (hors dépôt).
**E2.2a**, branche `feat/e2.2a` : spec `docs/specs/006-e2.2a-evenements-avance.md` (45 CA), physique `evenements-astres.md`, ADR-0033 (amendé),
mesures `measurements/e22-entree/LECTURE.md`. En cours : **A0** fichiers d'E2.1 figés (`qa-engineer`) ; points PO-1, 3, 6 et 8 (`astrophysicist`).

## Prochaines étapes

1. A0, puis A1.1 (axe de la Terre d'abord, puis bornes de dates), A1.2 à A1.6 : avance longue.
2. A2 rapport, A3 rupture, A4 supernova, A5 visiteurs, A6 recette.
3. E2.2b (vie des étoiles, bonds) : modèle physique et spec après E2.2a. Décisions D177 à D182.

## En attente owner

Rien. Fusion et poussée d'E2.2a : à sa clôture. Owner absent jusqu'au 2026-12-28 environ, répond par messages.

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
