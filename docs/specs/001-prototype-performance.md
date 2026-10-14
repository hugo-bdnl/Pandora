# Spec 001 — Prototype de performance go/no-go (R0)

> **Caduque (2026-10-15, décision owner D22)** : pivot vers un simulateur natif ; ce prototype web est arrêté. Conservé comme référence historique.

_Version : 2026-10-11, amendée le 2026-10-13 (§ 11, D21 / ADR-0009). Statut : prête pour réalisation. Auteur : product-owner ; § 11 : orchestrateur._
_Sources : ADR-0001, 0002, 0003, 0006, 0007, 0008 ; [budget-performance.md](../architecture/budget-performance.md)
(§ 6 = protocole) ; [c4-composants.md](../architecture/c4-composants.md) ; [modele-dynamique.md](../physics/modele-dynamique.md) ;
[tolerances.md](../physics/tolerances.md) ; [validation.md](../physics/validation.md) ; [perimetre.md](../00-cadrage/perimetre.md) ;
décisions owner D18, D19, D20._

Règle de lecture : `[proposition PO]` = ajout du product-owner, non demandé par l'owner ni fixé par un ADR. Tout seuil
physique cite un `TOL-xx` ; tout seuil de performance cite la ligne de `budget-performance.md`.

## 1. Problème et objectif

L'owner a conditionné le web à une mesure (ADR-0001, « en C++ ce serait pas mieux ? »). Ce prototype produit **les
mesures et le verdict** go / go conditionnel / no-go (§ 7), et tranche l'option de propagation des masses-tests
(ADR-0008, D1–D5). Un intégrateur rapide mais faux ne doit pas pouvoir passer : la porte physique (§ 5.2) conditionne
la validité de toute mesure de performance.

## 2. Périmètre

### 2.1 Dans le périmètre

| Élément | Contenu |
|---|---|
| Échafaudage | Vite + TypeScript `strict` + Vitest + Playwright (ADR-0006), arborescence `src/` de c4-composants.md, build de production servi en statique |
| Noyau physique | `Integrator` + `Ias15Integrator` (Newton + 1PN Soleil, ε = 10⁻⁹, PRS23, sommation compensée y compris sur `t`), `TestParticlePropagator` en options A, B, C d'ADR-0008, constantes sourcées |
| Transport | `sim-worker` (boucle « rester en avance », `lead` = 2 frames, pool de tampons, statistiques) + `bridge` (`SimClient`, `StateBuffer`, `Interpolator`) par `ArrayBuffer` transférables (ADR-0007) |
| Rendu | Three.js WebGL 2, relatif caméra (soustraction float64 CPU), log depth (ADR-0003), 14 corps texturés, anneaux de Saturne, atmosphère Terre (diffusion), 10⁴ masses-tests instanciées, fond étoilé, HDR + bloom + tone mapping (budget § 1 et § 6.1) |
| Caméra | Parcours scripté 3 × 20 s (budget § 6.1) ; aucune interaction utilisateur requise |
| Instrumentation | `PerfProbe` (sections CPU, rAF, tâches longues, temps GPU), statistiques Worker, export JSON |
| Banc | Micro-banc du noyau de force, harnais Playwright + CDP, échantillonnage VRAM, rapport de validation |
| Données | État Horizons des 14 corps à T0 = **2026-01-01 00:00 TDB** (JD 2461041,5), extrait selon validation.md § Extraction ; scènes générées par `tools/perf-scene` (graine fixe) |

### 2.2 Hors périmètre

Événements (ADR-0005), snapshots, collisions (`CollisionDetector`, limiteur de rencontre EF-24), UI et i18n, navigation
interactive et vol animé, `TextureStreamer` complet, éphémérides par année, chargement < 5 s (ENF-03), scénarios,
marqueurs et orbites, mode échelle agrandie, Firefox / Edge.

### 2.3 Conservé ou jetable

