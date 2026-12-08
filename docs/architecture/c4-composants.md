# C4 — Composants (niveau 3)

> **Caduc (D22, D36, ADR-0010) : vue de l'ère web, conservée pour l'histoire.** L'architecture en vigueur est
> décrite dans [workspace-e1.1.md](workspace-e1.1.md) et [contrat-api-e1.1.md](contrat-api-e1.1.md).

_Version : 2026-10-11 (révision lot L1 de la spec 001). Index : [README.md](README.md). Conteneurs : [c4-contexte-conteneurs.md](c4-contexte-conteneurs.md)._

Les interfaces sont décrites par **nom et responsabilité**, sans code : la signature exacte est fixée dans la
spec de la tâche puis dans `src/contracts/`. Convention de nommage des unités (ADR-0003) : suffixe d'unité
dans les noms (`positionM`, `velocityMPerS`, `massKg`, `epochTdbS`, `durationS`).

## Vue d'ensemble

```mermaid
flowchart TB
    subgraph mainthread["Thread principal"]
        app["app<br/>démarrage, boucle de frame, horloge de présentation"]
        simclient["bridge<br/>SimClient, StateBuffer, Interpolator"]
        render["render<br/>scène, matériaux, particules, post-traitement, marqueurs"]
        navigation["navigation<br/>CameraRig, OrbitController, FlyToController, Picking"]
        ui["ui<br/>panneaux, temps, inspecteur, éditeurs d'événements, recherche, crédits"]
        i18n["i18n<br/>dictionnaires FR/EN, normalisation de recherche"]
        diag["diagnostics<br/>PerfProbe"]
    end

    subgraph worker["Worker de simulation"]
        adapter["sim-worker<br/>adaptateur de messages"]
        subgraph core["sim-core, pur, sans DOM"]
            simfacade["simulation<br/>façade Simulation"]
            integ["integrators<br/>Integrator : IAS15"]
            parts["particles<br/>TestParticlePropagator"]
            forces["forces<br/>noyau de force partagé"]
            coll["collisions<br/>CollisionDetector"]
            events["events<br/>EventRegistry, EventScheduler, EventLog, types R1"]
            snaps["snapshots<br/>SnapshotStore"]
            models["models<br/>impact, stellar, roche : renvoient à docs/physics"]
            eph["ephemeris<br/>EphemerisLoader, BodyCatalog"]
            scen["scenario<br/>ScenarioCodec, migrations"]
            time["time<br/>TDB, conversion UTC ↔ TDB"]
        end
    end

    contracts[["contracts<br/>types partagés : messages, StateFrame, DTO d'événements"]]

    ui --> simclient
    ui --> navigation
    ui --> i18n
    navigation --> simclient
    render --> simclient
    render --> navigation
    app --> simclient
    app --> render
    app --> navigation
    app --> ui
    app --> diag
    simclient -.->|postMessage| adapter
    adapter --> simfacade
    adapter --> eph
    adapter --> scen
    simfacade --> integ
    simfacade --> parts
    simfacade --> coll
    simfacade --> events
    simfacade --> snaps
    integ --> forces
    parts --> forces
    events --> models
    coll --> events
    scen --> events
    eph --> time

    simclient --> contracts
    adapter --> contracts
    ui --> contracts
```

## Composants et interfaces publiques

### Worker de simulation — `sim-core` (pur) et `sim-worker` (adaptateur)

