# C4 — Contexte et conteneurs

> **Caduc (D22, D36, ADR-0010) : vue de l'ère web, conservée pour l'histoire.** L'architecture en vigueur est
> décrite dans [workspace-e1.1.md](workspace-e1.1.md) et [contrat-api-e1.1.md](contrat-api-e1.1.md).

_Version : 2026-10-11. Index : [README.md](README.md). Décisions appliquées : ADR-0001 à ADR-0006._

## Niveau 1 — Contexte

Pandora est une application web statique : aucun serveur applicatif, aucune base de données, aucun appel à
une API tierce à l'exécution (ENF-13, ENF-16). La seule dépendance externe en ligne (JPL Horizons) est
interrogée **au build**, par un script lancé par un développeur (ADR-0004).

```mermaid
flowchart LR
    user(["Utilisateur<br/>navigateur Chrome / Edge"])
    dev(["Développeur / agent<br/>lance le build"])

    subgraph sys["Système Pandora"]
        app["Pandora<br/>simulateur web statique"]
    end

    horizons[("JPL Horizons API<br/>ssd.jpl.nasa.gov")]
    ssscope[("Solar System Scope<br/>textures CC BY 4.0")]
    host[("Hébergement statique<br/>Cloudflare Pages (ADR-0007 proposé)")]
    rebound[("REBOUND, GPL<br/>oracle hors ligne, jamais embarqué")]

    user -- "HTTPS : charge l'app, les données, les textures" --> host
    host -- "sert les fichiers statiques" --> app
    user -- "navigue, crée des événements, importe / exporte des scénarios JSON" --> app
    dev -- "script d'éphémérides au build" --> horizons
    dev -- "téléchargement manuel, licence consignée" --> ssscope
    dev -- "tests de validation locaux" --> rebound
    dev -- "déploie le build" --> host
```

| Élément | Rôle | Contrainte |
|---|---|---|
| Utilisateur | Explore, modifie, rejoue | Chrome / Edge courants (ENF-18) |
| JPL Horizons | Vecteurs d'état et paramètres des corps | Au build seulement ; pas de CORS côté navigateur (ADR-0004) |
| Solar System Scope | Textures | CC BY 4.0, consigné dans `assets/LICENSES.md` (ENF-14, EF-34) |
| Hébergement statique | Diffusion publique | 0 € ; choix final ouvert (ADR-0006) ; l'architecture n'exige aucun en-tête HTTP particulier |
| REBOUND | Oracle de précision | Local uniquement, aucun code GPL dans le dépôt publié (ADR-0002, ENF-15) |

## Niveau 2 — Conteneurs

```mermaid
flowchart TB
    subgraph browser["Navigateur de l'utilisateur"]
        subgraph main["Thread principal : application"]
            ui["UI<br/>DOM, i18n FR/EN"]
            render["Rendu Three.js<br/>WebGL 2, relatif caméra, log depth"]
            nav["Caméra et navigation<br/>orbite, zoom log, vol animé"]
            client["SimClient<br/>proxy du Worker, tampon d'états, interpolation"]
        end
        subgraph w1["Web Worker : simulation"]
            core["sim-core<br/>corps massifs, événements, snapshots, collisions"]
        end
        subgraph wk["Web Workers : masses-tests, k de 0 à n"]
            parts["sim-core / particules<br/>propagation des masses-tests"]
        end
        gpu[["GPU"]]
    end

    subgraph cdn["Hébergement statique"]
        bundle["Bundle JS / HTML / CSS<br/>Vite"]
        data["Données<br/>éphémérides par année, corps, JSON versionnés"]
        tex["Textures KTX2<br/>niveaux de résolution"]
    end

    subgraph build["Poste de build, hors ligne pour l'utilisateur"]
        ephem["Script d'éphémérides<br/>tools/ephemeris"]
        texpipe["Pipeline textures<br/>tools/textures"]
        vite["Vite build + tests Vitest / Playwright"]
    end

    horizons[("JPL Horizons")]

    ui -- "commandes, événements" --> client
    nav -- "pose caméra" --> render
    client -- "état interpolé float64" --> render
    client -- "état interpolé" --> nav
    client -- "postMessage : commandes, demande d'avance" --> core
    core -- "postMessage + ArrayBuffer transférable : frames d'état, rapports" --> client
    core -- "trajectoire des corps massifs" --> parts
    parts -- "frames de masses-tests" --> client
    render -- "WebGL" --> gpu

    main -- "HTTPS GET" --> bundle
    core -- "HTTPS GET, même origine" --> data
    render -- "HTTPS GET, même origine" --> tex

    ephem -- "requêtes au build" --> horizons
    ephem -- "JSON source + époque TDB + ICRF + SI" --> data
    texpipe --> tex
    vite --> bundle
```

