---
name: u2-plan
description: Lot U2 (interface) livré 2026-11-14 à e00a001 (1489/1489) ; ADR-0024 accepté D72 avec notes de livraison ; A-4..A-9, W-3, W-4 insérés ; écarts plan § 10 L1-L16
metadata:
  type: project
---

Plan `docs/architecture/plan-u2.md` écrit 2026-11-14 sur `3fafec4`, **livré le 2026-11-14** (code `e00a001`, barrière
1489/1489). Décisions : Q1 = C (D72, ADR-0024 accepté), Q3 = A (D73), Q2/Q4/Q5 = A (orchestrateur). Clôture faite :
contrat révision 5 (A-4..A-9, `HostHandle::state_of(id, t) -> Option<(SelectedState, bool)>`, `present_tdb_s`,
`clock`, `earliest_tdb_s`, `JumpDropsChanges { loss, target_tdb_s }`, `Modified { rule }`), workspace W-3/W-4,
ADR-0024 « Notes de livraison » (section ajoutée, texte accepté non réécrit), plan § 10.

**Why:** chaque lot U se clôt par un commit docs qui aligne plan, contrat, workspace sur le code (modèle U1 `8dd3c14`).

**How to apply:** pour U3/U4, reprendre le même format (statut en tête, § 10 tableau Prévu/Livré, amendements
insérés « corrigés d'après le code »). Pièges vus : les libellés W-n des amendements de plan entrent en collision
avec les points ouverts W-1..W-6 du § 6 de `workspace-e1.1.md` (note de désambiguïsation ajoutée au § 3) ; les lots
U débordent leurs fichiers (U2 a touché `shell.rs`, `render/markers`, `world/error.rs`) : vérifier `git diff --stat`
du lot. Écarts restants : `pick` sans `is_occluded`, clé distincte pour la notice D57 Info, `log` absent d'i18n/ui,
HostHandle `time_tdb_s`/`state_hash`/`set_scenario_config`/`imported_view` absents du contrat. Lié : [[u1-plan]].
