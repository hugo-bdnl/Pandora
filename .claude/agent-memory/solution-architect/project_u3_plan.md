---
name: u3-plan
description: Lot U3 (événements depuis l'interface) livré 2026-11-15 à 4fd26e8 ; A-20..A-27, W-7, W-8 insérés (contrat rév. 6, workspace rév. 4) ; écarts clés
metadata:
  type: project
---

Lot U3 livré le 2026-11-15 (code `4fd26e8`, barrière 1685/1685). Plan `docs/architecture/plan-u3.md`, § 10 rempli
(L1 à L13). Décisions : D75 (marées regroupées par paire), D76 (pause pendant la saisie) ; Q2 et Q4 tranchées par
l'orchestrateur (fidélité dans « Avancé », case pause à l'impact cochée).

Amendements insérés le 2026-11-15 : A-20 à A-27 dans `contrat-api-e1.1.md` révision 6, W-7 et W-8 dans
`workspace-e1.1.md` révision 4, séquence native dans `sequences.md` § 6, coût de l'interface dans
`budget-performance.md` § 2.5.

**Why:** écarts non évidents du livré par rapport au plan, à ne pas réintroduire :
- un état « maintenant » (position, vitesse, tir visé) n'est accepté qu'en pause (refus local si le temps a été relancé) ;
- position et vitesse ne se modifient que « maintenant » (un état daté remplacerait tout l'état) ;
- `ui::event_index` (index du journal par condensé) n'était pas prévu : il évite O(n) par image ;
- notices `Info` fermées après 8 s ; exposant négatif écrit `10^-8` (glyphe absent d'egui) ;
- le contrat disait `SelectedState::heliocentric: StateVector`, le code a `Option` depuis P5b (corrigé en rév. 6).

**How to apply:** pour U4 ou R3s, partir du contrat révision 6. Couture U3 / R3 tenue (`product.rs` touché par U3a seul).
Lié : [[r3-plan]], [[u2-plan]].
