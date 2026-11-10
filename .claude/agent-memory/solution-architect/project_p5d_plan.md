---
name: p5d-plan
description: Plan du lot P5d (set-fidelity, hôte, app) écrit 2026-11-10, choix mineurs et constats d'état périmés de STATUS
metadata:
  type: project
---

Plan `docs/architecture/plan-p5d.md` (2026-11-10, Proposé, sans nouvel ADR) : S1 `PropagatorSnapshot::instantiate` +
`exact_states_at` + `earliest_readable = t_e` hors hachage ; S2 contenu `set-fidelity` ; S3 `world_fidelity.rs` ;
S4 hôte `Submit`/`SubmitNow`/`Cancel` à rappel ; S5 notices dans `app/product.rs` (render-dev).

**Why:** ADR-0021 Préalables P5d (reconstruire le propagateur depuis le snapshot), ADR-0022 point 5, ADR-0013 CA-51.
Constats : `content::builtin()` déjà implémenté (le produit bloque sur `Catalog::new` U2, `CameraRig::new` U1,
`Ui::new` U2) ; « Submit indisponible avant P6 » de STATUS est faux (P5d). CA-45 mesure reste P6.

**How to apply:** P5d livré (commits b0ed6fe à f9166cf) ; contrat-api et sequences § 3 alignés le 2026-11-10. Dette :
reconstruction N-corps dupliquée (`world_fidelity::nbody_region` contre `solar_nbody_region`). Question U3 ouverte : exposer set-fidelity sur la région solaire réelle (reco : oui avec « non modélisé »).
Lié : [[adr0013]], [[a0-e1-1]].
