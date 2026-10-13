# Statut du projet

_Mis à jour : 2026-10-13_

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

- Fait : L0–L1 (`a2b1cc4`) ; L2 + L3 + corrections de revue (**`4c09c1f`**, 2026-10-12) : IAS15
  (correctif `refreshB()`, CA-10 = 1,15e-11 ; `dtMaxS` = 1 an), masses-tests A/B/C, Worker réel branché,
  rendu, PerfProbe, porte physique, harnais perf conforme § 7. 340/340, typecheck, build, smoke CA-03 verts.
  Revues reviewer et astrophysicist passées.
- Décision orchestrateur : CA-33 (P2) tenu ⇔ 0 bornage + 0 perte sur trou en fenêtre et débit ≥
  warp × (1 − 1e-9) (spec mise à jour). Écran owner : 165 Hz (`--display-hz`).
- Diagnostic débit (physics-dev) : 99 % du temps dans les masses-tests, alignées sur le pas massif
  (~1,6 j) au lieu de leur pas naturel (30–55 j) → 0,10 an/s (r1 B), 0,43 (C k=5). WASM seul ne suffit pas.
- **Décision owner D21** : découpler le pas des masses-tests (amendement ADR-0008) avant la campagne ;
  optimiser jusqu'à l'objectif avec marge, pas au-delà.
- ADR-0009 accepté (solution-architect) : masses-tests en pas par blocs dyadiques, massif en avance
  (anneau de polynômes), validation par bloc, générations, B ≡ C(k=1). Confirmé par l'orchestrateur :
  mode A abandonné comme candidat (référence D4 seulement) ; `bench` hors objectif d'optimisation (D19).
- Fait (2026-10-13) : schéma physique des pas découplés (`docs/physics/masses-tests-pas-decouples.md`, commit
  `2698744`) : `dt_max` = 32 j, blocs dyadiques, limiteur de rencontre généralisé obligatoire, TOL-37 ; projection
  ~0,73 s/an en mode B (CA-23 sans marge ; marge via mode C k = 2). Spec 001 amendée § 11 (arbitrages A1–A7 :
  H = 32 j, limiteur dans le périmètre, `bench` inchangé, pistes d1/d3 seulement si CA-23 échoue, `hardSync` de test).
- Fait (non commité) : implémentation ADR-0009 (physics-dev) + porte physique adaptée (qa). Vérifié : typecheck,
  271/271 unitaires ; porte physique 89/89 déclarée (CA-21 B : 5,79 m sans rencontre). Mesure Node `r1` : 12,9
  sous-pas/an/masse-test, 25,4 éval/sous-pas, **mode B ~1,0 s/an (≈ 100 % d'occupation, CA-23 probablement en
  échec), mode C k = 2 ~0,48 s/an par shard**. Arbitrages A8–A10 consignés (spec § 11).
- Revues faites : astrophysicist (valide pour la campagne ; référence A de CA-21 non convergée sur rencontres ;
  docs commit `6e1b9dc`) ; reviewer (pas de bloquant ; majeurs : tables de nœuds périmées sur > 1 bloc, pas de bloc
  d'anticipation dans le moteur → bornages faussant CA-23/33, invariance de cadence non testée).
- En cours (parallèle) : **physics-dev** corrige `src/` (+ `massiveTimeTdbS`, script déplacé vers
  `tools/rebound-oracle/`) ; **qa-engineer** corrige `tests/physics/` (référence ε = 1e-11, normalisation CA-16/17).
- Ensuite : vérification → commit → L4 (porte physique sur commit propre, résultats régénérés).
- Puis L4 porte physique sur commit propre, L5 campagne sur le PC de l'owner, L6 verdict.

## En attente

- Aucune décision owner bloquante. Pour le lot événements de R1 (pas le prototype) : instant d'un
  événement immédiat (ADR-0009 recommande instant affiché + 2 frames, gel ≤ 0,3 s).

## Prochaines étapes

1. Pas découplés (D21) → L4 porte physique sur commit propre → L5 campagne → L6 verdict → verdict go/no-go présenté à l'owner.
2. Au démarrage du dev R1 : mod de suivi de consommation de tokens par agent.
