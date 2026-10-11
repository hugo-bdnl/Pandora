# Statut du projet

_Mis à jour : 2026-10-11_

## Phase

**2 — Conception** : documents terminés (branche `docs/conception`). Prochaine étape : prototype de
performance go/no-go (ADR-0001), première tâche de développement.

## Fait

- Phase 0 : équipe d'agents, skills, dépôt GitHub privé `Pandora`.
- Cadrage (`docs/00-cadrage/`) : vision, périmètre, exigences EF/ENF alignées sur la physique, risques,
  décisions owner D01–D20.
- ADR 0001 à 0008 acceptés (dont 0007 : ArrayBuffer transférables + Cloudflare Pages ; 0008 : masses-tests
  propagées séparément, option tranchée par le prototype).
- Physique (`docs/physics/`) : constantes sourcées (DE440/DE441), Newton + 1PN, IAS15, impacts (Collins
  2005, Leinhardt & Stewart 2012 relus), relations stellaires (Eker 2018), tolérances TOL-xx (provisoires
  jusqu'au banc TypeScript), protocole de validation. Points P1–P6 tranchés.
- Architecture (`docs/architecture/`) : C4 1–3, arborescence `src/` avec propriétaire par dossier,
  séquences, budget de performance, protocole go/no-go, politique de snapshots.

## Décisions clés (détail : `docs/00-cadrage/decisions-owner.md`)

- R1 : Soleil, 8 planètes, Pluton (barycentre), Cérès, Vesta, Pallas, Lune + masses-tests ; événements
  modifier → supprimer → faire apparaître → impacts ; navigation libre + recherche avec vol animé ;
  textures, atmosphère, anneaux, HDR + bloom ; FR/EN.
- Étoiles : règles simples en R1, modèle poussé en R2. Interstellaires R2, exoplanètes R3+.
- Mesure sur le PC de l'owner (Ryzen 5 5500, RX 6700, marge GPU 1,65). Go partiel = go conditionnel,
  WASM obligatoire avant R1.1. 0 €, pas de deadline, vitrine publique, code privé.

## En attente

- Owner : go pour pousser et fusionner `docs/conception` dans `main`.

## Prochaines étapes

1. Spec du prototype go/no-go (scène R1 + scène 300 corps, mesures P1–P5, D1–D5) puis réalisation
   (physics-dev + render-dev, skill `feature-pipeline`) ; scripts oracle dans `tools/rebound-oracle/`.
2. Verdict go/no-go présenté à l'owner avec les mesures.
3. Au démarrage du dev : mod de suivi de consommation de tokens par agent.
