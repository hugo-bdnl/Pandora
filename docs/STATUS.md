# Statut du projet

_Mis à jour : 2026-12-22 (recette rejouée, rapport 4f rédigé ; E1.2 attend la vidéo)_

## Phase

**E1.2 : lunes, aplatissement, ombres et éclipses**, lots 0 à 3 faits, lot 4 : 4a à 4d faits. Branche d'étape :
`feat/e1.2-cadrage` (poussée, lots 3 à 4d et l'avancement de 4e et 4f fusionnés). Cadrage : `docs/00-cadrage/perimetre.md` § E1.2 ;
spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (70 CA) ; architecture : ADR-0029 ; physique :
`docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`, `orientation-corps.md`, TOL-60 à TOL-80 ; décisions :
`docs/00-cadrage/decisions-owner.md` (D143 dernière).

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
- **3** (fusionné et poussé le 2026-12-17) : 3a panneau, 3b notifications, 3c recherche et marqueurs, 3d fin de plage, 3e « non
  cartographié », 3g axes et rotation des corps (D136), 3f refus des fichiers d'avant les lunes et démo régénérée ; plus
  deux correctifs : atmosphère de la Terre aplatie, écran blanc près des lunes peu éclairées.
- **3h** (D137, CA-147, fusionné et poussé) : lune libérée aussi signalée pour la Lune terrestre, plusieurs
  lunes au même instant et une lune d'un système dissous.

## En cours

- **4a** recette hors performance (`measurements/4a/verdicts.md`) ; **4a-bis** tests en deux niveaux (D138).
- **4b** banc physique long et correctif « option A » (`measurements/4b/verdicts.md` § 8). Parties d'avant 4b refusées.
- **4c** campagne de performance n° 2 (`measurements/4c/verdicts.md`), fusionné et poussé ; CA-156 écart accepté (D139) ;
  CA-158 consigné (0,165 an/s), écart accepté (D142).
- **4d** captures (`measurements/4d/README.md`), fusionné et poussé : cinq captures validées (CA-123, D140),
  `T_aer` calé à 0,12, références CA-60 n° 1, 2, 3 et 5 remplacées (CA-162), test sur la scène du produit, faux liseré
  bleu des anneaux de Saturne corrigé. Une revue faite, défauts majeurs corrigés.
- **4e**, branche `feat/e1.2-4e` (`measurements/4e/README.md`) : écarts présentés (D141, D142), version 0.1.1 construite ;
  bloqué par la vidéo de l'owner (CA-145, CA-146, et Terre et Uranus pour CA-128).
- **4f**, même branche : `docs/specs/004-e1.2-lunes-ombres-eclipses.validation.md`, 62 CA acquis sur 70 (CA-103 accepté, D143), 8 en
  attente. Jeu complet 2719/2719 à `22c9191`, tests longs, éclipses et fuzz rejoués (`measurements/4f/`) ; test `p5d_host` et
  débordement de mémoire GPU des tests corrigés ; relevé agents reconstruit (`--lots`).
- Version jouable pour l'owner : `D:\Projects\Pandora-jeu\Pandora-0.1.1\pandora.exe` (dossier portable, hors dépôt) ; zip de la 0.1.0 en pré-version GitHub `e1.2-preview-0.1.0`.

## Prochaines étapes

1. Vidéo, puis lignes 4e et 4f du relevé agents (CA-98, CA-165), volets M de CA-13, CA-14 et CA-67 (CA-162), rapport final, clôture.

## En attente owner

- 4e : jouer et filmer la vidéo (CA-145, CA-146), déroulé dans `measurements/4e/README.md`.
- CA-152 : présentation des captures plein écran de Saturne et Jupiter (0,594 et 0,116 ms, 165 fps).
- Plus tard : campagne de mesure officielle ENF-05 (débit à 26 corps), PC au repos.

## Suivis

`docs/SUIVIS.md`, une ligne par point. Hors E1.2 : `target/` vidé au-delà de 30 Go en fin de lot (règle d'hygiène disque, owner 2026-12-17) ; 5 ans/s plafonné à 1,8 an/s par
la physique ; test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue, barrières et délégation : `.claude/agents/orchestrator.md` (owner, 2026-12-15).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=6`. Tests chronométrés : exécutés seuls.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; fusion et poussée sur feu vert owner.