| Composant | Interfaces publiques | Responsabilité | Renvoi physique |
|---|---|---|---|
| `simulation` | `Simulation` : `advanceTo(tTargetTdbS)`, `apply(event)`, `takeSnapshot()`, `restore(snapshotId)`, `replayTo(tTdbS)`, `frame()`, `inspect(bodyId)` | Façade du noyau. Orchestre pas d'intégration, coupure à l'instant des événements (EF-14), détection de collision, propagation des masses-tests, snapshots. Seul point d'entrée de l'adaptateur. | — |
| `integrators` | `Integrator` (ADR-0002, ENF-10) : `step`, `state`, `reset`, `denseOutput(tTdbS)` ; implémentation `Ias15Integrator` | Intègre les corps massifs (float64, SI). La sortie dense sert à échantillonner sans couper de pas (déterminisme) et à alimenter les masses-tests. | IAS15, 1PN : `docs/physics/` |
| `forces` | Noyau de force : accélérations newtoniennes (+ terme 1PN solaire) des corps massifs, et accélération de masses-tests sous les corps massifs | Code de force **unique** partagé par `integrators` et `particles` (même somme, même ordre d'opérations, donc mêmes résultats en mode A et B). Fonctions pures sur `Float64Array`, sans allocation dans la boucle chaude. Mesuré seul par `tools/microbench`. | Lois de force, 1PN : `docs/physics/` |
| `particles` | `TestParticlePropagator` : `advanceTo(tTdbS, massiveTrajectory)`, `add`, `remove` ; `ParticleShard` (sous-ensemble assignable à un Worker) | Propage les masses-tests sous l'attraction des corps massifs, sans rétroaction (EF-03 par construction). Partitionnable sur k Workers (ADR-0008). Pas découplé du pas massif : blocs dyadiques sur une grille ancrée, massifs lus dans l'anneau de polynômes, validation par bloc, rejet par génération ([ADR-0009](../adr/0009-masses-tests-pas-decouples-blocs.md)). | Schéma d'intégration des masses-tests : `docs/physics/` |
| `collisions` | `CollisionDetector` : `detect(intervalle, trajectoires)` → contacts horodatés | Détection continue entre les pas (EF-24), indépendante de la vitesse du temps ; produit un événement `impact` au format standard (ADR-0005). | Critère de contact : `docs/physics/` |
| `events` | `EventRegistry` : `register(type, {schema, apply, describe})` ; `EventScheduler` : `schedule`, `next(tTdbS)` ; `EventLog` : journal versionné, ordre (tTdbS, séquence) ; types R1 : `modify-body`, `remove-body`, `spawn-body`, `impact` | Ajouter un type = un module + un enregistrement, 0 ligne modifiée dans scheduler, intégrateur, snapshots (ENF-09). `apply` : état → nouvel état, sans mutation. Validation par schéma à la réception (frontière). | — |
| `models` | `ImpactModel` (fusion, énergie, cratère, régime, débris estimés), `StellarRelations` (rayon, luminosité, température, domaine de validité), `RocheMonitor` | Fonctions pures appelées par les types d'événements et les moniteurs ; rendent aussi les avertissements (EF-19, EF-29b). | EF-25 à EF-29b, EF-18 : `docs/physics/` |
| `targeting` (dans `models`) | `ImpactTargeting` : état initial menant à l'impact d'une cible | EF-23 ; calcul dans le Worker, jamais sur le thread principal. | Méthode : `docs/physics/` |
| `snapshots` | `SnapshotStore` : `put`, `nearestAtOrBefore(tTdbS)`, `evict`, budget en octets | Snapshots complets pris en un point de synchronisation validé (ADR-0009 règle 7) : **état interne de l'intégrateur** (`t`, positions, vitesses et résidus compensés, `dt`, `b`, `e`, compteurs), état des masses-tests, file d'événements, journal, compteurs d'identifiants. Classes ancre / événement / récent / historique, plafond 100 Mo ([budget-performance.md § 4.1](budget-performance.md)). Restauration bit-identique (EF-08). | — |
| `ephemeris` | `EphemerisLoader` : `parse(json)` validé par schéma ; `BodyCatalog` : métadonnées physiques sourcées | Construit l'état initial à T0 bit-identique au JSON (EF-01) ; refuse un fichier invalide ou une date hors plage (EF-07). | Plage T0, sources : `docs/physics/` |
| `scenario` | `ScenarioCodec` : `encode(scenario)`, `decode(texte)` validé + taille max ; `migrate(version)` | Scénario = T0 + état initial + journal d'événements + réglages (EF-31, EF-32). Refus propre des entrées malformées, géantes, NaN / Infinity (ENF-19). | — |
| `time` | `TimeScale` : `utcToTdbS`, `tdbSToUtc` | Conversion à la frontière UI uniquement (ADR-0003, EF-07, ENF-11). | Méthode : `docs/physics/` |
| `sim-worker` | Implémente le protocole de `contracts` ; boucle « rester en avance de la demande » sur une grille d'échantillonnage fixe ([sequences.md § 2.1](sequences.md#21-grille-déchantillonnage-des-frames)) ; pool de tampons transférables ; statistiques (pas/s, évaluations de force/s, taux d'occupation) | Adaptateur fin : fetch des données, décodage des messages, appel de `Simulation`, envoi des frames. Ne contient aucune physique. | — |

