---
name: p6-plan
description: Plan P6 (apparition, contacts, impacts, Roche) 2026-11-11 ; ADR-0023 ACCEPTÉ (D63), Q1 absorption (D62), réponses A1-A5 intégrées
metadata:
  type: project
---

Plan `docs/architecture/plan-p6.md` (2026-11-11, révisé le jour même) + ADR-0023 **Accepté (D63)** : survenues
`occurrences_until` puis `resolve_contact`, production massive arrêtée au contact massif, `seq` de simulation ≥ 2⁶³,
visée par `StateLookup::aimed_state` (bac à sable + vérification en marche avant), Roche sans état (R-1 à R-4
d'impacts.md). Sous-lots P6a…P6f en 5 vagues de 2 agents, 4,75 j acceptés.

**Why:** D62 = masse-test de masse inconnue → absorption sans transfert. Astrophysicist A1 marge 1 m = 8 ulp (`TOL-54`),
arrêt de bissection `t_mid == t_lo/hi` ; A3 deux rôles (survivant = préséance, cible des lois = plus lourd,
`impact-survivor-lighter`) ; A4 libération mutuelle, Gram–Schmidt, `AimFailed` ; A5 `modify-body` couple mass/gm sur
masse-test. `world` ne dépend pas de `content` → masse d'impact dans `sim::tidal::impact_mass_m3_per_s2`.

**How to apply:** P6b en cours sur l'ancienne version : seul changement P6b = `first_inward_crossing` en temps absolu +
règle d'arrêt (test b12). Après livraison : aligner contrat-api, sequences § 4, workspace. Lié : [[p5d-plan]].
