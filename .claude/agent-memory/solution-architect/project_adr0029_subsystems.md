---
name: adr0029-subsystems
description: ADR-0029 (accepté D109 sous condition B0, D110 D61 global, D111 B0-5 ≤1,2) lunes E1.2 en sous-systèmes forcés en sens unique dans NBodyRegion, dissolution système entier, banc B0
metadata:
  type: project
---

ADR-0029 accepté 2026-11-23 (D109) sous condition du banc B0 ; D110 : D61 sur état global seul ; D111 : B0-5 ≤ ×1,2. Amendements datés posés le 2026-11-23 sur 0009, 0013, 0014, 0015, 0021, 0022, 0023, 0027, 0028.

Choix clés : sous-système = structure interne à `NBodyRegion` (pas une région ADR-0013, qui interdit les forces entre
régions) ; couplage sens unique global → systèmes (global voit un point barycentre, bit-identique avec/sans lunes) ;
pas des systèmes jamais coupés par t_G ni l'horloge, seulement aux points de synchronisation (bornes de bloc, événements) ;
reprise snapshot au début du bloc comme les masses-tests ; dissolution du système entier par événement de simulation
`dissolve-subsystem` (survenue `HierarchyBreak`) ; D61 sur l'état global seul ; D108 = migration qui refuse toujours.

Ouverts : équations/repère interne, seuils de rupture, R_PB Uranus/Neptune/Pluton (astrophysicist) ; révision D61 (owner).

**Why:** D100 owner ; coût ×36 du bloc refusé par D102.
**How to apply:** à l'acceptation, poser les amendements datés sur ADR-0009, 0013 r2, 0015, 0021 r3, 0022 p6, 0023 p1/p3, 0028 p2. Lié : [[adr0028-publish-view]].
