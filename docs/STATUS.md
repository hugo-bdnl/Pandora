# Statut du projet

_Mis à jour : 2026-12-24 (E2.1 terminée, cadrage d'E2.2 en préparation)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : close, fusionnée dans `main` et poussée (D175, D176). **E2.2 Astres vivants** : préparation du cadrage.
Décisions : `docs/00-cadrage/decisions-owner.md` (D184 dernière).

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
**E2.2**, branche `docs/e2.2-cadrage` : `docs/00-cadrage/preparation-e2.2.md` (fait) et
`docs/physics/options-e2.2.md` (fait, § 7 : dates lointaines et chaos, D176). Rien n'y est décidé. En cas d'écart entre les deux,
le § 7.7 de l'étude physique l'emporte (Q6, Q7, m6, m13, b6, b13).

## Prochaines étapes

1. Tranché : siècles à 10 000 ans, puis bonds de milliards d'années (D178) ; un futur par graine, éventail ensuite (D177).
   Toute la partie vieillit (D179) ; deux livrables E2.2a puis E2.2b (D180) ; curseur d'âge (D181) ; planètes créées redessinées (D182).
2. Périmètre, exigences et risques écrits (`perimetre.md` § E2.2a et § E2.2b). Moteur mesuré jusqu'à 10 000 ans
   (`measurements/e22-entree/LECTURE.md`). Modèle physique d'E2.2a écrit
   (`docs/physics/evenements-astres.md`, `TOL-89` à `TOL-98`) ; ADR-0033 (temps au-delà de 2076) accepté (D183, D184).
3. Spec 006 d'E2.2a (`docs/specs/006-e2.2a-evenements-avance.md`, 45 CA) proposée ; après accord, lots A0 puis A1.1.

## En attente owner

Valider la spec 006 ; aspect d'un amas de débris avant E2.3 (QO-1). Owner absent jusqu'au 2026-12-28 environ.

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