| Partie | Dossier | Statut | Exigence de qualité |
|---|---|---|---|
| Échafaudage, configs | racine | **Conservé** | Qualité R1 |
| Contrats (sous-ensemble) | `src/contracts/` | **Conservé** | Qualité R1, revue solution-architect |
| `Integrator`, `Ias15Integrator` | `src/sim-core/integrators/` | **Conservé** | Qualité R1, TDD, couverture ≥ 80 % |
| `TestParticlePropagator`, `ParticleShard` (B, C) | `src/sim-core/particles/` | **Conservé** (option retenue) ; option A conservée comme **référence de test** de D4 uniquement | Qualité R1 |
| Constantes sourcées | `src/sim-core/constants/` | **Conservé** | ENF-12 : source par constante |
| Façade minimale `Simulation` (`advanceTo`, `frame`) | `src/sim-core/simulation/` | Conservé, sera étendu en R1 | Qualité R1 |
| `sim-worker` (boucle, pool, stats) | `src/sim-worker/` | **Conservé** | Qualité R1 |
| `bridge` | `src/bridge/` | **Conservé** | Qualité R1 |
| `PerfProbe` | `src/diagnostics/` | **Conservé** | Qualité R1 |
| Harnais de perf, fixtures Horizons, tests physiques | `tests/perf/`, `tests/fixtures/`, `tests/physics/` | **Conservé** | Rejouable en R1 |
| `tools/perf-scene`, extraction T0 dans `tools/ephemeris` | `tools/` | Conservé | — |
| Matériaux, atmosphère, post-traitement, scène | `src/render/` | **Jetable** : réécrit ou repris librement en R1 | Représentatif du coût GPU R1, pas de la qualité visuelle finale |
| Parcours caméra scripté, `bootstrap` | `src/navigation/`, `src/app/` | **Jetable** | — |
| Micro-banc du noyau de force | `tests/perf/` | Jetable après rapport | — |

## 3. User stories

| # | En tant que | Je veux | Afin de |
|---|---|---|---|
| US-1 | owner | un verdict chiffré go / go conditionnel / no-go sur ma machine | décider du maintien du web sans débat de principe |
| US-2 | orchestrateur | l'option de masses-tests (A/B/C) tranchée par D1–D5 | passer ADR-0008 à « option retenue » chiffrée |
| US-3 | équipe R1 | un noyau IAS15 + transport réutilisables | ne pas réécrire ce qui a été mesuré |

## 4. Scènes

| Élément | Scène R1 (`r1`) | Scène banc (`bench`) |
|---|---|---|
| Corps massifs | 14 corps EF-02, état Horizons à T0 (format ADR-0004, `public/data/perf/`) | Les mêmes 14 + 286 synthétiques : a ∈ [2,1 ; 3,3] UA, e ≤ 0,2, i ≤ 15°, m ∈ [10¹⁷ ; 10²⁰] kg (budget § 6.1) |
| Masses-tests | 10⁴ : 8 000 ceinture principale, 2 000 Kuiper (30–50 UA) | Identiques (même graine) |
| Physique | IAS15 ε = 10⁻⁹, 1PN activé ; masses-tests perturbées par tous les corps massifs | idem |
| Rendu | § 2.1 | idem ; les 286 synthétiques rendus comme sphères instanciées non texturées |
| Fichiers | `scene-r1.json`, `scene-bench.json` générés par `tools/perf-scene`, graine consignée dans le fichier | |

Paramètres d'URL (interface I4, fixés par cette spec) : `?scene=r1|bench`, `&mode=A|B|C`, `&k=<entier ≥ 1>` (C seulement,
défaut `max(1, hardwareConcurrency − 3)`), `&path=full|a|b|c`, `&logdepth=1|0` (défaut 1), `&perf=1` (active `PerfProbe`),
`&warp=<années/s>` (défaut 1), `&eps=<ε>` (défaut 1e-9). Paramètre invalide → refus explicite affiché, pas de valeur par défaut silencieuse.

## 5. Critères d'acceptation

Conditions communes à tous les CA de performance (§ 5.4–5.5) : build de production servi en statique ; Chrome stable,
plein écran 1920×1080, `devicePixelRatio` = 1, mode d'alimentation « performances », aucune autre application ;
Chrome lancé avec `--disable-gpu-vsync --disable-frame-rate-limit` (sauf CA-35) ; 10 s de chauffe exclues puis 60 s
de mesure à 1 an/s ; même commit que la porte physique (§ 5.2), hachage consigné.

### 5.1 Échafaudage

| ID | Given / When / Then | Vérification |
|---|---|---|
| CA-01 | Given un clone propre, When `npm ci && npm run build`, Then code de sortie 0 et `tsconfig.json` contient `"strict": true` ; `npx tsc --noEmit` : 0 erreur | Sortie console |
| CA-02 | Given `src/sim-core` et `src/contracts`, When compilés avec un tsconfig dédié sans `DOM` dans `lib` ni `three` dans les dépendances résolues, Then 0 erreur ; et `npm test` exécute les tests de `sim-core` en environnement Vitest `node` | Sortie `tsc -p` + Vitest |
| CA-03 | Given le build de production, When le test Playwright `tests/e2e/smoke` ouvre `?scene=r1&mode=B`, Then un canvas WebGL 2 est présent, au moins 1 frame `frame` reçue du Worker et 0 erreur console en 10 s | Rapport Playwright |

### 5.2 Porte physique (bloquante pour la validité des mesures)