### Thread principal

| Composant | Interfaces publiques | Responsabilité |
|---|---|---|
| `contracts` | Types et constantes partagés : messages `init`, `demand`, `setClock`, `submitEvent`, `undo`, `jumpTo`, `importScenario`, `exportScenario`, `inspect`, `release` (vers le Worker) ; `ready`, `frame`, `layout`, `eventApplied`, `impactReport`, `warning`, `stats`, `error` (vers le thread principal) ; disposition binaire `StateFrame` ; DTO d'événements | Contrat unique Worker ↔ thread principal. Aucun code exécutable hors constantes, gardes de type et **fonctions pures de décalage de la disposition `StateFrame`** (`massiveFloatOffset`, `particleFloatOffset`, `stateFrameFloatCount`, `stateFrameByteLength`) : exception voulue, pour qu'aucun consommateur ne réimplémente les décalages. Ces fonctions restent sans état ni dépendance. |
| `bridge` | `SimClient` : `start(t0)`, `setClock(warp, paused)`, `submit(event)`, `undo(eventId)`, `jumpTo(tTdbS)`, `onReport(callback)` ; `StateBuffer` : anneau de frames reçues ; `Interpolator` : `sampleAt(tPresentTdbS)` → positions float64 (Hermite cubique pour les corps massifs, linéaire pour les masses-tests) | Seul composant qui parle au Worker. Rend les tampons consommés au Worker. Si le Worker prend du retard, l'horloge de présentation est bornée à la dernière frame reçue (le temps ralentit, le rendu ne bloque jamais) et l'écart est compté. |
| `app` | `bootstrap()`, `FrameLoop`, `PresentationClock` (temps présenté = ancre + warp × temps réel écoulé) | Câble les modules, possède `requestAnimationFrame`, ordonne la frame : horloge → interpolation → navigation → rendu → UI. |
| `navigation` | `CameraRig` : pose = corps d'ancrage + décalage float64 ; `OrbitController` (rotation, déplacement, zoom logarithmique, pas d'entrée dans un corps : EF-09, EF-09b) ; `FlyToController` : `flyTo(bodyId)`, `cancel()`, événements `started / finished / interrupted` (EF-10b) ; `Picking` : rayon → corps ou marqueur (EF-10, EF-11) | Mathématiques de caméra en float64, **indépendantes de Three.js** (testables en Node) ; un adaptateur applique la pose à la caméra Three.js. Le générateur de trajectoire du vol est une fonction pure (durée, profil continu, évitement des corps). |
| `render` | `SceneRenderer` : `update(sample, cameraPose)`, `render()` ; `ScaleMode` réelle / agrandie (EF-12, affichage seul) ; `BodyVisuals`, `ParticleField` (instancié), `Atmosphere`, `Rings`, `PostFx` (HDR + bloom), `Markers` ; `TextureStreamer` (niveaux par distance, budget VRAM) | Soustraction float64 position − caméra sur CPU puis float32 vers le GPU, log depth buffer (ADR-0003). Lit l'état, ne le modifie jamais. Effets visuels d'événements pilotés par les rapports du Worker. |
| `ui` | Panneaux : `TimeControls` (EF-05 à EF-08), `BodyInspector` (EF-10, EF-16 à EF-19), `EventEditors` (EF-20 à EF-23), `ImpactReportPanel` (EF-26 à EF-29b), `SearchBox` (EF-10b), `ScenarioIO` (EF-31, EF-32), `Credits` (EF-34), `Warnings` | Valide toute saisie (type, unité, domaine) avant de construire un événement ; le Worker revalide (double frontière, voulu). Mises à jour DOM limitées à 10 Hz. Aucune chaîne en dur. |
| `i18n` | `t(clé, params)`, `setLocale(locale)` (fr ou en), `normalizeForSearch(texte)` (minuscules, sans accents), `bodyNames(locale)` | EF-33 ; EN par défaut ; noms des corps FR/EN pour la recherche (EF-10b). |
| `diagnostics` | `PerfProbe` : temps par section de frame, rAF, tâches longues, temps GPU si disponible, export JSON lisible par Playwright | Instrumentation du budget ([budget-performance.md](budget-performance.md)) ; activée par paramètre d'URL, coût nul sinon. |

