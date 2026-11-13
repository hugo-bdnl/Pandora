---
name: u1-plan
description: Plan U1 (caméra produit) 2026-11-13 ; 8 sous-lots 4 vagues 3,5 j ; Q1-Q5 owner en attente ; produit toujours bloqué sur Catalog::new
metadata:
  type: project
---

Plan `docs/architecture/plan-u1.md` (2026-11-13, HEAD a37a307). Sous-lots : U1a (rig, orbite/suivi, limites, bouchons)
∥ U1e1 (app/nav_input.rs) ; U1b (libre) ∥ U1c (vol van Wijk-Nuij, ρ=√2, asinh stable, durée clamp(2+0,2·S, 2, 6)) ;
U1d (search.rs, table de pliage maison) ∥ U1e2 (product.rs) ; U1f mesures ∥ U1g (option bouchon U2).

**Why:** écarts trouvés : le produit s'arrête d'abord sur `Catalog::new` (product.rs:64), pas sur CameraRig::new ;
workspace dit « lots U ne modifient pas app » mais navigation ne peut pas dépendre de winit (W-1) ; pick.rs à U2 (W-2) ;
contrat sans source de lumière / altitude / mode / Échap (A-1, A-2) ; fly_to sans cibles → demande en attente ;
noms FR seulement dans i18n (U2) ; astéroïdes sans id dans FrameState ; obliquité absente de constantes.md.

**How to apply:** owner Q1 (orbite=étoiles fixes, suivi=Soleil fixe, reco A), Q2 gestes, Q3 vue Terre au départ,
Q4 objets cherchables (14 corps + créés), Q5 bouchon U2 pour ouvrir la fenêtre (reco B). Après lot : aligner contrat
(A-1..A-3), workspace (W-1, W-2), constantes.md. Lié : [[p8-plan]].