### Conteneurs

| Conteneur | Technologie | Responsabilité | Ne fait jamais |
|---|---|---|---|
| Thread principal | TypeScript, Three.js, DOM | Rendu, navigation, UI, interpolation de l'état pour l'affichage, mesure de perf | Intégrer la physique ; modifier l'état simulé |
| Worker de simulation | TypeScript (ADR-0002) ; repli WASM derrière `Integrator` (ADR-0001) | Intégration des corps massifs, ordonnancement et application des événements, détection de collision continue, snapshots, journal, validation des données entrantes | Accéder au DOM ou à WebGL |
| Workers de masses-tests (0..n) | TypeScript | Propager les masses-tests à partir de la trajectoire des corps massifs ; k = 0 signifie « dans le Worker de simulation » | Influencer les corps massifs (EF-03) |
| Hébergement statique | Cloudflare Pages, plan gratuit (ADR-0007 proposé : dépôt privé, en-têtes `_headers`) | Servir bundle, données, textures | Exécuter du code serveur |
| Script d'éphémérides | Node + TypeScript, lancé au build | Interroger Horizons, écrire les JSON versionnés avec source (ADR-0004, ENF-12) | Tourner à l'exécution |
| Pipeline textures | Outil de conversion KTX2 (choix à l'implémentation, **NON VÉRIFIÉ**) | Produire les niveaux de résolution compressés | Ajouter un asset sans entrée dans `LICENSES.md` |

### Choix de transport Worker ↔ rendu (proposé, [ADR-0007](../adr/0007-transport-etat-arraybuffer-transferables.md))

| Option | Pour | Contre | Sources |
|---|---|---|---|
| `postMessage` + `ArrayBuffer` transférables, pool en anneau (recommandé) | Zéro copie, aucun en-tête HTTP ; marche sur tout hébergeur statique | Un message par frame ; les tampons doivent être rendus au Worker | https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API/Transferable_objects |
| `SharedArrayBuffer` + `Atomics` | Aucune copie ni message | Exige l'isolation cross-origin (COOP/COEP) ; GitHub Pages ne permet pas de définir ces en-têtes (contournement par service worker), Cloudflare Pages oui via `_headers` | https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Global_Objects/SharedArrayBuffer#security_requirements ; https://github.com/orgs/community/discussions/13309 ; https://developers.cloudflare.com/pages/configuration/headers/ |

Taille d'une frame (scène de référence R1, 14 corps + 10⁴ masses-tests) : positions float64 ≈ 240 Ko, plus
les vitesses des corps massifs ; au rythme de 60 Hz ≈ 15 Mo/s, déplacés sans copie. Le prototype mesure la
latence (seuil dans [budget-performance.md](budget-performance.md)).

### Données servies

| Fichier | Contenu | Chargé |
|---|---|---|
| `data/bodies.json` | Corps de EF-02 : identifiant, GM / masse, rayon, type, source par champ | Au démarrage, par le Worker |
| `data/ephemeris/<année>.json` | Vecteurs d'état journaliers ICRF barycentrique, SI, époque TDB, en-tête source (ADR-0004) | Année de T0 au démarrage (≈ 0,3 Mo compressé, estimation) ; T0 − 1 et T0 + 1 préchargées au repos ; autres années à la demande au saut de date (P5, chiffrage : [budget-performance.md § 5](budget-performance.md)) |
| `data/scenarios/*.json` | Scénarios livrés (démo EF-30), format versionné | À la demande |

Plage de dates et pas de la grille : fixés par l'astrophysicist dans `docs/physics/` (Q1).
