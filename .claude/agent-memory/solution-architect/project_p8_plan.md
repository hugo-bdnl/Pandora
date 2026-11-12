---
name: p8-plan
description: Plan P8 (export/import scénario) 2026-11-13 ; 7 sous-lots 4 vagues 2,5 j ; Q1 reprise à la date, Q2 amendements A-14/A-19 en attente owner
metadata:
  type: project
---

Plan `docs/architecture/plan-p8.md` (2026-11-13, HEAD bd617b4). Sous-lots P8a (scenario+events+i18n) ∥ P8b0
(empreintes) ; P8b (world_scenario) ∥ P8e (fuzz maison) ; P8c (CLI) ∥ P8d (hôte) ; P8f (démo, CA-54 en commit seul,
mesures). 2,5 j contre 1,5 j en spec (orchestrateur doit accepter).

**Why:** écarts trouvés : contrat `from_scenario(root, ds, ..)` ne choisit pas le jeu de masses-tests ; `to_scenario`
ne connaît ni build ni horloge ; World jetait `InitialConditions.digests` (phrase ADR-0019 fausse) ; `EventLog::with`
O(n) → import O(n²) ; HostNotice matché exhaustivement dans app (pas de nouvelle variante possible sans casser ui-dev) ;
cargo-fuzz exige nightly (toolchain figée 1.99 stable) → fuzzer à mutations maison dans world/tests.

**How to apply:** owner Q1 (charger = reprendre à present_tdb_s, recommandé A) avant P8d ; Q2 (champs present_tdb_s,
test_mass_set, sha hex, build_id vide = démo neutre) avant P8f. Après livraison : aligner contrat-api, ADR-0014/0019
(textes A-14/A-19 au § 3.3), workspace, sequences. Lié : [[p6-plan]].
