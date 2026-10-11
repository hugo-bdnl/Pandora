# Statut du projet

_Mis à jour : 2026-10-11_

## Phase

**2 — Conception.** Cadrage terminé (branche `docs/cadrage`).

## Fait

- Phase 0 : équipe d'agents, skills, dépôt GitHub privé `Pandora`.
- Cadrage : `docs/00-cadrage/` (vision, périmètre et feuille de route, exigences EF/ENF, risques,
  décisions owner D01–D17).
- ADR 0001 à 0006 acceptés : web + Three.js sous condition d'un prototype go/no-go, physique TypeScript
  en Web Worker, SI float64 / TDB / ICRF + rendu relatif caméra, données Horizons pré-calculées,
  système d'événements extensible, outillage (Vite, Vitest, Playwright, i18n FR/EN).

## Décisions clés (détail : `docs/00-cadrage/decisions-owner.md`)

- R1 : Soleil, 8 planètes, Pluton, Cérès, Vesta, Pallas, Lune + masses-tests ; 4 événements dans l'ordre
  modifier → supprimer → faire apparaître → impacts (fusion + énergie + lois d'échelle).
- Navigation R1 : rotation, déplacement, zoom surface → vue d'ensemble ; recherche par nom + vol animé (dézoom, traversée, zoom).
- Visuel R1 : textures, atmosphère Terre, anneaux, HDR + bloom ; éclipses en R1.1 avec les lunes.
- Étoiles : règles simples en R1, modèle stellaire poussé en R2. Interstellaires R2, exoplanètes R3+.
- 60 fps 1080p GPU milieu de gamme ; 0 € ; pas de deadline ; vitrine publique, code privé.

## En attente

- Aucune.

## Prochaines étapes

1. `astrophysicist` : `docs/physics/` (intégrateur IAS15, 1PN, modèle d'impact, relations stellaires R1,
   plage T0, protocole du banc de précision) ; vérifier Collins 2005 et Leinhardt & Stewart 2012.
2. `solution-architect` : vues C4 et budget de performance dans `docs/architecture/`.
3. Spec + réalisation du **prototype de performance go/no-go** (ADR-0001), première tâche de dev.
4. Au démarrage du dev : mod de suivi de consommation de tokens par agent.