## Dépendances autorisées

Règle : une flèche du tableau = import autorisé ; toute autre dépendance est interdite et contrôlée en CI
(règle de lint sur les imports, outil choisi à l'implémentation, **NON VÉRIFIÉ**).

| Module | Peut importer | Ne doit jamais importer |
|---|---|---|
| `sim-core/*` | `contracts` (types, constantes, fonctions de décalage `StateFrame`), autres sous-modules de `sim-core` selon le schéma ci-dessus | DOM, `three`, `bridge`, `render`, `ui`, `navigation`, `i18n` |
| `sim-core/forces` | `sim-core/constants`, `contracts` | tout autre sous-module de `sim-core` (feuille : importé par `integrators` et `particles`, n'importe ni l'un ni l'autre) |
| `sim-core/events/types/*` | `events` (registre), `models`, `contracts` | `simulation`, `integrators`, `snapshots` (ENF-09) |
| `sim-worker` | `sim-core`, `contracts` | `three`, `render`, `ui` |
| `contracts` | rien | tout |
| `bridge` | `contracts` | `sim-core` (passe par le Worker), `three`, `ui` |
| `navigation` | `bridge` (lecture d'échantillons), `contracts` ; adaptateur seul : `three` | `ui`, `sim-core` |
| `render` | `bridge`, `navigation` (pose), `contracts`, `three` | `ui`, `sim-core` |
| `ui` | `bridge`, `navigation` (`flyTo`, sélection), `i18n`, `contracts` | `render` internes, `three`, `sim-core` |
| `app` | tout le thread principal | `sim-core` |
| `diagnostics` | rien du domaine (reçoit des mesures) | — |

Conséquence : le noyau tourne en Node pour Vitest sans GPU (ADR-0002, ADR-0006), et un module WASM peut
remplacer `integrators` ou `particles` derrière la même interface (repli ADR-0001).

## Arborescence et propriétaires

Un dossier = un agent propriétaire. Un autre agent qui a besoin d'un changement dans un dossier qui n'est pas
le sien le signale à l'orchestrateur (règle projet « un fichier = un propriétaire »). Les tests unitaires sont
colocalisés (`*.test.ts`) et écrits par le propriétaire du module (TDD) ; les tests transverses sont à
qa-engineer.

```text
src/
  contracts/                  physics-dev   (toute modification : brief + revue solution-architect)
  sim-core/                   physics-dev
    simulation/
    integrators/              Integrator, ias15
    forces/                   noyau de force partagé integrators + particles (lot L1)
    particles/
    collisions/
    events/                   registry, scheduler, log
      types/                  modify-body, remove-body, spawn-body, impact
    models/                   impact, stellar, roche, targeting
    snapshots/
    ephemeris/
    scenario/
    time/
    constants/                constantes sourcées (ENF-12)
  sim-worker/                 physics-dev
  bridge/                     render-dev
  app/                        render-dev    (ui-dev fournit ui/mount, appelé par app)
  navigation/                 render-dev
  render/                     render-dev
  diagnostics/                render-dev    (statistiques Worker : physics-dev dans sim-worker/)
  ui/                         ui-dev
  i18n/                       ui-dev
    locales/                  en.json, fr.json
tests/
  physics/                    qa-engineer   régression vs Horizons, rejeu, conservation
  e2e/                        qa-engineer   Playwright
  visual/                     qa-engineer   captures de référence (WebGL, headed)
  perf/                       qa-engineer   harnais de mesure et scènes de bench ; enveloppe tools/microbench pour le run en Worker
  fixtures/                   qa-engineer   exports Horizons de référence, scénarios de test
tools/
  ephemeris/                  physics-dev   script Horizons au build (revue des données : astrophysicist)
  textures/                   render-dev    conversion KTX2, niveaux de résolution
  perf-scene/                 physics-dev   générateur de la scène du prototype (graine fixe)
  microbench/                 physics-dev   micro-benchmark du noyau de force (Node / CLI) ; non importé par src/
  rebound-oracle/             physics-dev   local, exclu du bundle (ENF-15) ; accueille aussi les scripts
                                            d'expérience de l'astrophysicist (contenu scientifique : astrophysicist)
public/data/                  physics-dev   bodies.json, ephemeris/<année>.json, scenarios/
assets/                       render-dev    textures sources + LICENSES.md (ENF-14)
```

Fichiers racine (`package.json`, `package-lock.json`, `tsconfig*.json`, `vite.config.ts`, `vitest.config.ts`,
`playwright.config.ts`, `index.html`, `.gitignore`, CI dans `.github/`) : propriétaire **physics-dev pendant le
lot L0** de la spec 001 ; ensuite toute modification passe par l'orchestrateur (fichiers partagés par tous les
agents, jamais édités en parallèle).

Ordre de création conseillé pour le prototype : `contracts` → `sim-core/integrators` + `particles` →
`sim-worker` → `bridge` → `render` (relatif caméra, particules instanciées, atmosphère) → `diagnostics` →
`tests/perf`. Le prototype est construit **dans cette arborescence** (squelette réel), pour que la mesure
porte sur le vrai IAS15 et le vrai transport.

## Traçabilité exigences R1 → composants

| Exigences | Domaine | Composants principaux | Composants secondaires |
|---|---|---|---|
| EF-01, EF-02 | Données initiales, corps massifs | `sim-core/ephemeris`, `tools/ephemeris`, `public/data` | `sim-worker` |
| EF-03 | Masses-tests | `sim-core/particles` | `render/ParticleField` |
| EF-05, EF-06 | Pause, vitesse du temps | `app/PresentationClock`, `bridge/SimClient`, `sim-worker` | `ui/TimeControls` |
| EF-07 | Saut à une date | `sim-core/time`, `sim-core/ephemeris`, `sim-core/simulation` | `ui/TimeControls` |
| EF-08 | Retour arrière | `sim-core/snapshots`, `sim-core/simulation` (`replayTo`) | `ui/TimeControls` |
| EF-09, EF-09b | Caméra, suivi, navigation libre | `navigation/CameraRig`, `navigation/OrbitController` | `render` |
| EF-10, EF-11 | Sélection, marqueurs | `navigation/Picking`, `render/Markers` | `ui/BodyInspector` |
| EF-10b | Recherche + vol animé | `navigation/FlyToController`, `ui/SearchBox` | `i18n` |
| EF-12 | Échelle réelle / agrandie | `render/ScaleMode` | `ui` |
| EF-13 | Rendu photoréaliste | `render` (`Atmosphere`, `Rings`, `PostFx`, `TextureStreamer`), `assets/` | `tools/textures` |
| EF-14, EF-15 | Événements planifiés, annulation | `sim-core/events` (scheduler, log), `sim-core/snapshots`, `sim-core/simulation` | `ui/EventEditors` |
| EF-16 à EF-19 | Modifier un corps, étoiles, hors domaine | `sim-core/events/types/modify-body`, `sim-core/models/stellar` | `ui/BodyInspector`, `ui/Warnings` |
| EF-20 | Supprimer un corps | `sim-core/events/types/remove-body` | `render` (message `layout`) |
| EF-21 à EF-23 | Faire apparaître, trajectoire libre ou visée | `sim-core/events/types/spawn-body`, `sim-core/models/targeting` | `ui/EventEditors` |
| EF-24 à EF-29b | Impacts et conséquences, Roche | `sim-core/collisions`, `sim-core/events/types/impact`, `sim-core/models/impact`, `sim-core/models/roche` | `ui/ImpactReportPanel`, `render` (effets) |
| EF-30 | Démo météore → Lune | `public/data/scenarios`, `sim-core/scenario` | `tests/e2e` |
| EF-31, EF-32, ENF-19 | Export / import, import sûr | `sim-core/scenario` (validation dans le Worker) | `ui/ScenarioIO` (lecture de fichier, taille max) |
| EF-33 | Langues | `i18n` | `ui` |
| EF-34, ENF-14 | Crédits, licences | `ui/Credits`, `assets/LICENSES.md` | `tests/e2e` |
| ENF-01 à ENF-05, ENF-20 | Performance | `render`, `bridge`, `sim-worker`, `sim-core/integrators`, `sim-core/particles` | `diagnostics`, `tests/perf` |
| ENF-06, ENF-07, ENF-15 | Précision, conservation, oracle | `sim-core/integrators`, `sim-core/constants` | `tests/physics`, `tools/rebound-oracle` |
| ENF-08 | Déterminisme | `sim-core/simulation` (sortie dense, pas de coupure par le rendu), `sim-core/events/log` | `tests/physics` |
| ENF-09, ENF-10 | Extensibilité événements, `Integrator` | `sim-core/events/registry`, `sim-core/integrators` | règle d'imports |
| ENF-11, ENF-12 | Unités, repères, sources | `sim-core/time`, `sim-core/constants`, `contracts` (noms suffixés) | `tests/physics` |
| ENF-13, ENF-16 | Hors ligne, 0 € | `sim-worker` (fetch même origine), hébergement statique | `tests/e2e` (réseau coupé) |
| ENF-17, ENF-18 | Qualité, navigateurs | tous ; CI | `tests/e2e` |

## Points d'extension (R1.1 et au-delà, sans réécriture du noyau)

| Besoin futur | Point d'extension |
|---|---|
| Lunes + J2 (R1.1, EF-04) | Données dans `public/data` ; terme de force J2 dans `integrators` derrière `Integrator` ; éventuel intégrateur alternatif |
| Éclipses (R1.1, EF-04b) | `render` uniquement (ombres) |
| Modèle stellaire évolutif, vent stellaire (R2) | Nouveaux types d'événements + `models/stellar` ; perte de masse comme événement périodique ou terme de force |
| Objets interstellaires (R2) | `spawn-body` + données `public/data` ; aucun changement de repère requis (ICRF barycentrique) |
| Étoiles proches, exoplanètes (R3+) | Nouvelle source de catalogue dans `ephemeris` ; échelle de distance à vérifier contre le budget float64 / log depth (ADR-0003) |
| Repli WASM (ADR-0001) | Remplacement de `integrators` et/ou `particles` derrière la même interface |
