---
name: u4-plan
description: Plan U4 rév. 2 (2026-11-15) après D82-D85 : partie instantanée ADR-0027 Proposé, démo = partie + tir en direct ; 5,8 j-agent ; A-28..A-45, W-9..W-14
metadata:
  type: project
---

Plan `docs/architecture/plan-u4.md` révision 2 (2026-11-15, base `fa40501`). Owner : D82 (deux modes : scénario
rejouable ADR-0014 + partie instantanée), D83 (démo = partie de démo chargée puis météore tiré en direct), D84 (vidéo
CA-46 en release GitHub, SHA-256 versionné), D85 (rfd). Révision 1 = Q1/Q2 maintenant tranchées.

ADR-0027 (Proposé) : partie = WorldSnapshot (capture P4) + hors-snapshot (journal, statuts, creations, compteurs,
origin) ; conteneur `PNDRSAVE` + en-tête JSON strict + sections binaires f64 LE par région avec SHA-256 ; codecs
explicites dans sim (pas de serde dans sim) et world ; reprise bit-identique même binaire, aucune tolérance ;
enregistrement hors verrou depuis le snapshot S ≤ date présentée sur un monde temporaire (monde vivant intact) ;
chargement = instantiate (P5d) + from_parts, ancre = t_p ; limite 32 Mo (≈ 8 Mo attendus, b/e = 3,4 Mo seuls, donc
5 Mo d'EF-32 intenable) ; historique = clé ≤ applied de l'ancre, Cancel refusé `world-event-historical` ; Rewind
plancher t_p ; export scénario possible via `origin` ; démo `data/saves/*.pandora-save` hors git générée par
`pandora-sim game demo` + make_portable.

**Why:** faits trouvés : world court devant la date présentée (≤ min(warp×0,25 s, 32 j)) et l'anneau n'est pas
sauvegardé, d'où S ≤ t_p puis avance ; with_event_log exige l'ancre vide (constructeur propre) ; to_scenario lit
l'ancre (champ origin) ; sim sans serde.

**How to apply:** prochains numéros libres A-46, W-15, ADR-0028. Pas de question owner nouvelle ; l'acceptation
d'ADR-0027 vaut décision sur 32 Mo, plancher de Rewind, démo hors git. Vague 3 = exception mémoire (deux compilations de
world). EF-31b et l'amendement d'EF-30 proposés au § 0.2, à reporter par le product-owner. Lié : [[u3-plan]], [[p8-plan]].
