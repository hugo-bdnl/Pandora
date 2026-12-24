# Statut du projet

_Mis à jour : 2026-12-24 (lots 3 et 4 d'E2.1 réunis, D167)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : spec acceptée, phase **Développement**, lots 3 et 3b (`docs/00-cadrage/perimetre.md` § E2.1).
Décisions : `docs/00-cadrage/decisions-owner.md` (D169 dernière).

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

**E2.1**, branche `feat/e2.1-0`, spec `docs/specs/005-e2.1-createur.md`. Faits et relus : lots 0, 1, 2, 4 (surfaces, D166).
**Lot 3** (interface, aperçu 3D, menu « Créer ») codé, relu, essayé. Règle D167 (étoile proche) codée et relue ; tests permanents de
`TOL-53b` v2 en cours (`physics-dev`, dossier principal).
**Lot 3b** (aide à la création, D169) codé et essayé : préréglages sourcés, comparaison à l'échelle, petit corps créé retrouvé, rejoint et
suivi jusqu'à l'impact (CA-208). Retouches en cours (`ui-dev`) : suivi du survivant après un impact, unités de rayon, catégorie, exposants. Pas encore relu.
Lots 3, 3b et 4 réunis sur `feat/e2.1-4` (`eb4691c`, dossier `D:/Projects/Pandora-lumiere`). Barrière complète et niveau lent **pas encore
rejoués depuis la réunion** ; `a_missing_full_set…` à revoir vert dans le dossier principal.

## Prochaines étapes

1. Relire et commiter les deux travaux en cours ; passe `reviewer` du lot 3b.
2. Réunir, barrière complète et niveau lent ; essai à l'écran avec une étoile à 2 au.
3. Lot 5 (système isolé), lot 6 (recette, campagne finale).

## En attente owner

Aspect des formulaires à préréglages (CA-207), sans urgence. PC au repos jusqu'au 2026-12-28 au moins.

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
