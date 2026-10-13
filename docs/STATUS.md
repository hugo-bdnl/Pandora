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
- **Fait : D21 implémenté, commit `558b305`** (après 2 passes reviewer + revue astrophysicist ; arbitrages A1–A12
  en spec § 11). Porte physique 13/13 fichiers, 290/290 unitaires. CA-21 : 5,78 m sans rencontre, rencontres à
  0,24 % de TOL-35b (référence A à ε = 1e-11). Mesures Node `r1` : 12,6 sous-pas/an/masse-test ; **C k = 2 :
  0,998 an/s, 0 bornage ; B : 0,80 an/s (limite d'un fil, échec attendu de CA-23 en B)**.
- **Fait : L4 porte physique PASS 90/90 sur commit propre `6be20eb`** (résultats commit `905c102`, rapport de
  validation rempli ; aucune alerte CA-16/CA-17).
- **L5 campagne 1 (2026-10-13, `aea5077`) : non concluante** (décision orchestrateur). Lecture littérale § 7 :
  no-go (B et C échouent CA-23/CA-33). Mais : conditions § 5 non conformes (Discord, Wallpaper Engine… actifs,
  plan d'alimentation non relevé) ; C k = 9 sur `r1` : 36–51 bornages à 22 % d'occupation et
  `framesDelayedByBlocks` = 0 (artefact probable : rAF non plafonné 800–3 300 Hz, `lead` = 2 frames ≈ 1 ms) ;
  B `r1` run 1 = 1,0 an/s, 0 bornage. P1, CA-34/37/41/42 PASS largement (GPU 0,86 ms). `bench` C : 0,25 an/s à 68 %
  d'occupation, non expliqué. Données brutes locales `tests/perf/results/2026-10-13_aea5077/` (289 Mo, hors git).
- Diagnostics faits : bornages = marge de production d'une seule frame (16,7 ms) + contention k = 9 sur 6 cœurs +
  compteur gonflé par rAF non plafonné ; `bench` C lent car massif et shards alternent (contraire à ADR-0009
  règle 1) ; tâches longues = liaison de programmes three.js au premier dessin dans la cible HDR. Harnais corrigé
  (`717d7a0`). Arbitrages A13–A18 (spec § 11, `31c6b2a`) : `lead` = 4, pré-intégration massive, préchauffage du
  rendu, compteur d'événements de bornage, C k = 9 + info k = 6, conditions § 5 respectées.
- **Fait : correctifs A13–A16 commités (`b54376e`)** après revue (M1 mode B corrigé). Porte physique 90/90 sur
  `b54376e`. Mesures Node : `bench` C +36 à +52 % (0,36–0,38 an/s, massif saturé) ; `r1` B 1,25 an/s.
- Prochain : **campagne 2** `node tests/perf/run-campaign.ts campaign --k 9 --info-k 6 --info-scene both`
  (~45 min, 18 runs, qa-engineer). **Reportée par l'owner (2026-10-14, fin de session).** Prérequis owner au
  lancement : fermer Discord, Wallpaper Engine, SteelSeries GG, Edge ; mode d'alimentation « Performances » ;
  PC inoccupé ; aucun autre agent en parallèle. Avant : `npm run build` puis `npm run preview` (port 4173), et
  arrêter ce serveur après la campagne. Puis L6 : verdict à l'owner (decision-request), mise à jour d'ADR-0009
  (`leadFrames` = 4, pré-intégration) par solution-architect. (owner : fermer Discord, Wallpaper Engine, SteelSeries, Edge) en conditions conformes → L6 verdict à l'owner.

## En attente

- Aucune décision owner bloquante. Pour le lot événements de R1 (pas le prototype) : instant d'un
  événement immédiat (ADR-0009 recommande instant affiché + 2 frames, gel ≤ 0,3 s).

## Prochaines étapes

1. Pas découplés (D21) → L4 porte physique sur commit propre → L5 campagne → L6 verdict → verdict go/no-go présenté à l'owner.
2. Au démarrage du dev R1 : mod de suivi de consommation de tokens par agent.
