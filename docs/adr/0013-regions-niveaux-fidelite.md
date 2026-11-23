# ADR-0013 : Niveaux de fidélité — régions indépendantes, un propagateur par région

- Statut : Accepté (2026-10-21, décision owner D41 ; révision 2 après revue adverse : M10)
- Décideurs : owner (Hugo), solution-architect ; à relire : astrophysicist, physics-dev

## Contexte
ENF-22 : chaque région (système, groupe d'objets) a un niveau de fidélité, au minimum N-corps, orbites
analytiques, figé ; changeable à l'exécution ; affiché (EF-44). Critère : un système fictif à 1 pc en analytique
laisse les trajectoires du système solaire en N-corps **bit-identiques** ; passage analytique → N-corps : saut de
position ≤ 1 m. Liés : ENF-21 (repère multi-échelles, règle 2 d'ADR-0010), ENF-10 (interface d'intégrateur),
ADR-0009 (masses-tests), ADR-0005 (tout changement d'état passe par un événement). Constat d'ADR-0008 : dans un
IAS15 global, le pas adaptatif dépend de tous les corps intégrés ensemble.

## Options considérées
| Option | Pour | Contre | Sources |
|---|---|---|---|
| **A. Régions indépendantes : origine `UniversePos` + repère local f64 + un `RegionPropagator` (N-corps, analytique, figé) ; aucune force entre régions en E1.1** | Bit-identité ENF-22 par construction (le système solaire n'intègre rien d'autre) ; précision locale f64 dans chaque région (ENF-21) ; niveau = choix du propagateur | Pas d'interaction entre régions (champ de marée galactique, rencontres stellaires) : à traiter en E3 | ADR-0008 (§ option A), ENF-22 |
| B. Un intégrateur global, niveau par objet | Interactions entre tous les objets | Le pas d'IAS15 dépend des objets analytiques ajoutés : ENF-22 échoue (même mécanisme qu'EF-03 avec l'option A d'ADR-0008) ; f64 global insuffisant à 1 pc avec précision mm | ADR-0008 |
| C. Hiérarchie couplée (coniques raccordées, couplage de marée entre niveaux) | Physiquement plus complet | Conception d'E3, sans besoin en E1.1 ; couplage à valider par l'astrophysicist | — |

## Décision
**Option A**, extensible vers C par un nouvel ADR en E3.

1. `Region { id, origin: UniversePos, fidelity, primary }` dans `model` ; propagateurs dans `world::region`.
   Position universelle d'un objet = `origin.try_add(position locale)`. Système solaire : une région, origine =
   position galactique du Soleil sourcée en A1 (CA-50) ; repère local ICRF barycentrique (ADR-0003).
2. Niveaux : `NBody` (IAS15 massif + masses-tests ADR-0009) ; `Analytic` (chaque objet suit une conique autour
   du primaire de la région, `sim::kepler`, transcendantes `det_math`) ; `Frozen` (états constants, temps sans
   effet).
3. Changement de niveau = événement `set-fidelity` (primitive `Change::SetFidelity`), donc journalisé, rejouable,
   annulable, sauvegardé. À l'instant t de l'événement, le nouveau propagateur est initialisé depuis
   `ancien.state(i, t)` pour chaque objet : vers N-corps, l'état est recopié bit à bit (saut nul) ; vers
   analytique, les éléments osculateurs sont calculés depuis cet état (saut ≤ arrondi, testé ≤ 1 m).
4. Ordre déterministe : régions avancées dans l'ordre de `RegionId`, chacune jusqu'au même instant cible ; un
   événement ne touche que sa région. Snapshot du monde = snapshots de toutes les régions au même instant.
5. Le niveau de chaque région est publié dans `FrameState` / `UiView` et affiché (EF-44).

## Preuves, par lot
- **P7** (appels directs) : deux mondes, avec et sans région fictive à 1 pc en `Analytic`, hachage du système
  solaire identique ; changement de niveau par appel direct au propagateur : saut ≤ 1 m.
- **P5** (CA-51, chemin par événement) : événement `set-fidelity` planifié, appliqué à son instant exact, annulé
  (EF-15) et rejoué ; hachages identiques ; niveau publié dans `FrameState`.

## Conséquences
- Plus facile : CA-51 direct ;
  futures régions (systèmes générés en E3) sans toucher au système solaire.
- Plus difficile : un objet qui passe d'une région à l'autre (E3) demandera une primitive de transfert.
- Risque : l'absence de couplage entre régions est une simplification physique ; elle est sans effet en E1.1
  (une seule région réelle) et doit être signalée « non modélisé » dès qu'une seconde région réelle existe.

## Amendement (2026-11-23, ADR-0029, D109)

Règle 2 précisée ([ADR-0029](0029-sous-systemes-planetocentriques-lunes.md) point 1) : une lune intégrée dans un sous-système n'est pas une région ; la région du système solaire reste unique, avec un seul niveau. Au niveau `Analytic`, le **primaire d'une lune est sa planète**, pas le primaire de la région ; le barycentre du système suit sa conique autour du Soleil. Formules et tolérance (analogue à `TOL-41`/`TOL-42`) : astrophysicist. Les règles 1, 3, 4 et 5 sont inchangées.
