# Statut du projet

_Mis à jour : 2026-12-30 (E2.2a : A6 recette en pause, reprise dans une nouvelle conversation)_

## Phase

**E1 close** (E1.1 : D98 ; E1.2 : D146), fusionnée dans `main`. **E2.1 Créateur** : close, fusionnée dans `main` et poussée (D175, D176). **E2.2a** (événements, visiteurs, avance longue) : spec 006 acceptée, développement.
Décisions : `docs/00-cadrage/decisions-owner.md` (D199 dernière).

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
mesures `measurements/e22-entree/LECTURE.md`. Faits : A0 (fichiers d'E2.1 figés), A1.1 (dates jusqu'en 12 077, axe de la Terre), A1.2 (saisie des dates), A1.3 (avance côté moteur), A1.4 (avance de plus de 100 ans : lunes gardées, astéroïdes replacés, retour au départ), A1.5 (écrans de l'avance, précision affichée), A1.6 (recette : `measurements/e22a-avance/LECTURE.md`), critères 225 à 227 tenus. A2a (calcul du rapport de système, albédos des corps réels). A2b (écran du rapport, vu à l'écran). A3a (rupture par marée, forcée et « Détruire », côté moteur, critères 231 à 235) et règle de l'hôte corrigée. A3r et A3b (amas gris, écran de la rupture, critères 231 à 236), vus à l'écran. Dernière barrière complète : 3414/3414.
A4 (supernova forcée : moteur, aspect du reste, écran, critères 237 à 245), vue à l'écran. A5a (visiteurs réels et inventés, côté moteur, `TOL-94`, `95`, `106` ). A5b (écran des visiteurs, critères 246 à 251), vu à l'écran. « Voir le passage » cadre le Soleil et la trajectoire (D199), vu à l'écran. **A5 clos.** Avant A6 : fausses intrusions après une impulsion corrigées (`lunes-et-aplatissement.md` § 6.0 ; 120 ans en 8,6 s au lieu de 445), hachage d'état à l'instant présent, partie avec astéroïde créé juste après un événement massif rouverte.
Branche poussée au fil des étapes (D197) ; `main` : accord owner.
**E2.3, E2.4** : préparés, choix D187 à D195, écarts avec E2.2 dans `preparation-e2.3.md` § 8 et `preparation-e2.4.md` § 7 ; `effets-visuels.md` validé (2026-12-27, `TOL-100` à `TOL-105`).
Physique d'E2.2a : Points physiques PO-1, 3, 6, 8, 10 et 11 clos.

## Prochaines étapes

1. **A6 recette, en pause (owner, 2026-12-30)** ; accord owner pour `main` ensuite. Travail de l'agent QA dans le dernier commit `wip:` de `feat/e2.2a`, **local, non relu, non poussé** (à regrouper avant de pousser). Journaux et scripts : `.cache/reprise-a6/` (`a6_*.log`, `gate6.sh`, `un_seul_cargo.py`, `fg.ps1`).
   - Joué : niveau courant 3420/3421 (l'échec, `e22a_section6_texts`, repris ensuite), niveau lent 63/63, Python 763 dont 1 échec corrigé depuis (`e22f`, 10/10), clippy ×2 et fmt propres. Solution de 3I relue chez JPL, inchangée. CA-252 : deux tests écrits.
   - Couverture : tests joués (1777/1778), rapport non produit ; données dans `D:/Projects/pandora-cov-target`. Échec `u4_replay_budget::n3b_*`, test chronométré, vert en niveau courant : ralenti par l'instrumentation ? à vérifier.
   - Reste : relire tests et outils ; remplir les `@@…@@` de `006-e2.2a-evenements-avance.validation.md` ; `couverture/LECTURE.md` (≥ 80 %) ; CA-253, TX-50 : la phrase entière n'est pas affichée, son contenu l'est (colonne, légende et limites de l'onglet « Énergie reçue ») : proposition, amender la spec plutôt que le code ; § 5 de la spec, étoile A sans reste (protocole § 6).
   - CA-254 : jamais lancée. `measurements/e22a-final/PROTOCOLE.md` : répétition (≈ 30 min), commit propre, campagne (≈ 1 h 10). L'accord donné le 2026-12-30 a été suivi d'une pause : redemander si le PC est libre, aucun agent ni `cargo` actif.
   - Puis captures KA5 (reste, amas, visiteur) à valider par l'owner, démonstrations CA-223 et CA-251, barrière complète et niveau lent à la clôture. A4 enregistre les données d'E2.3 (PO-11).
2. E2.2b (vie des étoiles, bonds) : modèle physique et spec après E2.2a. Décisions D177 à D182. À la fin d'E2.2 : essai du produit par l'owner, puis reprise selon ses remarques, surtout visuelles (D198).
3. E2.3, puis V1 (vues en longueurs d'onde), puis E2.4 en quatre parties. Carte (D196) : à discuter au cadrage.

## En attente owner

R51 présenté le 2026-12-28 : 10 000 ans en 3 min au lieu d'une minute et demie, proposition de garder. Fusion d'E2.2a dans `main` : à sa clôture.

## Suivis

`docs/SUIVIS.md`, une ligne par point. À retenir : fenêtre blanche au lancement ; impact de la démo du côté sombre de la Lune ; baisse de
débit du PC à expliquer (D145) ; Obéron (D143) ; test `u4_demo_plays_without_intervention` intermittent.

## Règles d'équipe

- L'owner aime qu'on lui explique les concepts compliqués quand on les aborde (2026-12-24) : court, clair, exact.
- Seul rédacteur de `assets/LICENSES.md`, `data/sources.json` et `decisions-owner.md` : l'orchestrateur.
- Revue, barrières et délégation : `.claude/agents/orchestrator.md` (owner, 2026-12-15).
- 2 agents en parallèle max ; un seul compile ; `CARGO_BUILD_JOBS=4` et `NEXTEST_TEST_THREADS=4` (16 Go de RAM, plantages du PC des 24 et 27/12). Tests chronométrés : exécutés seuls.
- Mesures : machine au repos, `PANDORA_MACHINE` posée ; une campagne = un commit.
- Git : une branche par lot ; fusion et poussée sur feu vert owner.
