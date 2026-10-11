# Statut du projet

_Mis à jour : 2026-10-12_

## Phase

**3 — Prototype de performance go/no-go** (spec 001, branche `feat/perf-prototype`).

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

## En cours (spec 001)

- Fait : spec, L0–L1 (commit `a2b1cc4`). L2 livré sur disque, **non commité** (session perdue le
  2026-10-11 après crash) : IAS15, masses-tests A/B/C, Worker, scènes, état T0, bridge, rendu, caméra,
  PerfProbe, fixtures Horizons, tests de porte, harnais perf. Typecheck + build verts, 282/286 tests.
- Écarts constatés à la reprise : CA-10 échoue (Kepler circulaire 1,03–1,2 × 10⁻¹⁰ en IAS15 / A / B,
  7,3 × 10⁻¹⁰ en C, seuil TOL-16 = 10⁻¹⁰ ; REBOUND donne 3,4 × 10⁻¹²) ; smoke E2E CA-03 : aucune frame
  reçue du vrai Worker (objet de L3).
- L3 fait (render-dev, 2026-10-12) : vrai Worker branché (`sim=real` par défaut), CA-03 passe, capture
  `tests/e2e/screenshots/l3-r1-modeB.png`. Alerte perf : r1/mode B à 0,13 an simulé/s au lieu de 1
  (Worker massif occupé à 99 %, ~1342 évaluations de force/s) → profilage sim-core à faire après CA-10.
- Revue L2 (reviewer) : noyau et porte physique sains ; harnais perf NON CONFORME (B1/B2 : CA-33 FAIL à
  tort ; M1 : synthèse hors règle § 7 ; M2 : vsync non détecté ; M3 : latence/allocations ; M4 : commit
  non tracé). Décision orchestrateur B1 : P2 tenu ⇔ 0 bornage + 0 perte sur trou en fenêtre et débit ≥
  warp × (1 − 1e-9).
- Constats de revue corrigés : harnais perf (qa, 50 tests, § 7 dans le code, runs invalides exclus,
  porte physique liée au commit) ; sonde/bridge/URL (render-dev). Spec CA-33 reformulée (décision B1).
- CA-10 corrigé (physics-dev) : résidu b/g périmé dans le correcteur IAS15 → `refreshB()` ; CA-10
  3,4e-12 à 1,1e-11. Ajout `dtMaxS` (défaut 1 an). Vérifié : typecheck, build, 340/340, smoke E2E verts.
- En cours : astrophysicist (revue physique du correctif IAS15) ; physics-dev (diagnostic débit Worker,
  sans modification).
- Puis : commit L2+L3+corrections de revue.
- Note campagne : porte physique et runs doivent être refaits sur un commit propre (le harnais refuse
  un arbre modifié) ; écran principal de l'owner : 165 Hz
  (`--display-hz` du harnais, défaut 165).
- À faire ensuite (physics-dev) : correctifs débit Worker + constats sim-worker/particules de la revue (M3 allocations shards C, m3 setWarp, m4 séquence, m5 fuite shards, m6 rejets).
- Puis L4 porte physique, L5 campagne sur le PC de l'owner, L6 verdict.

## En attente

- Aucune décision owner.

## Prochaines étapes

1. CA-10 + L3 + revue L2 → commit → L4 à L6 → verdict go/no-go présenté à l'owner.
2. Au démarrage du dev R1 : mod de suivi de consommation de tokens par agent.
