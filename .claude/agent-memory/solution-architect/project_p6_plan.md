---
name: p6-plan
description: Plan P6 (apparition, contacts, impacts, Roche) écrit 2026-11-11 + ADR-0023 Proposé ; choix clés et questions ouvertes
metadata:
  type: project
---

Plan `docs/architecture/plan-p6.md` (2026-11-11) + ADR-0023 (Proposé) : survenues `occurrences_until` puis
`resolve_contact` (monde aligne toutes les régions), production massive arrêtée au contact massif, `seq` de simulation
≥ 2⁶³, visée par `StateLookup::aimed_state` (bac à sable), Roche sans état (périastre osculateur à deux corps).
Sous-lots P6a, P6b, P6c1, P6c2, P6d1, P6d2, P6e1, P6e2, P6f, en 5 vagues de 2 agents (worktrees), ≈ 4,75 j contre 4.

**Why:** la branche TS de référence n'a aucun code d'impact (C1) ; `spawned` (un seul rôle) incompatible avec EF-21 →
retirée ; refus O-2 levé (impact à t_e) ; CA-45 mesuré depuis l'hôte, U3 refait par l'UI.

**How to apply:** en attente owner : Q1 masse-test sans masse qui percute (reco : absorption sans transfert), Q2 charge,
acceptation ADR-0023. Astrophysicist : A1 marge 1 m / 8 itérations, A2 Roche, A3 préséance des rôles, A4 domaine de
visée (≤ 1 an), A5 masse = gm sinon G·mass. Après livraison : aligner contrat-api, sequences § 4, workspace. Lié : [[p5d-plan]].
