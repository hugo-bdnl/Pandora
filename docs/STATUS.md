# Statut du projet

_Mis à jour : 2026-12-19 (lot 4c prêt : campagne de performance à lancer par l'owner)_

## Phase

**E1.2 : lunes, aplatissement, ombres et éclipses**, lots 0 à 3 faits, lot 4 : 4a, 4b faits, 4c prêt. Branche d'étape :
`feat/e1.2-cadrage` (poussée, lot 3 fusionné : `c515e40`). Cadrage : `docs/00-cadrage/perimetre.md` § E1.2 ;
spec : `docs/specs/004-e1.2-lunes-ombres-eclipses.md` (70 CA) ; architecture : ADR-0029 ; physique :
`docs/physics/lunes-et-aplatissement.md`, `ombres-eclipses.md`, `orientation-corps.md`, TOL-60 à TOL-80 ; décisions :
`docs/00-cadrage/decisions-owner.md` (D138 dernière).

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

- **4a** recette hors performance faite au commit `66062a7` (`measurements/4a/verdicts.md`) : 47 PASS, 3 FAIL
  (CA-160 durée des tests → D138 ; CA-98 relevé agents incomplet ; CA-161 test ignoré `j12` : course dans le test, corrigé).
- **4a-bis** fait (D138) : tests en deux niveaux, courant 2608 tests en 4 min 13 s, lent 44 tests en 16 min 17 s ;
  `ca114c` n'écrit plus dans l'arbre ; tests Python verts sur un clone neuf.
- **4b** fait : banc physique long (`569b6f3`) puis correctif « option A » (`8ac8749` : GM système DE440 au barycentre,
  résidu `δ_B` ; Soleil + 10 ans 3,04 → 0,39 km) : CA-102, CA-104, CA-114 (b) PASS, CA-103 PASS (Obéron C7)
  (`measurements/4b/verdicts.md` § 8). Revue ×2 et astrophysicist faites ; barrière complète et niveau lent verts.
  Parties d'avant 4b refusées (message traduit) ; démo locale régénérée.
- **4c** (branche `feat/e1.2-4c`, non poussée) : crochet `--load-scene` (CA-158), campagne `tools/q4c` (CA-150 à
  CA-159, CA-127, CA-96 ; protocole `measurements/4c/PROTOCOLE.md`), instrumentation I-1 à I-5 ; revue ×3 faite,
  barrière complète verte (2650 tests). **Bloquant : campagne officielle à lancer par l'owner, PC au repos (~1 h 40).**
  Indicatif (PC chargé) : monde à 26 corps + 10⁴ masses-tests ≈ 0,88 an/s (risque FAIL CA-150 / CA-159), CA-156
  rapport 1,08 à 1,36 pour 1,2, CPU actif du rendu ~4,5 ms pour 2 ms (CA-151, FAIL probable).
- **Suite** : 4d captures (accord owner), 4e démo, 4f rapport.
- Version jouable pour l'owner : `D:\Projects\Pandora-jeu\Pandora-0.1.0\pandora.exe` (dossier portable, hors dépôt) ; zip en pré-version GitHub `e1.2-preview-0.1.0`.

## Prochaines étapes

1. **Lot 4** (recette).

## En attente owner

- Accord avant de remplacer les images de référence touchées par les axes corrigés (`measurements/r2/`).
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