Exécutée en Node (Vitest, `tests/physics/`), sur le `Ias15Integrator` et le `TestParticlePropagator` du commit mesuré.

| ID | Given / When / Then | Seuil |
|---|---|---|
| CA-10 | Given Soleil (GM DE440) + masse-test, a = 1 au, e = 0 (validation.md § Kepler), When 1000 périodes, Then `|r(NP) − r(0)| / a` | ≤ `TOL-16` |
| CA-11 | Given e = 0,9, When 1000 périodes **et** au temps t = 10,37 P comparé à l'équation de Kepler, Then `|Δr| / a` | ≤ `TOL-17` |
| CA-12 | Given e = 0,9, When 10 périodes aller puis retour, Then `|r − r_0| / a` | ≤ `TOL-18` |
| CA-13 | Given 14 corps à T0, 1PN **désactivé**, When 10 ans, échantillon tous les 0,1 an, Then `max |ΔE/E_0|` et `max |ΔL|/|L_0|` | ≤ `TOL-15` |
| CA-14 | Given 14 corps à T0, Newton + 1PN, When `advanceTo(T0 + 365,25 j)` (2027-01-01 06:00 TDB), Then écart de position barycentrique à la fixture Horizons de cette époque, par corps | ≤ colonne « + 1 an » de `TOL-01` à `TOL-06` |
| CA-15 | Given scène `r1`, mode B, When avancer 1 an en 1 appel, puis en 60 tranches, puis en 3 600 tranches de durée égale, Then hachage des `Float64Array` (positions, vitesses, `t`) des corps **et** des masses-tests identique, et nombre de pas massifs identique (ENF-08, `stepTo` jamais appelé par l'horloge) | Égalité bit à bit |
| CA-16 | Given scène `r1`, When 1 an, Then nombre de pas IAS15 / an et itérations moyennes par pas consignés `[proposition PO]` : hors de [229 ; 358] pas/an (286 REBOUND ± 25 %) → revue astrophysicist avant les mesures | Informatif, alerte |

La fixture T0 + 1 an est extraite par qa-engineer dans `tests/fixtures/horizons/` avec les paramètres de validation.md,
jamais régénérée depuis le simulateur.

### 5.3 Stratégie des masses-tests (ADR-0008)

| ID | Mesure | Given / When / Then | Seuil |
|---|---|---|---|
| CA-20 | D3 | Given 14 corps, When 10 ans avec et sans 1 masse-test en rencontre proche (périastre < 0,01 au d'un corps massif, sans impact), Then trajectoires des 14 corps comparées à chaque fin d'année, pour chaque option | Bit-identique ; A n'est retenable que si elle passe (attendu : échec, modele-dynamique.md) |
| CA-21 | D4 | Given 100 masses-tests dont 10 en rencontre proche (périastre < 0,01 au, sans impact, conditions consignées), When 100 ans en B (et C) et en A, Then écart de position B vs A | Sans rencontre : ≤ `TOL-35` à + 100 ans ; avec rencontre : ≤ `TOL-35b` 1 an après le périastre |
| CA-22 | D5 | Given scène `r1`, mode C, When 1 an avec k = 1, 2 et 9, Then hachage des états de toutes les masses-tests et des corps | Bit-identique |
| CA-23 | D1 | Given scène `r1`, pour chaque option, When protocole § 6, Then P2 (CA-33) tenu **et** taux d'occupation de chaque Worker ≤ 80 % | Pire des 3 runs |
| CA-24 | D2 | Idem sur scène `bench` | Pire des 3 runs |

### 5.4 Performance (P1–P5, M1–M2) — chaque CA mesuré sur les deux scènes

| ID | Critère | Seuil (budget) | Méthode | Bloquant |
|---|---|---|---|---|
| CA-30 | Configuration | Relevé : CPU, GPU, pilote, RAM, OS, Chrome, cœurs logiques, disponibilité de `EXT_disjoint_timer_query_webgl2` ; écart avec le relevé du 2026-10-11 signalé (§ 1) | `navigator`, `WEBGL_debug_renderer_info`, CIM | Oui (sans relevé, pas de verdict) |
| CA-31 | Micro-banc noyau de force | Interactions de paire / s par cœur, Node et Worker, médiane de 5 runs, pour N = 14, 300 et 10⁴ × 300 (masses-tests) ; consigné et comparé à l'hypothèse 1–3 × 10⁸ (§ 3) | Script `tests/perf/microbench` | Non (calibration) ; exécuté **avant** le reste |
| CA-32 | **P1** fluidité | Temps de frame médian ≤ 16,67 ms **et** temps GPU médian ≤ 10,1 ms (16,67 / F, F = 1,65) sur 60 s | `PerfProbe` : écarts rAF ; temps GPU par timer query, sinon piste GPU de la trace DevTools ; si flags inopérants : temps de frame = max(somme sections CPU, temps GPU) | **Oui** (scène `bench`) |
| CA-33 | **P2** débit | Sur la fenêtre de 60 s (phase 1) : 0 bornage d'horloge **et** 0 perte sur trou > 250 ms **et** temps simulé présenté / temps réel ≥ warp × (1 − 10⁻⁹), warp = 1,0 an/s (l'horloge plafonne à warp : un seuil strict ≥ 1,0 serait tranché par l'arrondi ; décision orchestrateur du 2026-10-12 suite à la revue L2) | Stats Worker + compteur de bornage `bridge` | **Oui** (règle § 7) |
| CA-34 | P1+ régularité | p99 temps de frame ≤ 25 ms | idem CA-32 | Non au prototype |
| CA-35 | 60 Hz plafonné | 1 run sans les flags, vsync actif : frames manquées ≤ 1 % | `PerfProbe` (écart rAF > 1,5 × 16,67 ms) | Non |
| CA-36 | P3 thread principal | Aucune tâche longue > 50 ms ; gestionnaire `onmessage` de frame : max ≤ 2 ms | `PerformanceObserver('longtask')` + `PerfProbe` | Non (correctif avant R1) |
| CA-37 | P4 VRAM | Pic − ligne de base (`about:blank`) < 1,5 Go sur 60 s | Compteur Windows `GPU Process Memory … Dedicated Usage` du processus GPU de Chrome, échantillon ≤ 1 s ; contre-vérification Gestionnaire des tâches (budget § 4) | Non (correctif avant R1) |
| CA-38 | P5 iGPU | Temps de frame médian consigné (cible ≤ 33,3 ms) | Même protocole, si une machine iGPU est disponible ; sinon « non mesuré » | Non (informatif) |
| CA-39 | M1 transfert | Latence de frame Worker → principal p99 ≤ 2 ms | Horodatages `timeOrigin + now()` (budget § 2.3) | Non ; échec → option SAB (ADR-0007) |
| CA-40 | M2 log depth | Δ temps GPU médian run (b) avec / sans log depth (`&path=b&logdepth=0`) consigné | idem CA-32 | Non |
| CA-41 | Sections CPU | Médiane par section consignée vs budget § 2.1 (`bridge` 0,5 ms, `render.update` 1,0 ms, `render.render` 4,0 ms, total ≤ 10 ms) ; compteur d'allocations de tampons par le Worker après chauffe = 0 (ADR-0007) | `PerfProbe` | Non (dépassement → tâche R1) |
| CA-42 | Mémoire JS | Tas principal ≤ 300 Mo ; Worker de simulation ≤ 300 Mo ; chaque Worker de masses-tests ≤ 50 Mo (budget § 4) | CDP `Performance.getMetrics`, DevTools | Non |
| CA-43 | `crossOriginIsolated` | Déploiement de test Cloudflare Pages avec `_headers` COOP/COEP : `self.crossOriginIsolated === true` (ADR-0007) | Console sur l'URL de test | Non ; « non exécuté » si compte absent (Q3) |
| CA-44 | ε relâché `[proposition PO]` | Si CA-24 échoue : 1 run `bench` avec `&eps=1e-7`, P2 consigné (option de performance prévue par modele-dynamique.md, décision owner après prototype) | idem CA-33 | Non (information pour l'owner) |

### 5.5 Rapport et verdict

| ID | Given / When / Then |
|---|---|
| CA-50 | Given toutes les mesures, When qa-engineer remplit `docs/specs/001-prototype-performance.validation.md` (modèle en annexe A), Then chaque CA a une valeur mesurée, son seuil, PASS / FAIL / « non mesuré » motivé, et le lien vers le JSON brut |
| CA-51 | Given le rapport, When la règle § 7 est appliquée, Then le verdict, l'option ADR-0008 retenue et le repli éventuel sont écrits sans interprétation supplémentaire |

## 6. Protocole d'exécution (budget § 6.2, rappel opérationnel)

| Étape | Action | Runs |
|---|---|---|
| 1 | CA-30 configuration | 1 |
| 2 | CA-31 micro-banc | 5 par cas |
| 3 | Porte physique CA-10 à CA-16, CA-20 à CA-22 | 1 (déterministe) |
| 4 | Pour A, B, C (k = 9) × scènes `r1` puis `bench` : `path=full`, 70 s | **3** par couple → 18 runs |
| 5 | CA-35 (60 Hz plafonné), option retenue, `bench` | 1 |
| 6 | CA-40 : `path=b`, `logdepth=0` puis `1`, option retenue, `bench` | 3 + 3 |
| 7 | CA-38 si machine iGPU ; CA-43 si compte Cloudflare ; CA-44 si CA-24 échoue | 1 |
| 8 | Valeur retenue par CA : **pire des 3 runs** de l'option retenue | — |

Données brutes : `tests/perf/results/<AAAA-MM-JJ>_<commit court>/<scène>_<option>_run<n>.json` (export `PerfProbe` +
stats Worker + échantillons VRAM CSV), captures d'écran des trois segments, trace DevTools si utilisée. Versionnées.

## 7. Règle de verdict

**Porte** : si un CA de § 5.2 (CA-10 à CA-15) échoue, ou CA-30 manque, le verdict est **« non concluant »** : correction
puis nouvelle campagne complète. Aucune mesure de performance n'est valide sur un noyau qui échoue la porte.

**Option retenue (ADR-0008)** : parmi A, B, C dans cet ordre, sont **éligibles** les options qui passent leurs critères
d'exactitude (A : CA-20 ; B : CA-21 ; C : CA-21 et CA-22). L'option retenue est la plus simple éligible qui passe CA-23
**et** CA-24 ; à défaut, la plus simple éligible qui passe CA-23.

| Résultat (option retenue, pire des 3 runs) | Verdict | Suite (budget § 6.4) |
|---|---|---|
| CA-32 (P1, `bench`) et CA-33 (P2) passent sur les deux scènes | **Go** web TypeScript | CA-36 / CA-37 en échec → tâches correctives avant R1 |
| CA-32 passe ; CA-33 passe sur `r1`, échoue sur `bench` | **Go conditionnel** (D19) | R1 en TypeScript ; portage WASM de `integrators` / `particles` = tâche bloquante de R1.1 |
| CA-33 échoue sur `r1` (aucune option ne passe CA-23) | **No-go physique** | Repli 1 d'ADR-0001 : noyau puis `Integrator` / `TestParticlePropagator` en C++ ou Rust → WASM ; re-mesure P1–P2 |
| CA-32 échoue | **No-go rendu** | Analyse `PerfProbe` ; arbitrage réalisme / performance présenté à l'owner ou optimisation et re-mesure ; persistant → repli 2 (natif, nouvel ADR) |
| Temps GPU non mesurable (ni timer query ni piste DevTools) | **Non concluant** sur P1 | Escalade à l'orchestrateur (méthode alternative à valider) |

Le choix entre replis reste une décision owner (escalade par l'orchestrateur).

## 8. Découpage par agent

### 8.1 Propriété des dossiers (c4-composants.md)

| Agent | Dossiers | Livrables |
|---|---|---|
| physics-dev | racine (configs, L0), `src/contracts/`, `src/sim-core/` (`integrators`, `particles`, `simulation`, `constants`, `ephemeris` minimal), `src/sim-worker/`, `tools/perf-scene/`, `tools/ephemeris/`, `public/data/perf/` | IAS15, options A/B/C, Worker + stats, scènes, état T0, tests unitaires colocalisés (TDD) |
| render-dev | `src/bridge/`, `src/render/`, `src/navigation/`, `src/app/`, `src/diagnostics/`, `assets/` (+ `assets/LICENSES.md` avant tout ajout de texture) | Transport côté principal, rendu, parcours caméra, `PerfProbe`, paramètres d'URL |
| qa-engineer | `tests/physics/`, `tests/perf/`, `tests/e2e/`, `tests/fixtures/`, `docs/specs/001-prototype-performance.validation.md` | Fixtures Horizons (T0 + 1 an), porte physique, D3–D5, micro-banc, harnais Playwright + CDP + VRAM, campagne, rapport |

### 8.2 Interfaces (gelées avant le travail parallèle)

| # | Interface | Fournisseur → consommateur | Contenu |
|---|---|---|---|
| I1 | `src/contracts/` | physics-dev → render-dev, qa | Messages `init`, `demand`, `setClock`, `release` → Worker ; `ready`, `frame`, `stats`, `error` → principal ; disposition binaire `StateFrame` (float64, noms suffixés d'unité) ; champs `stats` : `simYearsPerS`, `busyRatio` par Worker, `stepsPerSimYear`, `forceEvalsPerS`, `bufferAllocCount`, `sentAtMs`. Revue solution-architect |
| I2 | API Node de `sim-core` | physics-dev → qa | `Simulation.create(scene, {mode, k, eps, pn})`, `advanceTo(tTdbS)`, `frame()`, `stepCount` ; `Integrator` (`step`, `stepTo`, `state`, `reset`, `denseOutput`) |
| I3 | Export `PerfProbe` (JSON) | render-dev → qa | Par frame : `rafDeltaMs`, sections CPU (ms), `gpuMs` ou `null`, `onmessageMs`, `latencyMs` ; agrégats : tâches longues, bornages d'horloge ; lisible via `window.__pandoraPerf` |
| I4 | Paramètres d'URL + fichiers de scène | physics-dev (scènes) / render-dev (URL) → qa | § 4 |

### 8.3 Ordre

| Lot | Agent(s) | Contenu | Dépend de |
|---|---|---|---|
| L0 | physics-dev | Échafaudage (CA-01, CA-02) | — |
| L1 | physics-dev | I1, I2 (signatures) + noyau de force + micro-banc fourni à qa (CA-31) | L0 |
| L2 | **en parallèle** — physics-dev : IAS15 (TDD Kepler), particules A/B/C, Worker, `tools/perf-scene`, état T0 ; render-dev : `bridge` contre un Worker factice (orbites képlériennes), rendu, caméra, `PerfProbe` (I3) ; qa : fixtures Horizons, tests de la porte et D3–D5 contre I2, harnais perf et VRAM | L1 |
| L3 | render-dev (+ physics-dev en appui) | Intégration du vrai Worker ; CA-03 | L2 |
| L4 | qa-engineer | Porte physique (§ 5.2, CA-20 à CA-22) ; échec → retour physics-dev | L3 |
| L5 | qa-engineer | Campagne § 6 sur la machine de l'owner (PC inoccupé pendant les runs) | L4 PASS |
| L6 | qa-engineer → orchestrateur | Rapport + verdict (CA-50, CA-51) ; ADR-0008 mis à jour par solution-architect | L5 |

## 9. Points relevés (incohérences, à arbitrer par l'orchestrateur)

| # | Constat | Traitement dans cette spec |
|---|---|---|
| C1 | `STATUS.md` place les scripts du banc dans `tools/physics-lab/`, absent de l'arborescence c4 (`tools/perf-scene/`, `tools/rebound-oracle/`, `tests/perf/`) | Spec alignée sur c4 ; corriger STATUS.md |
| C2 | Les fichiers racine (`package.json`, `tsconfig`, configs Vite / Vitest / Playwright, CI) n'ont pas de propriétaire dans c4 | Attribués à physics-dev pour L0 (Q1) |
| C3 | Le brief de la tâche ne cite pas anneaux ni HDR + bloom pour la scène R1 ; budget § 1 et § 6.1 les incluent | Inclus (mesure représentative d'EF-13) |
| C4 | Le coût de la détection de collision (EF-24 : limiteur et test intra-pas) n'est mesuré ni par le protocole ni par les estimations du budget § 3 | Hors périmètre ; risque à mesurer au lot « impacts » de R1 (Q4) |

## 10. Questions ouvertes pour l'owner / l'orchestrateur

| # | Question | Options | Recommandation |
|---|---|---|---|
| Q1 | Propriétaire des fichiers racine | (a) physics-dev ; (b) orchestrateur ; (c) render-dev | (a) pour L0, puis toute modification par demande à l'orchestrateur |
| Q2 | Seuil d'alerte CA-16 (286 ± 25 % pas/an) | (a) garder comme alerte non bloquante ; (b) supprimer | (a) : détecte un contrôle de pas faux à coût nul |
| Q3 | CA-43 exige un compte Cloudflare (action owner, secret en CI) | (a) le créer pendant le prototype ; (b) reporter avant mise en ligne R1 | (b) : non bloquant pour le verdict ; seul un repli WASM multithread le rendrait urgent |
| Q4 | Coût des collisions non mesuré | (a) accepter, mesurer en R1 ; (b) ajouter le limiteur de rencontre au sous-pas des masses-tests dans le prototype | (a) : coût attendu marginal (paires candidates seulement), le prototype reste ciblé |

### Arbitrages de l'orchestrateur (2026-10-11)

| # | Décision |
|---|---|
| Q1 | (a) physics-dev possède les fichiers racine pour L0 ; ensuite toute modification passe par une demande à l'orchestrateur. |
| Q2 | (a) seuil CA-16 conservé comme alerte non bloquante. |
| Q3 | (b) compte Cloudflare reporté avant la mise en ligne R1 ; CA-43 marqué « non mesuré » dans le rapport, sans effet sur le verdict sauf repli WASM multithread. |
| Q4 | (a) coût des collisions mesuré au lot « impacts » de R1 (risque consigné). |
| C1 | Les scripts d'expérience de l'astrophysicist vont dans `tools/rebound-oracle/` (arborescence c4) ; `tools/physics-lab/` abandonné. |

---

## 11. Amendement D21 — masses-tests à pas découplés (orchestrateur, 2026-10-13)

Sources : décision owner D21, [ADR-0009](../adr/0009-masses-tests-pas-decouples-blocs.md),
[masses-tests-pas-decouples.md](../physics/masses-tests-pas-decouples.md) (« schéma physique »). Le § 11 prévaut sur
les sections précédentes en cas de conflit.

### 11.1 Arbitrages

| # | Constat | Décision |
|---|---|---|
| A1 | ADR-0009 suppose H ≈ 64 j ; le schéma physique mesure 1,3 km à + 100 ans à 64 j (rejeté) | **H = `dt_max` = 32 j** (schéma physique § 2.4). Les latences d'ADR-0009 règle 6 sont divisées par ~2 |
| A2 | § 2.2 exclut le limiteur de rencontre EF-24 ; le schéma physique le rend **obligatoire** (sans lui : 91 km à + 100 ans) | Le **limiteur de rencontre généralisé** (schéma § 2.5) entre dans le périmètre, au sous-pas des masses-tests. Restent hors périmètre : test intra-pas, localisation du contact, impacts, rejet de bloc sur contact (ADR-0009 règle 5) |
| A3 | Options mesurées | **B et C seulement** ; A = référence de test de CA-21 uniquement (ADR-0009) |
| A4 | Scène `bench` (schéma § 5, options i/ii/iii) | **(i) inchangée** : `bench` reste le test de charge de 300 corps actifs, hors objectif d'optimisation (D19, ADR-0009 règle 10) |
| A5 | Pistes de réduction (schéma § 4) | Ordre : découplage (B puis C, k réglé) ; **seulement si CA-23 échoue au pire des 3 runs** : d1, puis d3, chacune sous `TOL-35`. Pistes a, a', b, c1, c2, d2 : rejetées |
| A6 | Synchronisation dure exigée par CA-21 (schéma § 7) alors que les événements sont hors périmètre | API Node de test seulement (I2) : `Simulation.hardSync(tTdbS, {resetPredictor})`, qui coupe tous les sous-pas et le pas massif à `tTdbS`. Pas de message I1 |
| A7 | Snapshot ≈ 4,2 Mo pour 10⁴ masses-tests contre 1,2 Mo budgétés | Hors prototype (snapshots hors périmètre) ; à arbitrer par solution-architect au lot snapshots de R1 |
| A8 | CA-21 : aucune masse-test de `r1` ne croise Mars (q ≥ 1,685 au) ; Terre et Vénus ont un pas naturel < 16 j | Les 10 croiseuses de Mars sont générées par le test (graine consignée, q ∈ [1,30 ; 1,65]) ; les rencontres utilisent Mars, Cérès, Pallas, Vesta (Terre couverte par CA-19 et CA-20) |
| A9 | CA-12 : I2 n'avance qu'en temps croissant | Pas négatifs du chemin masse-test prouvés par un test unitaire colocalisé dans `src/` (physics-dev), même seuil `TOL-18` |
| A10 | Résultats de `tests/physics/results/` produits sur un arbre modifié | Régénérés sur un commit propre en L4, avant la campagne |
| A11 | Mode B plafonne à ~1,05 an/s sur un fil (0,84 an/s en temps réel, mesure Node du 2026-10-13) | B reste défini comme un seul Worker (massif + masses-tests en processus) et est mesuré tel quel ; pas de redéfinition. Le verdict § 7 retient C si B échoue |
| A12 | Attribution des bornages d'horloge en campagne | `stats` (I1) expose `framesDelayedByBlocks` (frames dues ayant attendu un bloc), informatif |
| A13 | Campagne 1 (2026-10-13) : marge de production utile = (lead − 1)·Δ = 16,7 ms ; un retard de Worker de quelques ms au-delà borne l'horloge (diagnostic render-dev) | **`lead` = 4 frames** par défaut (marge utile 50 ms ; mesuré 0 événement sur 4 runs en C k = 9 sans vsync). Coût : latence d'effet ≈ 67 ms au lieu de 33 ms, sous le budget événement (≤ 0,5 s, ADR-0009 règle 6). ADR-0009 (« `leadFrames` = 2 ») à mettre à jour en L6 |
| A14 | Le Worker massif attend la validation d'un bloc avant d'intégrer le suivant (sérialisation, contraire à ADR-0009 règle 1) | **Pré-intégration** du bloc m + 1 pendant le calcul des shards (conformité ADR, déterminisme inchangé) |
| A15 | Blocage du fil principal (76–232 ms) au premier dessin d'un programme three.js dans la cible HDR (CA-36) | **Préchauffage du rendu** au démarrage : cible HDR, dessin à blanc de tous les objets hors frustum compris, passage post-traitement complet |
| A16 | `clockClamps` compte des ticks rAF (× 10 à 30 sans vsync) | Seuil CA-33 inchangé (0) ; ajout d'un compteur informatif d'**événements** de bornage (ticks bornés séparés de < 50 ms) |
| A17 | k = 9 (12 fils logiques − 3) : contention sur 6 cœurs physiques (p99,9 du retard de production 15,7 ms contre 6,9 ms à k = 2) ; avec pré-intégration, k = 6 bat k = 9 sur `bench` | Campagne 2 : C mesuré à **k = 9** (protocole inchangé, § 6.2) ; runs d'information k = 6 sur `r1` et `bench`. Le réglage de k pour R1 sera fixé au verdict |
| A18 | Conditions § 5 | Campagne 2 : applications tierces fermées par l'owner, aucun agent en parallèle, plan d'alimentation et processus consignés par le harnais |

### 11.2 Critères modifiés ou ajoutés

| ID | Changement |
|---|---|
| CA-10 à CA-12 | En B/C, la sonde passe par le chemin masse-test découplé (pas naturels en blocs, pas négatifs pour CA-12) ; seuils inchangés |
| CA-15 | Étendu : nombre de sous-pas des masses-tests identique en 1 / 60 / 3 600 tranches, modes B et C |
| CA-17 (nouveau, informatif) | Scène `r1`, 1 an : sous-pas par an et par masse-test hors de [10 ; 16] ou évaluations par sous-pas > 30 → revue astrophysicist avant les mesures |
| CA-18 (nouveau) | Sortie dense d'une masse-test contre Kepler (schéma § 7) ≤ `TOL-37` |
| CA-19 (nouveau) | Indépendance : ajouter, modifier ou supprimer la masse-test P₁ (API de test) ne change pas la trajectoire de P₂ ; bit à bit |
| CA-20 | Exigé pour B et C ; plus mesuré pour A |
| CA-21 | Composition imposée des 100 masses-tests et synchronisation dure à T0 + 3,3 ans (schéma § 7) |
| CA-22 | k = 1, 2, max **et** B ≡ C(k = 1) ; invariance à la cadence de production (warp, taille de l'anneau) |
| CA-23 / CA-24 | Mesurés pour B et C (12 runs) |

### 11.3 Statistiques ajoutées à `stats` (I1)

`particleSubstepsPerSimYear`, `particleForceEvalsPerSubstep`, `ringLength`, `validatedLagS` (t_M − t_V). Informatives ;
ne changent jamais le résultat (ADR-0009 règle 9).

---

## Annexe A — Modèle de `docs/specs/001-prototype-performance.validation.md` (rempli par qa-engineer)

```markdown
# Validation 001 — Prototype de performance

Date : … | Commit : … | Opérateur : qa-engineer | Données brutes : tests/perf/results/<dossier>/

## Configuration (CA-30)
| CPU | GPU | Pilote | RAM | OS | Chrome | Cœurs logiques | Timer query GPU | Écart vs relevé 2026-10-11 |
|---|---|---|---|---|---|---|---|---|

## Micro-banc (CA-31)
| Cas | Node (interactions/s) | Worker (interactions/s) | Hypothèse 1–3 × 10⁸ |
|---|---|---|---|

## Porte physique
| CA | Contrôle | Configuration | Mesuré | Seuil (TOL-xx) | PASS/FAIL |
|---|---|---|---|---|---|
| CA-10 … CA-16 | | | | | |

## ADR-0008
| CA | Mesure | Option | Mesuré | Seuil | PASS/FAIL |
|---|---|---|---|---|---|
| CA-20 (D3) / CA-21 (D4) / CA-22 (D5) / CA-23 (D1) / CA-24 (D2) | | A, B, C | | | |

## Performance — une ligne par (scène, option, run)
| Scène | Option | Run | Frame méd. (ms) | p99 (ms) | GPU méd. (ms) | Ans sim./s | Bornages | Occupation max Worker | Tâche longue max (ms) | onmessage max (ms) | Latence p99 (ms) | VRAM pic (Go) | Tas principal / Worker (Mo) |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|

## Synthèse par CA (pire des 3 runs, option retenue)
| CA | Critère | Seuil | Mesuré | PASS/FAIL/non mesuré | JSON |
|---|---|---|---|---|---|
| CA-32 … CA-44 | | | | | |

## Coût du log depth (CA-40) ; sections CPU (CA-41)
…

## Verdict (CA-51)
Option ADR-0008 retenue : … | Verdict : Go / Go conditionnel / No-go physique / No-go rendu / Non concluant | Suite : …
```
