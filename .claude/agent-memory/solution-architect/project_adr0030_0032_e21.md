---
name: adr0030-0032-e21
description: ADR-0030 régions à l'exécution, 0031 sources de lumière multiples, 0032 astres créés (E2.1), Proposés le 2026-12-23, avec pièges de compatibilité et marges de budget
metadata:
  type: project
---

ADR-0030 à 0032 écrits le 2026-12-23, statut `Proposé` (acceptation owner attendue avant la spec E2.1).

- 0030 (lot 5 détachable) : `create-system` + `Change::AddRegion`, snapshot apparié par `RegionId`, origine 5e4 à 9e4 au, borne EF-09b inchangée.
- 0031 : liste `LightSource`, dominante par astre (éclairement reçu), autres étoiles sans ombre ; émission = fonction pure de t (prépare E2.2/E2.3).
- 0032 : nouveau type `create-body`, `spawn-body` v1 intact ; aspect réel par `horizons_id` ; « hors modèle » = `Speculative` + motif.

**Why:** une partie est refusée si un événement du journal n'a pas la version courante du schéma (`world_save.rs`) : monter la
version de `spawn-body` casserait les parties d'E1.2. Marges mesurées : 0,264 ms GPU ombres, 0,15 ms CPU fil de rendu.
**How to apply:** ne jamais monter une `schema_version` livrée sans migration au chargement des parties. À l'acceptation,
faire réviser `orientation-corps.md` § 1 et § 7 (astrophysicist). Vérifier le statut dans l'index avant de citer. Lié : [[adr0029-subsystems]], [[adr0028-publish-view]].
