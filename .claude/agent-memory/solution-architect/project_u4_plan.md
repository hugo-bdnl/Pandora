---
name: u4-plan
description: Plan U4 (sauvegarde/chargement UI, démo EF-30, import robuste) écrit 2026-11-15 ; Q1 rfd, Q2 vidéo hors git ; A-28..A-37, W-9..W-11 ; 3,05 j contre 1 j
metadata:
  type: project
---

Plan `docs/architecture/plan-u4.md` (2026-11-15, HEAD e448cd3). Sous-lots U4a couture → U4b (i18n, navigation) ∥ U4f
(physics-dev, fuzz hôte dans world/tests) → U4c (app, boîte rfd) ∥ U4d (ui menu/notices) → U4e (directeur démo) → U4g
(mesures, vidéo). 2,65 j ui-dev + 0,4 j physics-dev contre 1 j en spec.

**Why:** faits non évidents trouvés à la préparation :
- `app` n'appelait jamais `set_scenario_config` : build_id "unknown", aucune clé de message ni générateur acceptés ;
- le fichier démo est `paused: true`, warp 1 s/s, `view: null` → ne se joue pas seul ; directeur pur dans `ui::demo`
  piloté par la date affichée (pas l'horloge murale), fichier démo inchangé (régénéré au bit par la CLI) ;
- clés `world-scenario-*` déjà enregistrées (ligne SUIVIS périmée) ; reste `what` brut et `detail` serde en anglais ;
- `ImpactWatch` survit à un import (EventId d'un autre monde) → purge sur Imported/Rejected (A-37) ;
- pas de pause pendant la boîte : sinon `Settings::paused` enregistré serait faux ;
- rfd 0.18 (MIT, windows-sys 0.61 déjà dans le lock) : IFileDialog COM vérifié dans la source, async = fil dédié ;
  FOS_OVERWRITEPROMPT non posé explicitement, extension par défaut = 1re du filtre → normalisation `.pandora.json` ;
- egui-file-dialog 0.16 exige egui 0.37 (0.15 pour 0.36).

**How to apply:** numéros suivants libres : A-38, W-12. Owner Q1 (boîte native rfd, défaut C champ nom) avant vague 2,
Q2 (vidéo CA-46 hors git + release GitHub) avant vague 4. Lié : [[u3-plan]], [[p8-plan]].
