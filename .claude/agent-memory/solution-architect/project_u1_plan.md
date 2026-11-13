---
name: u1-plan
description: Lot U1 (caméra produit) livré 2026-11-13 (297fda3) ; amendements A-1..A-3 / W-1, W-2 insérés ; écarts plan § 10 ; restes pour U2/D1
metadata:
  type: project
---

Plan `docs/architecture/plan-u1.md`, livré le 2026-11-13 en une session (code `297fda3`). Clôture documentaire
faite : contrat révision 4 (A-1..A-3, `navigation::search`), workspace § 3 (W-1 app U1, W-2 pick.rs U2, bouchon
U1g D69 sur `i18n/catalog.rs` et `ui/ui.rs`), plan § 10 « Écarts à la livraison » (§ 8 était déjà « Risques »).

**Why:** décisions prises en cours de lot (orchestrateur, SUIVIS) qui changent le texte prévu : altitude =
surface (d − R) du corps à sphère d'exclusion la plus proche ; vitesse libre ∝ cette altitude ; arrivée de vol
`R·√(1+9/tan²(fov/2))` ; détours latéraux + contrôle des segments dans le repère de chaque corps (remappage radial
et push_out_soft abandonnés) ; with_mode(Free) immédiat ; mode pendant vol = libre sans pivot ; roulis en
orbite/suivi ; rayon affiché en mode agrandi ; seule la première étoile est lumière (règle côté app).

**How to apply:** restes signalés non corrigés : `c4-composants.md`, `c4-contexte-conteneurs.md`, `sequences.md`
décrivent la caméra web (Three.js, OrbitController/FlyToController) ; `workspace-e1.1.md` § 2 liste les fichiers
navigation sans input/zoom_pan/search et app sans nav_input/product_camera. Vue de départ D67 (R/tan(fov/6)) vs
arrivée ⅓ projetée : à harmoniser après D1. Lié : [[p8-plan]].
